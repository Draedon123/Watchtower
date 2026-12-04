use tokio::{
  io::AsyncWriteExt,
  net::{
    TcpStream,
    tcp::{OwnedReadHalf, OwnedWriteHalf},
  },
  sync::{mpsc, oneshot},
};

use crate::{
  frame::{Frame, FrameError, OpCode},
  ws_message::{WsError, WsReply},
  ws_status_code::WsStatusCode,
};

pub struct ServerClient {
  reader: OwnedReadHalf,
  writer: OwnedWriteHalf,
  command_rx: mpsc::Receiver<Command>,
  event_tx: mpsc::Sender<Event>,
  client_id: String,
}

impl ServerClient {
  pub fn new(
    socket: TcpStream,
    command_rx: mpsc::Receiver<Command>,
    event_tx: mpsc::Sender<Event>,
    client_id: String,
  ) -> Self {
    let (reader, writer) = socket.into_split();

    Self {
      reader,
      writer,
      command_rx,
      event_tx,
      client_id,
    }
  }

  /// Blocks the thread
  pub async fn run(&mut self) {
    loop {
      tokio::select! {
        command = self.command_rx.recv() => {
          match command {
            Some(command) => self.run_command(command).await,
            None => {
              eprintln!("Connection closed");
              break;
            }
          }
        }
        frame = Frame::from_buffer(&mut self.reader) => {
          match frame {
            Ok(frame) => {
              self.send_frame(frame).await;
            }
            Err(error) => {
              match error {
                FrameError::ReachedBufferEOF => {},
                _ => {
                  eprintln!("Received invalid frame from client: {error}");
                }
              };

              break;
            }
          }
        }
      }
    }
  }

  async fn run_command(&mut self, command: Command) {
    let result = match command.command {
      CommandType::SendText(message, mask) => {
        let frame = Frame::from_string(message, mask);

        self.write_frame_and_reply(frame, command.reply_tx).await
      }
      CommandType::SendBinary(bytes, mask) => {
        let frame = Frame::from_bytes(bytes, mask);

        self.write_frame_and_reply(frame, command.reply_tx).await
      }
      CommandType::Ping(payload) => match Frame::ping(payload, None) {
        Ok(frame) => self.write_frame_and_reply(frame, command.reply_tx).await,
        Err(error) => Err(WsError::FrameError(error)),
      },
      CommandType::Pong(payload) => match Frame::pong(payload, None) {
        Ok(frame) => self.write_frame_and_reply(frame, command.reply_tx).await,
        Err(error) => Err(WsError::FrameError(error)),
      },
      CommandType::Close(payload) => match Frame::close(payload, None) {
        Ok(frame) => {
          let result =
            self.write_frame_and_reply(frame, command.reply_tx).await;
          self.close().await;

          result
        }
        Err(error) => Err(WsError::FrameError(error)),
      },
    };

    if let Err(error) = result {
      eprintln!("{}", error);
    }
  }

  async fn write_frame_and_reply(
    &mut self,
    frame: Frame,
    reply_tx: oneshot::Sender<WsReply>,
  ) -> Result<(), WsError> {
    let write_result = frame.write_to_buffer(&mut self.writer).await;

    match write_result {
      Ok(_) => {
        let reply = Ok(String::from("Message sent successfully"));
        reply_tx
          .send(reply)
          .map_err(|_| WsError::ChannelCommunicationFail)
      }
      Err(error) => {
        if let FrameError::ReachedBufferEOF = error {
          self.close().await;
        }

        let reply = Err(WsError::FrameError(error));
        reply_tx
          .send(reply)
          .map_err(|_| WsError::ChannelCommunicationFail)
      }
    }
  }

  async fn send_frame(&mut self, frame: Frame) {
    let result = match frame.op_code {
      OpCode::Text => {
        let data = String::from_utf8(frame.payload);

        match data {
          Ok(data) => {
            let event = EventType::Text(data);
            self.send_event(event).await
          }
          Err(_) => Err(WsError::InvalidData),
        }
      }
      OpCode::Binary => {
        let event = EventType::Binary(frame.payload);
        self.send_event(event).await
      }
      OpCode::Ping => {
        let pong = Frame::pong(Some(frame.payload.clone()), None).unwrap();
        if let Err(error) = pong.write_to_buffer(&mut self.writer).await {
          eprintln!("Failed to send pong: {error}");
        };

        let event = EventType::Ping(frame.payload);
        self.send_event(event).await
      }
      OpCode::Pong => {
        let event = EventType::Pong(frame.payload);
        self.send_event(event).await
      }
      OpCode::Close => {
        let event = if frame.payload.len() >= 2 {
          let status_code = WsStatusCode::from_u16(u16::from_be_bytes([
            frame.payload[0],
            frame.payload[1],
          ]));

          if frame.payload.len() >= 3 {
            let reason = String::from_utf8(frame.payload[2..].to_vec());

            match reason {
              Ok(reason) => EventType::Close(status_code, Some(reason)),
              Err(error) => {
                eprintln!("Received invalid utf8 from client: {error}");
                EventType::Close(status_code, None)
              }
            }
          } else {
            EventType::Close(status_code, None)
          }
        } else {
          EventType::Close(WsStatusCode::NoStatus, None)
        };

        let result = self.send_event(event).await;
        let close_frame = Frame::close(
          Some((
            WsStatusCode::Normal,
            Some(String::from("Close requested by client")),
          )),
          None,
        );

        match close_frame {
          Ok(frame) => {
            if let Err(error) = frame.write_to_buffer(&mut self.writer).await {
              self.close().await;
              Err(WsError::FrameError(error))
            } else {
              self.close().await;
              result
            }
          }
          Err(FrameError::ReachedBufferEOF) => {
            self.close().await;
            result
          }
          Err(error) => {
            self.close().await;
            eprintln!("{}", error);

            result
          }
        }
      }
      _ => todo!(),
    };

    if let Err(WsError::FrameError(FrameError::ReachedBufferEOF)) = result {
      self.close().await;
    } else if let Err(error) = result {
      eprintln!("{}", error);
    }
  }

  async fn send_event(&self, event: EventType) -> Result<(), WsError> {
    self
      .event_tx
      .send(Event::new(event, self.client_id.clone()))
      .await
      .map_err(|_| WsError::ChannelCommunicationFail)
  }

  async fn close(&mut self) {
    self.writer.shutdown().await.unwrap();
  }
}

#[derive(Debug, Clone)]
pub struct Event {
  pub event: EventType,
  pub client_id: String,
}

impl Event {
  pub fn new(event: EventType, client_id: String) -> Self {
    Self { event, client_id }
  }
}

#[derive(Debug, Clone)]
pub enum EventType {
  Text(String),
  Binary(Vec<u8>),
  Ping(Vec<u8>),
  Pong(Vec<u8>),
  Close(WsStatusCode, Option<String>),
}

#[derive(Debug)]
pub struct Command {
  pub command: CommandType,
  pub reply_tx: oneshot::Sender<WsReply>,
}

impl Command {
  pub fn new(command: CommandType, reply_tx: oneshot::Sender<WsReply>) -> Self {
    Self { command, reply_tx }
  }
}

#[derive(Debug)]
pub enum CommandType {
  SendText(String, Option<u32>),
  SendBinary(Vec<u8>, Option<u32>),
  Close(Option<(WsStatusCode, Option<String>)>),
  Ping(Option<Vec<u8>>),
  Pong(Option<Vec<u8>>),
}
