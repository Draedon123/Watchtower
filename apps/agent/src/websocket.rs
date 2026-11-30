use std::{fs, path::Path, time::Duration};

use http::header::Headers;
use tokio::time::sleep;
use websocket::{
  client_handle::ClientHandle, server_client::EventType,
  ws_status_code::WsStatusCode,
};

use crate::config::Config;

pub async fn listen_on_websocket(
  config: &Config,
  hostname: &str,
) -> Result<(), String> {
  let (mut websocket_handle, mut receiver) = ClientHandle::new(
    misc::uri::Uri::new(&format!(
      "ws://{}/machine/{hostname}/websocket",
      config.watchtower_uri.authority
    ))
    .unwrap(),
    hostname.to_owned(),
    Some(Headers::from(vec![(
      "Authorization",
      &config.password as &str,
    )])),
  )
  .await?;

  println!("WebSocket connected");

  let mut missed_pongs = 0;

  loop {
    tokio::select! {
      message = receiver.recv() => {
        match message {
          Some(event) => {
            let ok = match event.event {
              EventType::Text(message) => {
                handle_websocket_message(config, message, &mut websocket_handle).await
              }
              EventType::Pong(_) => {
                missed_pongs = 0;

                true
              }
              _ => true,
            };

            if !ok {
              break;
            }
          },
          None => {
            websocket_handle.close(None).await;
            break;
          }
        }
      },

      _ = sleep(Duration::from_secs(2)) => {
        websocket_handle.ping(None).await;

        missed_pongs += 1;

        if missed_pongs >= 3 {
          eprintln!("Missed 3 pongs. Closing");
          websocket_handle.close(Some((WsStatusCode::Normal, Some(String::from("Found no response for three consecutive pings"))))).await;

          break;
        }
      }
    }
  }

  Ok(())
}

async fn handle_websocket_message(
  config: &Config,
  message: String,
  handle: &mut ClientHandle,
) -> bool {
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
          .is_ok(),
      },
      _ => {
        eprintln!("Received unknown message type \"{message_type}\"");
        false
      }
    },
    None => {
      eprintln!("Empty request");
      false
    }
  }
}

async fn handle_list_directory(
  file_root: &Path,
  directory: &str,
  handle: &mut ClientHandle,
) -> bool {
  match fs::canonicalize(file_root.join(Path::new(&format!("./{directory}")))) {
    Ok(path) => {
      if !(path.starts_with(file_root)) {
        let _ = handle
          .send_text(String::from("Error\nPermission denied"))
          .await;
        true
      } else {
        if !path.exists() {
          let _ = handle
            .send_text(String::from("Error\nFile does not exist"))
            .await;
          true
        } else {
          match fs::read_dir(path) {
            Ok(iter) => {
              let concatenated = iter
                .filter_map(|entry| {
                  entry.ok().and_then(|entry| {
                    let path = entry.path();
                    Some(format!(
                      "{}\n{}\n{}",
                      if path.is_dir() { "dir" } else { "file" },
                      path
                        .trim_prefix(file_root)
                        .parent()
                        .map(|parent| parent.display())
                        .unwrap_or(Path::new("./").display()),
                      path.file_name()?.display(),
                    ))
                  })
                })
                .collect::<Vec<_>>()
                .join("\n");

              let message = format!("Ok\n{concatenated}");

              handle.send_text(message).await.is_ok()
            }
            Err(error) => handle.send_text(error.to_string()).await.is_ok(),
          }
        }
      }
    }
    Err(error) => handle
      .send_text(format!("Error\nCould not resolve path: {error}"))
      .await
      .is_ok(),
  }
}
