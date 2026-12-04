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

pub fn machine_stats(
  request: &ServerRequest,
  response: &mut Response,
  connection: HttpConnection,
  data: Arc<RwLock<Data>>,
) -> Pin<Box<impl Future<Output = RouteResult>>> {
  Box::pin(async move {
    let data = data.read().await;

    let key = request
      .slugs
      .get("key")
      .expect("[key] slug is present in route path");
    let body = match request.http_request.body.utf8() {
      Ok(body) => body,
      Err(_) => {
        invalid_body_error(response);
        return RouteResult::Respond(connection);
      }
    };
    // TODO: optimise
    let machines: Vec<_> = if body.is_empty() {
      data
        .list_machines()
        .iter()
        .map(|machine| machine as &str)
        .collect()
    } else {
      body.lines().collect()
    };

    let mut serialised_data = String::new();

    for machine in machines {
      let recent_data = data.get_machine_data(machine, key);

      match recent_data {
        Ok(data_entry) => {
          serialised_data
            .push_str(&format!("{machine}\n{}\n", data_entry.serialise()));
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
