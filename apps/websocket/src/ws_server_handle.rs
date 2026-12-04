use http::{http_connection::HttpConnection, request::Request};
use tokio::sync::{mpsc, oneshot};

use crate::{
  handshake::Handshake,
  server_client::Event,
  ws_message::{WsError, WsMessage, WsMessageType, WsReply},
  ws_status_code::WsStatusCode,
};

pub struct WsServerHandle {
  server_tx: mpsc::Sender<WsMessage>,
  request_tx: mpsc::Sender<ClientRequest>,
}

impl WsServerHandle {
  pub fn new(
    server_tx: mpsc::Sender<WsMessage>,
    request_tx: mpsc::Sender<ClientRequest>,
  ) -> Self {
    Self {
      server_tx,
      request_tx,
    }
  }

  #[allow(clippy::result_large_err)]
  pub async fn handle_http_request(
    &self,
    id: String,
    request: &Request,
    connection: HttpConnection,
  ) -> Result<Option<WsReply>, (WsError, HttpConnection)> {
    match Handshake::from_request(request) {
      Ok(handshake) => {
        let (tx, rx) = oneshot::channel::<WsReply>();

        if self
          .server_tx
          .send(WsMessage {
            message: WsMessageType::NewClient(
              id,
              connection.into_stream(),
              handshake,
            ),
            reply_tx: tx,
          })
          .await
          .is_err()
        {
          return Ok(Some(WsReply::Err(WsError::ChannelCommunicationFail)));
        };

        let reply = rx.await;

        Ok(reply.ok())
      }
      Err(error) => Err((WsError::HandshakeFail(error), connection)),
    }
  }

  pub async fn send_text(&self, client_id: String, text: String) -> WsReply {
    self
      .send_message_to_server(WsMessageType::SendText(client_id, text))
      .await
  }

  pub async fn send_binary(
    &self,
    client_id: String,
    payload: Vec<u8>,
  ) -> WsReply {
    self
      .send_message_to_server(WsMessageType::SendBinary(client_id, payload))
      .await
  }

  pub async fn send_ping(
    &self,
    client_id: String,
    payload: Option<Vec<u8>>,
  ) -> WsReply {
    self
      .send_message_to_server(WsMessageType::Ping(client_id, payload))
      .await
  }

  pub async fn close(
    &self,
    client_id: String,
    payload: Option<(WsStatusCode, Option<String>)>,
  ) -> WsReply {
    self
      .send_message_to_server(WsMessageType::Close(client_id, payload))
      .await
  }

  async fn send_message_to_server(&self, message: WsMessageType) -> WsReply {
    let (tx, rx) = oneshot::channel::<WsReply>();

    if self
      .server_tx
      .send(WsMessage::new(message, tx))
      .await
      .is_err()
    {
      return WsReply::Err(WsError::ChannelCommunicationFail);
    };

    match rx.await {
      Ok(reply) => reply,
      Err(_) => WsReply::Err(WsError::NoReplyReceived),
    }
  }

  pub async fn get_event_receiver(
    &self,
    client_id: String,
  ) -> Result<mpsc::Receiver<Event>, WsError> {
    let (reply_tx, reply_rx) =
      oneshot::channel::<Option<mpsc::Receiver<Event>>>();
    let request = ClientRequest {
      client_id,
      reply_tx,
    };

    if self.request_tx.send(request).await.is_err() {
      return Err(WsError::ChannelCommunicationFail);
    };

    match reply_rx.await {
      Ok(Some(receiver)) => Ok(receiver),
      Ok(None) => Err(WsError::KeyNotFound),
      Err(_) => Err(WsError::NoReplyReceived),
    }
  }
}

pub struct ClientRequest {
  pub client_id: String,
  pub reply_tx: oneshot::Sender<Option<mpsc::Receiver<Event>>>,
}
