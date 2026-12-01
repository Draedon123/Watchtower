use std::{error::Error, fmt::Display};

use tokio::{
  io::{AsyncWriteExt, BufReader, BufWriter},
  net::{
    TcpStream,
    tcp::{OwnedReadHalf, OwnedWriteHalf},
  },
};

use crate::{
  request::Request,
  response::{HttpReadError, Response},
};

#[derive(Debug)]
pub struct HttpConnection {
  reader: BufReader<OwnedReadHalf>,
  writer: BufWriter<OwnedWriteHalf>,
}

impl HttpConnection {
  pub fn new(stream: TcpStream) -> Self {
    let (read, write) = stream.into_split();
    let reader = BufReader::new(read);
    let writer = BufWriter::new(write);

    Self { reader, writer }
  }

  pub async fn send_request(
    &mut self,
    request: &mut Request,
  ) -> Result<Response, RequestError> {
    self.send_request_rude(request).await?;
    Response::read_from_buffer(&mut self.reader)
      .await
      .map_err(RequestError::ResponseReadError)
  }

  /// Does not wait for or read response
  pub async fn send_request_rude(
    &mut self,
    request: &mut Request,
  ) -> Result<(), RequestError> {
    request.body.set_headers(&mut request.headers);

    self
      .writer
      .write_all(request.serialise_header().as_bytes())
      .await
      .map_err(RequestError::BufferError)?;
    request
      .body
      .write(&mut self.writer)
      .await
      .map_err(RequestError::BufferError)?;
    self
      .writer
      .flush()
      .await
      .map_err(RequestError::BufferError)?;

    Ok(())
  }

  pub async fn send_response(
    &mut self,
    response: &mut Response,
  ) -> Result<(), std::io::Error> {
    response.body.set_headers(&mut response.headers);

    self
      .writer
      .write_all(response.serialise_header().as_bytes())
      .await?;

    response.body.write(&mut self.writer).await?;
    self.writer.flush().await?;

    Ok(())
  }

  pub fn into_stream(self) -> TcpStream {
    self
      .reader
      .into_inner()
      .reunite(self.writer.into_inner())
      // .reunite should only fail if the two halves were from different sockets, which should be
      // impossible, given the private .reader and .writer fields
      .expect("Read and write halves should be from same TcpStream")
  }

  pub fn get_reader(&mut self) -> &mut BufReader<OwnedReadHalf> {
    &mut self.reader
  }

  pub fn get_writer(&mut self) -> &mut BufWriter<OwnedWriteHalf> {
    &mut self.writer
  }
}

#[derive(Debug)]
pub enum RequestError {
  BufferError(std::io::Error),
  ResponseReadError(HttpReadError),
}

impl Error for RequestError {}

impl Display for RequestError {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    match self {
      Self::BufferError(error) => {
        write!(f, "Failed to write to buffer: {error}")
      }
      Self::ResponseReadError(error) => {
        write!(f, "Failed to read response: {error}")
      }
    }
  }
}
