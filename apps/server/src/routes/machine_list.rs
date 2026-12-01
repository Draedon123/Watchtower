use std::{pin::Pin, sync::Arc};

use http::{
  body::Body, http_connection::HttpConnection,
  http_status_codes::HttpStatusCode, response::Response,
};
use tokio::sync::RwLock;
use watchtower_server::{data::Data, route::RouteResult};

pub fn machine_list(
  response: &mut Response,
  connection: HttpConnection,
  data: Arc<RwLock<Data>>,
) -> Pin<Box<impl Future<Output = RouteResult>>> {
  Box::pin(async move {
    {
      response.status_code = HttpStatusCode::Status200;
      response.body = Body::from(
        data
          .read()
          .await
          .list_machines()
          .iter()
          .map(|string| string.as_str())
          .collect::<Vec<_>>()
          .join("\n"),
      );

      RouteResult::Respond(connection)
    }
  })
}
