use std::{pin::Pin, sync::Arc};

use http::{
  http_connection::HttpConnection, http_status_codes::HttpStatusCode,
  response::Response,
};
use tokio::sync::RwLock;
use watchtower_server::{
  data::{Data, DataType},
  route::RouteResult,
  server::ServerRequest,
};

use crate::routes::utils::{invalid_body_error, respond_if_unauthenticated};

pub fn machine_set(
  request: &ServerRequest,
  response: &mut Response,
  connection: HttpConnection,
  data: Arc<RwLock<Data>>,
  server_password: Arc<String>,
) -> Pin<Box<impl Future<Output = RouteResult>>> {
  Box::pin(async move {
    if !respond_if_unauthenticated(request, response, &server_password) {
      return RouteResult::Respond(connection);
    };

    let body = match request.http_request.body.utf8() {
      Ok(body) => body,
      Err(_) => {
        invalid_body_error(response);

        return RouteResult::Respond(connection);
      }
    };
    let content: Vec<_> = body.lines().collect();
    let machine = request
      .slugs
      .get("machine")
      .expect("[machine] slug is present in route path");

    response.status_code = HttpStatusCode::Status200;

    let mut data = data.write().await;
    for i in 0..content.len() / 4 {
      let key = content[i * 4];
      let value_type = content[i * 4 + 1];
      let value = content[i * 4 + 2];
      // let timestamp = content[1 * 4 + 3];

      let new_data = DataType::from((value_type, value));
      if let DataType::Unknown(value) = new_data {
        eprintln!("Invalid value \"{value}\" (unknown type: {value_type})");
      } else {
        if let Err(error) = data.set_data(machine, key, new_data) {
          eprintln!(
            "Failed to set value of {value_type} \"{key}\"=\"{value}\" for machine \"{machine}\": {error}"
          );
        };
      }
    }

    RouteResult::Respond(connection)
  })
}
