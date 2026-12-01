use crate::header::Headers;
use crate::http_method::HttpMethod;
use crate::http_parser::{HttpParseError, parse_http_headers_and_content};
use crate::{body::Body, response::HttpReadError};

use misc::uri::Uri;
use tokio::io::{AsyncBufRead, AsyncBufReadExt};

#[derive(Debug)]
pub struct Request {
  pub method: HttpMethod,
  pub uri: Uri,
  pub headers: Headers,
  pub body: Body,
}

impl Request {
  pub fn new() -> Self {
    Self {
      method: HttpMethod::Get,
      uri: Uri::default(),
      headers: Headers::new(),
      body: Body::None,
    }
  }

  pub fn serialise_header(&self) -> String {
    format!(
      "{} {} HTTP/1.1\r\n{}\r\n",
      self.method,
      Uri::percent_encode(&self.uri.path),
      self.headers.serialise()
    )
  }

  pub async fn read_from_buffer<R>(
    buffer: &mut R,
  ) -> Result<Self, HttpReadError>
  where
    R: AsyncBufRead + Unpin,
  {
    let mut start_line = String::new();

    buffer.read_line(&mut start_line).await.map_err(|error| {
      match error.kind() {
        std::io::ErrorKind::ConnectionReset => HttpReadError::ConnectionClosed,
        _ => HttpReadError::BufferReadError(error),
      }
    })?;

    let (headers, body) = parse_http_headers_and_content(buffer)
      .await
      .map_err(HttpReadError::ParseError)?;
    let (method, path) =
      Self::parse_start_line(&start_line).map_err(HttpReadError::ParseError)?;

    let request = Self {
      method,
      uri: path,
      headers,
      body,
    };

    Ok(request)
  }

  fn parse_start_line(line: &str) -> Result<(HttpMethod, Uri), HttpParseError> {
    let mut split = line.split(" ");
    let method = split
      .next()
      .ok_or(HttpParseError::MalformedStartLine)
      .map(HttpMethod::from)?;
    let path = split
      .next()
      .ok_or(HttpParseError::MalformedStartLine)
      .map(Uri::new)?
      .map_err(|_| HttpParseError::MalformedURI)?;

    Ok((method, path))
  }
}

impl Default for Request {
  fn default() -> Self {
    Self::new()
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn start_lines() {
    assert_eq!(
      Request::parse_start_line("POST /users HTTP/1.1")
        .expect("Start line is valid"),
      (
        HttpMethod::Post,
        Uri::new("/users").expect("/users is a valid, relative URI")
      )
    );
  }
}
