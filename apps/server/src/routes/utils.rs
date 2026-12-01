use http::{http_status_codes::HttpStatusCode, response::Response};
use watchtower_server::server::ServerRequest;

pub fn respond_if_unauthenticated(
  request: &ServerRequest,
  response: &mut Response,
  server_password: &str,
) -> bool {
  let authenticated = authenticate(request, server_password);

  if !authenticated {
    println!("Received unauthenticated request");
    response.status_code = HttpStatusCode::Status401;
  }

  authenticated
}

fn authenticate(request: &ServerRequest, server_password: &str) -> bool {
  let submitted_password =
    match request.http_request.headers.get_header("Authorization") {
      Some(password) => password,
      None => &String::new(),
    };

  submitted_password == server_password
}

pub fn invalid_body_error(response: &mut Response) {
  response.status_code = HttpStatusCode::Status400;
}
