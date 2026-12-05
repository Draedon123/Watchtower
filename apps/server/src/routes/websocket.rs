use std::{pin::Pin, sync::Arc, time::Duration};

use http::{
  body::Body, http_connection::HttpConnection,
  http_status_codes::HttpStatusCode, response::Response,
};
use tokio::time::sleep;
use watchtower_server::{route::RouteResult, server::ServerRequest};
use websocket::{
  server_client::EventType, ws_message::WsError,
  ws_server_handle::WsServerHandle, ws_status_code::WsStatusCode,
};

use crate::routes::utils::respond_if_unauthenticated;

pub fn initialise_websocket_connection(
  request: &ServerRequest,
  response: &mut Response,
  connection: HttpConnection,
  server_password: String,
  ws_server_handle: Arc<WsServerHandle>,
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
        let machine_handle =
          ws_server_handle.get_event_receiver(machine.clone()).await;
        let machine = machine.clone();

        match machine_handle {
          Ok(mut handle) => {
            tokio::spawn(async move {
              let mut missed_pongs = 0;

              loop {
                tokio::select! {
                  event = handle.recv() => {
                    match event {
                      Some(event) => {
                        match event.event {
                          EventType::Text(text) => {
                            println!("Received from {machine}: {text}");
                          }
                          EventType::Close(_, _) => {
                            println!("HTTP Server closing WebSocket connection");
                            break;
                          }
                          EventType::Pong(_) => {
                            missed_pongs = 0;
                          }
                          _ => {}
                        }
                      },
                      None => {
                        return;
                      }
                    }
                  },

                  _ = sleep(Duration::from_secs(1)) => {
                    if let Err(error) = ws_server_handle.send_ping(machine.clone(), None).await {
                      eprintln!("Failed to send ping: {error}");
                    };

                    missed_pongs += 1;

                    if missed_pongs >= 3 {
                      eprintln!("Missed 3 pongs. Closing");

                      let _ = ws_server_handle.close(machine.clone(), Some((WsStatusCode::Normal, Some(String::from("Found no response for three consecutive pings"))))).await;

                      return;
                    }
                  }
                }
              }
            });
          }
          Err(error) => {
            eprintln!("{error}");
          }
        }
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
