use websocket::client_handle::ClientHandle;

use crate::{config::Config, messages::list_directory::try_list_directory};

pub async fn handle_websocket_message(
  config: &Config,
  message: String,
  handle: &mut ClientHandle,
) -> Result<String, String> {
  let mut lines = message.lines();
  let first_line = lines.next();

  match first_line {
    Some(message_type) => match message_type {
      "list_directory" => try_list_directory(handle, config, lines)
        .await
        .map_err(|error| error.to_string()),
      _ => Err(format!("Received unknown message type \"{message_type}\"")),
    },
    None => Err(String::from("Empty request")),
  }
}
