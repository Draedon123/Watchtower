use std::{error::Error, fmt::Display};

use tokio::io::{AsyncBufRead, AsyncBufReadExt};

use crate::{
  body::Body,
  header::Headers,
  http_parser::{HttpParseError, parse_http_headers_and_content},
  http_status_codes::HttpStatusCode,
};

#[derive(Debug)]
pub struct Response {
  pub headers: Headers,
  pub status_code: HttpStatusCode,
  pub body: Body,
}

impl Response {
  pub fn new() -> Self {
    Self {
      headers: Headers::new(),
      status_code: HttpStatusCode::Unknown(0),
      body: Body::None,
    }
  }

  pub fn serialise_header(&self) -> String {
    format!(
      "HTTP/1.1 {} {}\r\n{}\r\n",
      self.status_code.get_code(),
      self.status_code.get_message(),
      self.headers.serialise(),
    )
  }

  pub async fn read_from_buffer<R>(
    buffer: &mut R,
  ) -> Result<Self, HttpReadError>
  where
    R: AsyncBufRead + Unpin,
  {
    let mut start_line = String::new();

    let bytes_read = buffer
      .read_line(&mut start_line)
      .await
      .map_err(HttpReadError::BufferReadError)?;

    if bytes_read == 0 {
      return Err(HttpReadError::ConnectionClosed);
    }

    let (headers, body) = parse_http_headers_and_content(buffer)
      .await
      .map_err(HttpReadError::ParseError)?;
    let status_code =
      Self::parse_start_line(&start_line).map_err(HttpReadError::ParseError)?;

    Ok(Self {
      headers,
      body,
      status_code,
    })
  }

  fn parse_start_line(line: &str) -> Result<HttpStatusCode, HttpParseError> {
    let mut split = line.split(" ");
    // HTTP Version, e.g., HTTP/1.1
    split.next();
    let status_code = split.next().ok_or(HttpParseError::MalformedStartLine)?;
    let status_code = status_code
      .parse::<u16>()
      .map_err(|_| HttpParseError::MalformedStartLine)?;
    let status_code = HttpStatusCode::from(status_code);

    Ok(status_code)
  }
}

impl Default for Response {
  fn default() -> Self {
    Self::new()
  }
}

#[derive(Debug)]
pub enum HttpReadError {
  BufferReadError(std::io::Error),
  ConnectionClosed,
  ParseError(HttpParseError),
}

impl Error for HttpReadError {}

impl Display for HttpReadError {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    match self {
      Self::BufferReadError(error) => {
        write!(f, "Failed to read from buffer: {error}")
      }
      Self::ConnectionClosed => write!(f, "Connection closed"),
      Self::ParseError(error) => write!(f, "Failed to parse response: {error}"),
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn start_lines() {
    assert_eq!(
      Response::parse_start_line("HTTP/1.1 403 Forbidden")
        .expect("Start line is valid"),
      HttpStatusCode::Status403
    );
  }
}
