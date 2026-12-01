use std::{pin::Pin, sync::Arc};

use http::{
  http_connection::HttpConnection, http_status_codes::HttpStatusCode,
  response::Response,
};
use tokio::sync::RwLock;
use watchtower_server::{
  data::Data, route::RouteResult, server::ServerRequest,
};

use crate::routes::utils::respond_if_unauthenticated;

pub fn machine_register(
  request: &ServerRequest,
  response: &mut Response,
  connection: HttpConnection,
  data: Arc<RwLock<Data>>,
  server_password: Arc<String>,
) -> Pin<Box<impl Future<Output = RouteResult>>> {
  Box::pin(async move {
    {
      if !respond_if_unauthenticated(request, response, &server_password) {
        return RouteResult::Respond(connection);
      };

      let machine = request
        .slugs
        .get("machine")
        .expect("[machine] slug is present in route path");

      response.status_code = if data
        .write()
        .await
        .register_machine(request.request_id, machine)
      {
        HttpStatusCode::Status200
      } else {
        HttpStatusCode::Status400
      };

      RouteResult::Respond(connection)
    }
  })
}
