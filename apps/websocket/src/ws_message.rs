use std::{error::Error, fmt::Display};

use tokio::{net::TcpStream, sync::oneshot};

use crate::{
  frame::FrameError,
  handshake::{Handshake, HandshakeFail},
  ws_status_code::WsStatusCode,
};

#[derive(Debug)]
pub struct WsMessage {
  pub message: WsMessageType,
  pub reply_tx: oneshot::Sender<WsReply>,
}

impl WsMessage {
  pub fn new(
    message: WsMessageType,
    reply_tx: oneshot::Sender<WsReply>,
  ) -> Self {
    Self { message, reply_tx }
  }
}

#[derive(Debug)]
pub enum WsMessageType {
  /// (Client ID, Socket)
  NewClient(String, TcpStream, Handshake),
  /// (Client ID, Message)
  SendText(String, String),
  /// (Client ID, Message)
  SendBinary(String, Vec<u8>),
  /// (Client ID, Payload)
  Ping(String, Option<Vec<u8>>),
  /// (Client ID, (Status Code, Reason))
  Close(String, Option<(WsStatusCode, Option<String>)>),
}

pub type WsReply = Result<String, WsError>;

#[derive(Debug)]
pub enum WsError {
  DuplicateKey(TcpStream),
  KeyNotFound,
  HandshakeFail(HandshakeFail),
  ChannelCommunicationFail,
  NoReplyReceived,
  InvalidData,
  FrameError(FrameError),
}

impl Error for WsError {}

impl Display for WsError {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    match self {
      Self::DuplicateKey(_) => write!(f, "Key already exists"),
      Self::KeyNotFound => write!(f, "Key not found"),
      Self::HandshakeFail(error) => error.fmt(f),
      Self::ChannelCommunicationFail => {
        write!(f, "[INTERNAL] Failed to send message across channel")
      }
      Self::NoReplyReceived => write!(f, "[INTERNAL] No reply received"),
      Self::InvalidData => write!(f, "Invalid data received"),
      Self::FrameError(error) => error.fmt(f),
    }
  }
}
