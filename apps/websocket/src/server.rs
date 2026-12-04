use std::collections::{HashMap, hash_map::Entry};

use http::{
  header::Headers, http_connection::HttpConnection,
  http_status_codes::HttpStatusCode,
};
use tokio::{
  net::TcpStream,
  sync::{mpsc, oneshot},
  task::JoinSet,
};

use crate::{
  handshake::{Handshake, HandshakeFail},
  server_client::{Command, CommandType, Event, EventType, ServerClient},
  utils::get_accept_key,
  ws_message::{WsError, WsMessage, WsMessageType, WsReply},
  ws_server_handle::{ClientRequest, WsServerHandle},
};

pub struct Server {
  event_rx: mpsc::Receiver<Event>,
  event_tx: mpsc::Sender<Event>,
  handle_rx: mpsc::Receiver<WsMessage>,
  handle_tx: mpsc::Sender<WsMessage>,
  client_request_rx: mpsc::Receiver<ClientRequest>,
  client_request_tx: mpsc::Sender<ClientRequest>,
  private_client_handles: HashMap<String, mpsc::Sender<Command>>,
  public_client_handles: HashMap<String, Vec<mpsc::Sender<Event>>>,
}

impl Server {
  pub fn new() -> Self {
    let (handle_tx, handle_rx) = mpsc::channel::<WsMessage>(128);
    let (event_tx, event_rx) = mpsc::channel::<Event>(32);
    let (client_request_tx, client_request_rx) =
      mpsc::channel::<ClientRequest>(32);

    Self {
      event_rx,
      event_tx,
      handle_tx,
      handle_rx,
      client_request_rx,
      client_request_tx,
      private_client_handles: HashMap::new(),
      public_client_handles: HashMap::new(),
    }
  }

  pub fn get_handle(&self) -> WsServerHandle {
    WsServerHandle::new(self.handle_tx.clone(), self.client_request_tx.clone())
  }

  /// Blocks thread
  pub async fn start(&mut self) {
    loop {
      tokio::select! {
        message = self.handle_rx.recv() => {
          match message {
            Some(message) => {
              self.handle_message(message).await;
            }
            None => {
              println!("WebSocket Server stopped");
              break;
            }
          }
        }

        event = self.event_rx.recv() => {
          match event {
            Some(event) => {
              self.handle_event(event).await;
            }
            None => {
              println!("WebSocket Server stopped");
              break;
            }
          }
        }

        request = self.client_request_rx.recv() => {
          match request {
            Some(request) => {
              self.handle_client_request(request).await;
            }
            None => {
              println!("WebSocket Server stopped");
              break;
            }
          }
        }
      }
    }
  }

  async fn handle_message(&mut self, message: WsMessage) {
    let result = match message.message {
      WsMessageType::NewClient(client_id, socket, handshake) => {
        self
          .add_client(client_id, socket, message.reply_tx, handshake)
          .await
      }
      WsMessageType::SendText(client_id, payload) => {
        self
          .send_command_to_client(
            client_id,
            CommandType::SendText(payload, None),
            message.reply_tx,
          )
          .await
      }
      WsMessageType::SendBinary(client_id, payload) => {
        self
          .send_command_to_client(
            client_id,
            CommandType::SendBinary(payload, None),
            message.reply_tx,
          )
          .await
      }
      WsMessageType::Ping(client_id, payload) => {
        self
          .send_command_to_client(
            client_id,
            CommandType::Ping(payload),
            message.reply_tx,
          )
          .await
      }
      WsMessageType::Close(client_id, payload) => {
        let result = self
          .send_command_to_client(
            client_id.clone(),
            CommandType::Close(payload),
            message.reply_tx,
          )
          .await;

        self.private_client_handles.remove(&client_id);
        self.public_client_handles.remove(&client_id);

        result
      }
    };

    if let Err(error) = result {
      eprintln!("{}", error);
    }
  }

  async fn handle_event(&mut self, event: Event) {
    if !self.private_client_handles.contains_key(&event.client_id) {
      eprintln!("Client {} not found", event.client_id);
      return;
    };

    match event.event {
      EventType::Close(status_code, reason) => {
        self.private_client_handles.remove(&event.client_id);

        println!(
          "Closed connection \"{}\". Status: {:#?}. Reason: {:#?}",
          event.client_id, status_code, reason
        );

        if let Some(tx) = self.public_client_handles.remove(&event.client_id) {
          let mut joinset = JoinSet::new();

          for tx in tx {
            // TODO: stop cloning everything
            let client_id = event.client_id.clone();
            let status_code = status_code.clone();
            let reason = reason.clone();

            joinset.spawn(async move {
              tx.send(Event {
                event: EventType::Close(status_code, reason),
                client_id,
              })
              .await
            });
          }

          let client_id = event.client_id.clone();
          while let Some(result) = joinset.join_next().await {
            let client_id = client_id.clone();
            let status_code = status_code.clone();
            let reason = reason.clone();

            match result {
              Ok(Ok(_)) => {}
              Ok(Err(error)) => {
                eprintln!(
                  "Failed to forward event from server. Event: {:#?}. Error: {error}",
                  Event::new(EventType::Close(status_code, reason), client_id)
                );
              }
              Err(error) => {
                eprintln!(
                  "Failed to forward event from server. Event: {:#?}. Error: {error}",
                  Event::new(EventType::Close(status_code, reason), client_id)
                );
              }
            }
          }
        }
      }
      _ => {
        // TODO: fix code duplication
        if let Some(txs) = self.public_client_handles.get_mut(&event.client_id)
        {
          let mut joinset = JoinSet::new();

          // TODO: stop cloning everything
          for tx in txs.clone() {
            if tx.is_closed() {
              txs.swap_remove(
                txs
                  .iter()
                  .position(|sender| sender.same_channel(&tx))
                  .unwrap(),
              );

              continue;
            }

            let event = event.clone();

            joinset.spawn(async move { tx.send(event).await });
          }

          while let Some(result) = joinset.join_next().await {
            let event = event.clone();

            match result {
              Ok(Ok(_)) => {}
              Ok(Err(error)) => {
                eprintln!(
                  "Failed to forward event from server. Event: {:#?}. Error: {error}",
                  event
                );
              }
              Err(error) => {
                eprintln!(
                  "Failed to forward event from server. Event: {:#?}. Error: {error}",
                  event
                );
              }
            }
          }
        }
      }
    };
  }

  async fn send_command_to_client(
    &mut self,
    client_id: String,
    command: CommandType,
    reply_tx: oneshot::Sender<WsReply>,
  ) -> Result<(), WsError> {
    let client_handle = self.private_client_handles.get(&client_id);

    match client_handle {
      Some(client_handle) => {
        let command = Command::new(command, reply_tx);

        // TODO: error handling
        client_handle
          .send(command)
          .await
          .map_err(|_| WsError::ChannelCommunicationFail)
      }
      None => {
        let reply = Err(WsError::KeyNotFound);
        reply_tx
          .send(reply)
          .map_err(|_| WsError::ChannelCommunicationFail)
      }
    }
  }

  async fn add_client(
    &mut self,
    client_id: String,
    socket: TcpStream,
    reply_tx: oneshot::Sender<WsReply>,
    handshake: Handshake,
  ) -> Result<(), WsError> {
    let (command_tx, command_rx) = mpsc::channel::<Command>(32);

    let entry = self.private_client_handles.entry(client_id.clone());

    let result = match entry {
      Entry::Occupied(_) => Err(WsError::DuplicateKey(socket)),
      Entry::Vacant(entry) => {
        let mut response = http::response::Response::new();
        let mut connection = HttpConnection::new(socket);

        response.status_code = HttpStatusCode::Status101;
        // TODO: negotiate protocols and extensions
        response.headers = Headers::from(vec![
          ("Upgrade", "websocket"),
          ("Connection", "Upgrade"),
          ("Sec-WebSocket-Accept", &get_accept_key(&handshake.key)),
        ]);

        connection
          .send_response(&mut response)
          .await
          .map_err(|error| {
            WsError::HandshakeFail(HandshakeFail::SendFail(Some(
              error.to_string(),
            )))
          })?;

        let mut client = ServerClient::new(
          connection.into_stream(),
          command_rx,
          self.event_tx.clone(),
          client_id,
        );

        entry.insert(command_tx);
        tokio::spawn(async move { client.run().await });

        Ok(String::from("Successfully added client"))
      }
    };

    reply_tx
      .send(result)
      .map_err(|_| WsError::ChannelCommunicationFail)
  }

  async fn handle_client_request(&mut self, request: ClientRequest) {
    if !self.private_client_handles.contains_key(&request.client_id) {
      if request.reply_tx.send(None).is_err() {
        eprintln!("Sender dropped");
      }

      return;
    }

    let (client_tx, client_rx) = mpsc::channel::<Event>(32);
    let entry = self.public_client_handles.entry(request.client_id);

    match entry {
      Entry::Occupied(mut entry) => {
        let senders = entry.get_mut();
        senders.push(client_tx);
      }
      Entry::Vacant(entry) => {
        entry.insert(vec![client_tx]);
      }
    }

    if request.reply_tx.send(Some(client_rx)).is_err() {
      eprintln!("Sender dropped");
    }
  }
}

impl Default for Server {
  fn default() -> Self {
    Self::new()
  }
}
