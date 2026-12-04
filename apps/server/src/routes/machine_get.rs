use std::{pin::Pin, sync::Arc};

use http::{
  body::Body, http_connection::HttpConnection,
  http_status_codes::HttpStatusCode, response::Response,
};
use tokio::sync::RwLock;
use watchtower_server::{
  data::Data, route::RouteResult, server::ServerRequest,
};

use crate::routes::utils::invalid_body_error;

pub fn machine_get(
  request: &ServerRequest,
  response: &mut Response,
  connection: HttpConnection,
  data: Arc<RwLock<Data>>,
) -> Pin<Box<impl Future<Output = RouteResult>>> {
  Box::pin(async move {
    let machine = request
      .slugs
      .get("machine")
      .expect("[machine] slug is present in route path");
    // TODO: optimise
    let body = match request.http_request.body.utf8() {
      Ok(body) => body,
      Err(_) => {
        invalid_body_error(response);

        return RouteResult::Respond(connection);
      }
    };

    let data = data.read().await;
    let keys = if body.is_empty() {
      match data.list_machine_keys(machine) {
        Ok(data) => data,
        Err(error) => {
          response.status_code = error.get_http_error_code();
          response.body = Body::from(error.to_string());

          return RouteResult::Respond(connection);
        }
      }
    } else {
      body.lines().collect()
    };

    let mut serialised_data = String::new();

    for key in keys {
      let recent_data = data.get_machine_data(machine, key);

      match recent_data {
        Ok(data_entry) => {
          serialised_data
            .push_str(&format!("{key}\n{}\n", data_entry.serialise()));
        }
        Err(error) => {
          eprintln!("Failed to fetch \"{key}\" for \"{machine}\": {error}");
        }
      };
    }

    response.status_code = HttpStatusCode::Status200;
    response.body = Body::from(serialised_data);

    RouteResult::Respond(connection)
  })
}
