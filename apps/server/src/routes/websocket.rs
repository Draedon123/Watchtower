use std::{
  ops::{AddAssign, Deref, DerefMut},
  pin::Pin,
  sync::Arc,
  time::Duration,
};

use http::{
  body::Body, http_connection::HttpConnection,
  http_status_codes::HttpStatusCode, response::Response,
};
use tokio::{sync::RwLock, task::JoinSet, time::sleep};
use watchtower_server::{
  data::{Data, DataType},
  route::RouteResult,
  server::ServerRequest,
};
use websocket::{
  server_client::{Event, EventType},
  ws_message::WsError,
  ws_server_handle::WsServerHandle,
  ws_status_code::WsStatusCode,
};

use crate::routes::utils::respond_if_unauthenticated;

pub fn initialise_websocket_connection(
  request: &ServerRequest,
  response: &mut Response,
  connection: HttpConnection,
  server_password: String,
  ws_server_handle: Arc<WsServerHandle>,
  data: Arc<RwLock<Data>>,
) -> Pin<Box<impl Future<Output = RouteResult>>> {
  Box::pin(async move {
    if !respond_if_unauthenticated(request, response, &server_password) {
      return RouteResult::Respond(connection);
    };

    let machine = request
      .slugs
      .get("machine")
      .expect("[machine] slug is present in route path")
      .clone();
    let result = ws_server_handle
      .handle_http_request(machine.clone(), &request.http_request, connection)
      .await;

    match result {
      Ok(Some(Err(error))) => {
        let stringified_error = error.to_string();

        if let WsError::DuplicateKey(socket) = error {
          response.status_code = HttpStatusCode::Status400;
          // TODO continue connection
          response.headers.set_header("Connection", "keep-alive");
          response.body = Body::Text(stringified_error);

          let mut connection = HttpConnection::new(socket);
          if let Err(error) = connection.respond(response).await {
            eprintln!(
              "Failed to send response for failed WebSocket connection: {error}"
            );
          };

          return RouteResult::Respond(connection);
        }
      }
      Ok(_) => {
        handle_connection(ws_server_handle, machine, data).await;
      }
      Err((error, mut connection)) => {
        response.status_code = HttpStatusCode::Status400;
        // TODO continue connection
        response.headers.set_header("Connection", "close");
        response.body = Body::Text(error.to_string());

        if let Err(error) = connection.respond(response).await {
          eprintln!(
            "Failed to send response for failed WebSocket connection: {error}"
          );
        };

        return RouteResult::Respond(connection);
      }
    }

    RouteResult::TakeOver
  })
}

async fn handle_connection(
  server_handle: Arc<WsServerHandle>,
  machine: String,
  data: Arc<RwLock<Data>>,
) {
  let machine_handle = server_handle.get_event_receiver(machine.clone()).await;

  match machine_handle {
    Ok(mut handle) => {
      let mut joinset = JoinSet::<()>::new();
      let missed_pongs: Arc<RwLock<u32>> = Arc::new(RwLock::new(0));

      let machine_clone = machine.clone();
      let missed_pongs_clone = missed_pongs.clone();

      joinset.spawn(async move {
        let machine = machine_clone;
        let missed_pongs = missed_pongs_clone;

        loop {
          let event = handle.recv().await;

          match event {
            Some(event) => {
              if handle_event(
                event,
                machine.clone(),
                missed_pongs.clone(),
                data.clone(),
              )
              .await
              {
                break;
              }
            }
            None => {
              return;
            }
          }
        }
      });

      let missed_pongs_clone = missed_pongs.clone();

      joinset.spawn(async move {
        loop {
          let missed_pongs = missed_pongs_clone.clone();

          if let Err(error) =
            server_handle.send_ping(machine.clone(), None).await
          {
            eprintln!("Failed to send ping: {error}");
          };

          missed_pongs.write().await.add_assign(1);

          if *missed_pongs.read().await.deref() >= 3 {
            eprintln!("Missed 3 pongs. Closing");

            let _ = server_handle
              .close(
                machine.clone(),
                Some((
                  WsStatusCode::Normal,
                  Some(String::from(
                    "Found no response for three consecutive pings",
                  )),
                )),
              )
              .await;

            break;
          }

          sleep(Duration::from_secs(1)).await;
        }
      });

      joinset.join_all().await;
    }
    Err(error) => {
      eprintln!("{error}");
    }
  };
}

/// Returns whether or not to break
async fn handle_event(
  event: Event,
  machine: String,
  missed_pongs: Arc<RwLock<u32>>,
  data: Arc<RwLock<Data>>,
) -> bool {
  match event.event {
    EventType::Text(text) => {
      let mut lines = text.lines();
      let message_type = lines.next();

      match message_type {
        Some("set_stats") => {
          try_set_stats(data, lines.collect(), &machine).await
        }
        Some(message_type) => {
          eprintln!(
            "Received unknown WebSocket message type from {machine}: {message_type}"
          );
          false
        }
        None => false,
      }
    }
    EventType::Close(_, _) => {
      println!("HTTP Server closing WebSocket connection");
      true
    }
    EventType::Pong(_) => {
      *missed_pongs.write().await.deref_mut() = 0;
      false
    }
    _ => false,
  }
}

async fn try_set_stats(
  data: Arc<RwLock<Data>>,
  lines: Vec<&str>,
  machine: &str,
) -> bool {
  for i in 0..lines.len() / 4 {
    let key = lines[i * 4];
    let value_type = lines[i * 4 + 1];
    let value = lines[i * 4 + 2];
    // let timestamp = lines[1 * 4 + 3];

    let new_data = DataType::from((value_type, value));
    if let DataType::Unknown(value) = new_data {
      eprintln!("Invalid value \"{value}\" (unknown type: {value_type})");
    } else {
      if let Err(error) = data.write().await.set_data(machine, key, new_data) {
        eprintln!(
          "Failed to set value of {value_type} \"{key}\"=\"{value}\" for machine \"{machine}\": {error}"
        );
      };
    }
  }

  false
}
