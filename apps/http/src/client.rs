use std::{error::Error, fmt::Display, time::Duration};

use misc::uri::Uri;
use tokio::{net::TcpStream, time::sleep};

use crate::{
  header::Headers,
  http_connection::{HttpConnection, RequestError},
  http_method::HttpMethod,
  request::Request,
  response::Response,
};

const DEFAULT_HTTP_PORT: u16 = 80;

pub struct Client {
  pub default_headers: Headers,

  pub connection: Option<HttpConnection>,
  host: String,
  port: u16,
}

impl Client {
  pub fn new() -> Self {
    Self {
      connection: None,
      host: String::new(),
      port: 0,
      default_headers: Headers::new(),
    }
  }

  pub async fn request(
    &mut self,
    method: HttpMethod,
    uri: Uri,
    headers: Option<Headers>,
  ) -> Result<Request, ClientError> {
    if uri.scheme != "http" {
      return Err(ClientError::UnrecognisedScheme);
    };

    let port = uri.get_port().unwrap_or(DEFAULT_HTTP_PORT);

    if self.host != uri.get_host() || self.port != port {
      let stream = TcpStream::connect((uri.get_host(), port))
        .await
        .map_err(ClientError::ConnectionError)?;

      self.host = uri.get_host().to_owned();
      self.port = port;
      self.connection = Some(HttpConnection::new(stream));
    };

    if self.connection.is_none() {
      return Err(ClientError::Disconnected);
    }

    let mut request = Request::new();
    request.method = method;
    request.uri = uri;

    request.headers = match headers {
      Some(headers) => Headers::combine(&self.default_headers, &headers),
      // TODO: don't clone headers every time
      None => self.default_headers.clone(),
    };

    Ok(request)
  }

  /// Does not wait for or read response
  pub async fn request_rude(
    &mut self,
    request: &mut Request,
  ) -> Result<(), ClientError> {
    match self.connection.as_mut() {
      Some(connection) => Ok(
        connection
          .request_rude(request)
          .await
          .map_err(ClientError::RequestError)?,
      ),
      None => Err(ClientError::Disconnected),
    }
  }

  pub async fn respond(
    &mut self,
    response: &mut Response,
  ) -> Result<(), ClientError> {
    match self.connection.as_mut() {
      Some(connection) => Ok(
        connection
          .respond(response)
          .await
          .map_err(ClientError::ResponseError)?,
      ),
      None => Err(ClientError::Disconnected),
    }
  }

  pub async fn reconnect_loop(&mut self, timeout_ms: u64) {
    loop {
      if let Err(error) = self.try_reconnect_once().await {
        eprintln!(
          "Failed to reconnect to {}:{}. Error: {error}",
          self.host, self.port
        );
      };

      sleep(Duration::from_millis(timeout_ms)).await;
    }
  }

  pub async fn try_reconnect_once(&mut self) -> Result<(), ClientError> {
    let stream = TcpStream::connect((&self.host as &str, self.port))
      .await
      .map_err(ClientError::ConnectionError)?;
    self.connection = Some(HttpConnection::new(stream));

    Ok(())
  }
}

impl Default for Client {
  fn default() -> Self {
    Self::new()
  }
}

#[derive(Debug)]
pub enum ClientError {
  ConnectionError(std::io::Error),
  Disconnected,
  RequestError(RequestError),
  ResponseError(std::io::Error),
  UnrecognisedScheme,
}

impl Error for ClientError {}

impl Display for ClientError {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    match self {
      Self::ConnectionError(error) => write!(f, "Failed to connect: {error}"),
      Self::Disconnected => write!(f, "Client is disconnected"),
      Self::RequestError(error) => write!(f, "Request failed: {error}"),
      Self::ResponseError(error) => {
        write!(f, "Failed to send response: {error}")
      }
      Self::UnrecognisedScheme => write!(f, "Unrecognised URI scheme"),
    }
  }
}
