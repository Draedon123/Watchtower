use std::time::Duration;

use http::header::Headers;
use misc::{
  eprintln_styled, println_styled, styled_strings::IntoStyled, uri::Uri,
};
use tokio::time::sleep;
use websocket::{
  client_handle::ClientHandle, server_client::EventType,
  ws_status_code::WsStatusCode,
};

use crate::{config::Config, messages::handle_websocket_message};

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
                handle_websocket_message(config, message, &mut websocket_handle).await.map(|message| println!("{message}"))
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
