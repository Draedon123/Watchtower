use std::{pin::Pin, sync::Arc, time::Duration};

use http::{
  body::Body, http_connection::HttpConnection,
  http_status_codes::HttpStatusCode, response::Response,
};
use tokio::{sync::RwLock, time::sleep};
use watchtower_server::{
  data::Data, route::RouteResult, server::ServerRequest,
};
use websocket::{server_client::EventType, ws_server_handle::WsServerHandle};

pub fn list_directory(
  request: &ServerRequest,
  response: &mut Response,
  connection: HttpConnection,
  data: Arc<RwLock<Data>>,
  ws_server_handle: Arc<WsServerHandle>,
) -> Pin<Box<impl Future<Output = RouteResult>>> {
  Box::pin(async move {
    let machine = request
      .slugs
      .get("machine")
      .expect("[machine] slug is present in route path");

    let directory = request.http_request.body.utf8();

    if let Err(error) = directory {
      response.status_code = HttpStatusCode::Status400;
      response.body =
        Body::Text(format!("Received invalid utf8 in body: {error}"));

      return RouteResult::Respond(connection);
    }

    let directory = directory.expect("Err variant already checked");

    if !data.read().await.contains_machine(machine) {
      response.status_code = HttpStatusCode::Status400;
      response.body = Body::from("Machine not found");

      return RouteResult::Respond(connection);
    };

    let mut machine_handle =
      match ws_server_handle.get_event_receiver(machine.clone()).await {
        Ok(handle) => handle,
        Err(error) => {
          response.status_code = HttpStatusCode::Status400;
          response.body = Body::Text(error.to_string());

          return RouteResult::Respond(connection);
        }
      };

    if let Err(error) = ws_server_handle
      .send_text(machine.clone(), format!("list_directory\n{directory}"))
      .await
    {
      response.status_code = HttpStatusCode::Status400;
      response.body = Body::Text(error.to_string());

      return RouteResult::Respond(connection);
    };

    tokio::select! {
      event = machine_handle.recv() => {
        match event {
          Some(event) => {
            if let EventType::Text(directories) = event.event {
              response.status_code = HttpStatusCode::Status200;
              response.body = Body::Text(directories);

              return RouteResult::Respond(connection);
            }
          }
          None => {
            response.status_code = HttpStatusCode::Status500;
            response.body = Body::from(response.status_code.get_message());

            return RouteResult::Respond(connection);
          }
        }
      },

      _ = sleep(Duration::from_secs(5)) => {
        response.status_code = HttpStatusCode::Status408;
        response.body = Body::from("Response timed out");

        return RouteResult::Respond(connection);
      }
    }

    RouteResult::Respond(connection)
  })
}
