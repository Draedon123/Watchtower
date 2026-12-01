use std::pin::Pin;

use http::{
  body::Body, http_connection::HttpConnection,
  http_status_codes::HttpStatusCode, response::Response,
};
use watchtower_server::route::RouteResult;

pub fn root(
  response: &mut Response,
  connection: HttpConnection,
) -> Pin<Box<impl Future<Output = RouteResult>>> {
  Box::pin(async move {
    response.status_code = HttpStatusCode::Status200;
    response.body = Body::from("ok");

    RouteResult::Respond(connection)
  })
}
