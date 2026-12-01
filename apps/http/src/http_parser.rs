use std::{error::Error, fmt::Display};

use tokio::io::{AsyncBufRead, AsyncBufReadExt, AsyncReadExt};

use crate::{body::Body, header::Headers};

/// Assumes the Start Line has been read already
pub async fn parse_http_headers_and_content<R>(
  buffer_reader: &mut R,
) -> Result<(Headers, Body), HttpParseError>
where
  R: AsyncBufRead + Unpin,
{
  let mut headers = Headers::new();

  loop {
    let mut line = String::new();

    let bytes_read = buffer_reader
      .read_line(&mut line)
      .await
      .map_err(HttpParseError::BufferReadError)?;

    // reached EOF
    // TODO don't error out when connection closed
    if bytes_read == 0 {
      return Err(HttpParseError::ConnectionClosed);
    }

    if line == "\r\n" || line == "\n" || line.is_empty() {
      break;
    }

    if let Err(error) = headers.add_header_line(&line) {
      eprintln!("{error}");
    };
  }

  // TODO: account for chunked transfer

  let content_length = headers
    .get_header("Content-Length")
    .map(|length| length.parse::<usize>().unwrap_or(0));

  let transfer_encoding = headers.get_header("Transfer-Encoding");

  let body = match (content_length, transfer_encoding) {
    (Some(content_length),_) if content_length > 0 => {
      read_unchunked_body(buffer_reader, content_length).await.map_err(HttpParseError::BufferReadError)?
    }
    (Some(_), _) /*if content_length == 0 */ => Body::None,
    (None, Some(encoding)) if encoding == "chunked" => read_chunked_body(buffer_reader).await?,
    (None, Some(_)) /* if encoding != "chunked" */ => todo!(),
    (None, None) => Body::None,
  };

  Ok((headers, body))
}

async fn read_unchunked_body<R>(
  buffer_reader: &mut R,
  body_length: usize,
) -> Result<Body, std::io::Error>
where
  R: AsyncBufRead + Unpin,
{
  let mut body = vec![0u8; body_length];
  buffer_reader.read_exact(&mut body).await?;

  Ok(Body::Binary(body))
}

async fn read_chunked_body<R>(
  buffer_reader: &mut R,
) -> Result<Body, HttpParseError>
where
  R: AsyncBufRead + Unpin,
{
  let mut body = Vec::<u8>::new();
  loop {
    let mut line = String::new();

    let bytes_read = buffer_reader
      .read_line(&mut line)
      .await
      .map_err(HttpParseError::BufferReadError)?;

    // reached EOF
    // TODO don't error out when connection closed
    if bytes_read == 0 {
      return Err(HttpParseError::ConnectionClosed);
    }

    if line.is_empty() {
      break;
    }

    let chunk_size = line
      .strip_suffix("\r\n")
      .and_then(|size| usize::from_str_radix(size, 16).ok())
      .ok_or(HttpParseError::MalformedContentLength)?;

    // end of body
    if chunk_size == 0 {
      break;
    }

    let current_body_size = body.len();
    body.resize(current_body_size + chunk_size, 0);

    let bytes_read = buffer_reader
      .read_exact(&mut body[current_body_size..])
      .await
      .map_err(HttpParseError::BufferReadError)?;

    if bytes_read != chunk_size {
      return Err(HttpParseError::ContentLengthMismatch);
    }

    // read and discard the trailing \r\n on the chunk
    let mut dump = [0u8, 0u8];
    buffer_reader
      .read_exact(&mut dump)
      .await
      .map_err(HttpParseError::BufferReadError)?;
  }

  Ok(Body::from(body))
}

#[derive(Debug)]
pub enum HttpParseError {
  BufferReadError(std::io::Error),
  ConnectionClosed,
  MalformedContentLength,
  ContentLengthMismatch,
  MalformedStartLine,
  MalformedURI,
}

impl Error for HttpParseError {}

impl Display for HttpParseError {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    match self {
      Self::BufferReadError(error) => {
        write!(f, "Failed to read from buffer: {error}")
      }
      Self::ConnectionClosed => write!(f, "Connection closed"),
      Self::MalformedContentLength => write!(f, "Malformed content length"),
      Self::ContentLengthMismatch => write!(f, "Content length mismatch"),
      Self::MalformedStartLine => write!(f, "Malformed start line"),
      Self::MalformedURI => write!(f, "Malformed URI"),
    }
  }
}

#[cfg(test)]
mod tests {
  use tokio::io::BufReader;

  use super::*;

  #[tokio::test]
  async fn read_chunked() {
    // https://developer.mozilla.org/en-US/docs/Web/HTTP/Reference/Headers/Transfer-Encoding
    let body = b"7\r\n\
    Welcome\r\n\
    1c\r\n\
    to Mozilla Developer Network\r\n\
    0\r\n\
    \r\n" as &[u8];

    let mut buffer_reader = BufReader::new(body);

    assert_eq!(
      read_chunked_body(&mut buffer_reader)
        .await
        .expect("Body should be valid")
        .utf8()
        .expect("Body should contain valid UTF8"),
      "Welcometo Mozilla Developer Network"
    );
  }
}
