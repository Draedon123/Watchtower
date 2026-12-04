use std::{fs, path::Path, time::Duration};

use http::header::Headers;
use misc::{
  eprintln_styled, println_styled, styled_strings::IntoStyled, uri::Uri,
};
use tokio::time::sleep;
use websocket::{
  client_handle::ClientHandle, server_client::EventType,
  ws_status_code::WsStatusCode,
};

use crate::config::Config;

pub async fn initiate_websocket_connection(config: &Config, hostname: &str) {
  let uri = match Uri::new(&format!(
    "ws://{}/machine/{hostname}/websocket",
    config.watchtower_uri.authority
  )) {
    Ok(uri) => uri,
    Err(error) => {
      eprintln_styled!(rg_red, "Invalid URI: {error}");
      return;
    }
  };

  let base_headers =
    Headers::from(vec![("Authorization", &config.password as &str)]);

  let (mut websocket_handle, mut receiver) =
    match ClientHandle::new(uri, hostname.to_owned(), Some(base_headers)).await
    {
      Ok(result) => result,
      Err((error, reason)) => {
        eprintln_styled!(
          rg_red,
          "WebSocket connection for {hostname} failed: {error}."
        );

        if let Some(reason) = reason {
          eprintln_styled!(rg_red, "Reason: {reason}")
        };

        return;
      }
    };

  println_styled!(fg_green, "WebSocket connected for {hostname}");

  let mut missed_pongs = 0;

  loop {
    tokio::select! {
      message = receiver.recv() => {
        match message {
          Some(event) => {
            let result = match event.event {
              EventType::Text(message) => {
                handle_websocket_message(config, message, &mut websocket_handle).await.map(|_| ())
              }
              EventType::Pong(_) => {
                missed_pongs = 0;

                Ok(())
              }
              _ => Ok(()),
            };

            if let Err(error) = result {
              eprintln_styled!(rg_red, "{hostname} WebSocket error: {error}");

              break;
            }
          },
          None => {
            if let Err(error) = websocket_handle.close(None).await {
              eprintln_styled!(rg_red, "Failed to close WebSocket connection for {hostname}: {error}");
            };

            break;
          }
        }
      },

      _ = sleep(Duration::from_secs(1)) => {
        if let Err(error) = websocket_handle.ping(None).await {
          eprintln_styled!(rg_red, "{hostname} failed to send ping: {error}");
        };

        missed_pongs += 1;

        if missed_pongs >= 3 {
          eprintln_styled!(rg_red, "Missed 3 pongs. Closing {hostname}'s WebSocket connection");
          if let Err(error) = websocket_handle.close(Some((WsStatusCode::Normal, Some(String::from("Found no response for three consecutive pings"))))).await {
            eprintln_styled!(rg_red, "Failed to close {hostname}'s WebSocket connection: {error}");
          };

          break;
        }
      }
    }
  }
}

async fn handle_websocket_message(
  config: &Config,
  message: String,
  handle: &mut ClientHandle,
) -> Result<String, String> {
  let mut lines = message.lines();
  let first_line = lines.next();

  match first_line {
    Some(message_type) => match message_type {
      "list_directory" => match lines.next() {
        Some(directory) => {
          handle_list_directory(&config.file_root, directory, handle).await
        }
        None => handle
          .send_text(String::from("Error\nMissing directory parameter"))
          .await
          .map_err(|error| error.to_string()),
      },
      _ => Err(format!("Received unknown message type \"{message_type}\"")),
    },
    None => Err(String::from("Empty request")),
  }
}

async fn handle_list_directory(
  file_root: &Path,
  directory: &str,
  handle: &mut ClientHandle,
) -> Result<String, String> {
  match fs::canonicalize(file_root.join(Path::new(&format!("./{directory}")))) {
    Ok(path) => {
      if !(path.starts_with(file_root)) {
        handle
          .send_text(String::from("Error\nPermission denied"))
          .await
          .map_err(|error| error.to_string())
      } else {
        if !path.exists() {
          handle
            .send_text(String::from("Error\nFile does not exist"))
            .await
            .map_err(|error| error.to_string())
        } else {
          match fs::read_dir(path) {
            Ok(dir_iter) => {
              let concatenated = dir_iter
                .filter_map(|entry| {
                  entry.ok().and_then(|entry| {
                    let path = entry.path();

                    let entry_type = if path.is_dir() { "dir" } else { "file" };
                    let parent = path
                      .trim_prefix(file_root)
                      .parent()
                      .map(|parent| parent.display())
                      .unwrap_or(Path::new("./").display());
                    let file_name = path.file_name()?.display();

                    Some(format!("{entry_type}\n{parent}\n{file_name}",))
                  })
                })
                .collect::<Vec<_>>()
                .join("\n");

              let message = format!("Ok\n{concatenated}");

              handle
                .send_text(message)
                .await
                .map_err(|error| error.to_string())
            }
            Err(error) => handle
              .send_text(error.to_string())
              .await
              .map_err(|error| error.to_string()),
          }
        }
      }
    }
    Err(error) => handle
      .send_text(format!("Error\nCould not resolve path: {error}"))
      .await
      .map_err(|error| error.to_string()),
  }
}
