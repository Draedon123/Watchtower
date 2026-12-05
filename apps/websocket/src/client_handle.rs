use crypto::base_64;
use http::{
  header::Headers, http_connection::HttpConnection, http_method::HttpMethod,
  http_status_codes::HttpStatusCode, request::Request, response::Response,
};
use misc::uri::Uri;
use rand::Rng;
use tokio::{
  net::TcpStream,
  sync::{mpsc, oneshot},
};

use crate::{
  handshake::HandshakeFail,
  server_client::{Command, CommandType, Event, ServerClient},
  utils::get_accept_key,
  ws_message::{WsError, WsReply},
  ws_status_code::WsStatusCode,
};

#[derive(Clone)]
pub struct ClientHandle {
  command_tx: mpsc::Sender<Command>,
  rng: rand::rngs::SmallRng,
}

impl ClientHandle {
  #[allow(clippy::result_large_err)]
  pub async fn new(
    uri: Uri,
    client_id: String,
    base_headers: Option<Headers>,
  ) -> Result<(Self, mpsc::Receiver<Event>), (HandshakeFail, Option<String>)>
  {
    let (command_tx, command_rx) = mpsc::channel::<Command>(32);
    let (event_tx, event_rx) = mpsc::channel::<Event>(32);

    let stream =
      TcpStream::connect((uri.get_host(), uri.get_port().unwrap_or(80)))
        .await
        .map_err(|error| {
          (HandshakeFail::SendFail(Some(error.to_string())), None)
        })?;

    let mut connection = HttpConnection::new(stream);
    let mut request = Request::new();
    let mut key = [0u8; 16];

    // TODO: use csprng
    rand::fill(&mut key);

    let key = base_64::encode(&key);
    // TODO: protocols + extensions
    let extensions: Vec<String> = Vec::new();
    let protocols: Vec<String> = Vec::new();

    let mut base_headers = base_headers.unwrap_or_default();
    base_headers
      .add_header("Upgrade", "websocket")
      .add_header("Connection", "Upgrade")
      .add_header("Host", uri.get_host())
      .add_header("Sec-WebSocket-Key", &key)
      .add_header("Sec-WebSocket-Extensions", &extensions.join(", "))
      .add_header("Sec-WebSocket-Protocol", &protocols.join(", "))
      .add_header("Sec-WebSocket-Version", "13");

    request.headers = base_headers;

    request.uri = uri;
    request.method = HttpMethod::Get;

    let response = connection.request(&mut request).await;

    match response {
      Ok(response) => {
        match Self::validate_response(&response, &extensions, &protocols, &key)
        {
          Ok(_) => {
            let rng: rand::rngs::SmallRng = rand::make_rng();
            let handle = Self { command_tx, rng };

            let mut client = ServerClient::new(
              connection.into_stream(),
              command_rx,
              event_tx,
              client_id,
            );

            tokio::spawn(async move { client.run().await });

            Ok((handle, event_rx))
          }
          Err(error) => {
            Err((error, response.body.utf8().ok().map(|body| body.to_owned())))
          }
        }
      }
      Err(error) => {
        Err((HandshakeFail::SendFail(Some(error.to_string())), None))
      }
    }
  }

  pub async fn send_text(&mut self, text: String) -> WsReply {
    let command = CommandType::SendText(text, Some(self.get_mask()));

    self.send_command(command).await
  }

  pub async fn send_binary(&mut self, payload: Vec<u8>) -> WsReply {
    let command = CommandType::SendBinary(payload, Some(self.get_mask()));

    self.send_command(command).await
  }

  pub async fn ping(&self, payload: Option<Vec<u8>>) -> WsReply {
    let command = CommandType::Ping(payload);

    self.send_command(command).await
  }

  pub async fn close(
    self,
    status_code_and_reason: Option<(WsStatusCode, Option<String>)>,
  ) -> WsReply {
    let command = CommandType::Close(status_code_and_reason);

    self.send_command(command).await
  }

  async fn send_command(&self, command: CommandType) -> WsReply {
    let (reply_tx, reply_rx) = oneshot::channel::<WsReply>();
    let command = Command { command, reply_tx };

    if self.command_tx.send(command).await.is_ok() {
      match reply_rx.await {
        Ok(reply) => reply,
        Err(_) => Err(WsError::ChannelCommunicationFail),
      }
    } else {
      Err(WsError::ChannelCommunicationFail)
    }
  }

  fn get_mask(&mut self) -> u32 {
    // TODO: use csprng
    self.rng.next_u32()
  }

  // TODO: return Result
  fn validate_response(
    response: &Response,
    available_extensions: &[String],
    available_protocols: &[String],
    key: &str,
  ) -> Result<(), HandshakeFail> {
    if let HttpStatusCode::Status101 = response.status_code {
    } else {
      return Err(HandshakeFail::InvalidStatusCode(
        response.status_code.clone(),
      ));
    }

    let upgrade = response.headers.get_header("Upgrade");
    if !upgrade.is_none_or(|upgrade| upgrade.eq_ignore_ascii_case("websocket"))
    {
      return Err(HandshakeFail::InvalidUpgradeHeader(
        upgrade.cloned().unwrap_or_default(),
      ));
    }

    let connection = response.headers.get_header("Connection");
    if !connection
      .is_none_or(|connection| connection.eq_ignore_ascii_case("upgrade"))
    {
      return Err(HandshakeFail::InvalidConnectionHeader(
        connection.cloned().unwrap_or_default(),
      ));
    }

    let accept = response.headers.get_header("Sec-WebSocket-Accept");
    if accept.is_none_or(|accept| accept.trim() != get_accept_key(key)) {
      return Err(HandshakeFail::InvalidAcceptHeader(
        accept.cloned().unwrap_or_default(),
      ));
    }

    let accepted_extensions = &response
      .headers
      .get_headers("Sec-WebSocket-Extensions")
      .unwrap_or_default();
    let unrecognised_extension =
      accepted_extensions.iter().find(|accepted_extension| {
        available_extensions
          .iter()
          .find(|extension| *extension == *accepted_extension)
          .is_none()
      });

    if let Some(extension) = unrecognised_extension {
      return Err(HandshakeFail::UnrecognisedExtension(
        (*extension).to_owned(),
      ));
    }

    let protocol = response.headers.get_header("Sec-WebSocket-Protocol");
    let unrecognised_protocol = protocol.and_then(|accepted_protocol| {
      available_protocols
        .iter()
        .find(|protocol| *protocol == accepted_protocol)
    });

    if let Some(protocol) = unrecognised_protocol {
      return Err(HandshakeFail::UnrecognisedProtocol(protocol.clone()));
    }

    Ok(())
  }
}
