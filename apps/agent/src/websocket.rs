use std::{
  ops::{AddAssign, Deref, DerefMut},
  sync::Arc,
  time::Duration,
};

use http::header::Headers;
use misc::{
  eprintln_styled, println_styled, styled_strings::IntoStyled, uri::Uri,
};
use tokio::{sync::RwLock, task::JoinSet, time::sleep};
use websocket::{
  client_handle::ClientHandle, server_client::EventType,
  ws_status_code::WsStatusCode,
};

use crate::{
  config::Config,
  messages::handle_websocket_message,
  watchtower_bridge::{Bridge, send_to_watchtower},
};

pub async fn initiate_websocket_connection(
  config: &Config,
  hostname: &str,
  statistics: Arc<RwLock<Vec<Box<dyn Bridge + Send + Sync>>>>,
) {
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

  let (websocket_handle, mut receiver) =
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

  let mut joinset = JoinSet::<()>::new();

  let missed_pongs = Arc::new(RwLock::new(0));
  let config_clone = config.clone();
  let hostname_clone = hostname.to_owned();
  let missed_pongs_clone = missed_pongs.clone();
  let handle_clone = websocket_handle.clone();

  joinset.spawn(async move {
    let config = config_clone;
    let hostname = hostname_clone;
    let missed_pongs = missed_pongs_clone;
    let mut websocket_handle = handle_clone;

    loop {
      let message = receiver.recv().await;

      match message {
        Some(event) => {
          let result = match event.event {
            EventType::Text(message) => {
              handle_websocket_message(&config, message, &mut websocket_handle)
                .await
                .map(|message| println!("{message}"))
            }
            EventType::Pong(_) => {
              *(missed_pongs.write().await.deref_mut()) = 0;

              Ok(())
            }
            _ => Ok(()),
          };

          if let Err(error) = result {
            eprintln_styled!(rg_red, "{hostname} WebSocket error: {error}");

            break;
          }
        }
        None => {
          if let Err(error) = websocket_handle.close(None).await {
            eprintln_styled!(
              rg_red,
              "Failed to close WebSocket connection for {hostname}: {error}"
            );
          };

          break;
        }
      }
    }
  });

  let hostname_clone = hostname.to_owned();
  let missed_pongs_clone = missed_pongs.clone();
  let handle_clone = websocket_handle.clone();

  joinset.spawn(async move {
    let hostname = hostname_clone;
    let missed_pongs = missed_pongs_clone;
    let websocket_handle = handle_clone;

    loop {
      if let Err(error) = websocket_handle.ping(None).await {
        eprintln_styled!(rg_red, "{hostname} failed to send ping: {error}");
      };

      missed_pongs.write().await.add_assign(1);

      if *(missed_pongs.read().await.deref()) >= 3 {
        eprintln_styled!(
          rg_red,
          "Missed 3 pongs. Closing {hostname}'s WebSocket connection"
        );
        if let Err(error) = websocket_handle
          .close(Some((
            WsStatusCode::Normal,
            Some(String::from(
              "Found no response for three consecutive pings",
            )),
          )))
          .await
        {
          eprintln_styled!(
            rg_red,
            "Failed to close {hostname}'s WebSocket connection: {error}"
          );
        };

        break;
      }

      sleep(Duration::from_secs(1)).await;
    }
  });

  let handle_clone = websocket_handle.clone();
  let statistics_clone = statistics.clone();

  joinset.spawn(async move {
    let mut websocket_handle = handle_clone;
    let statistics = statistics_clone;

    loop {
      if let Err(error) =
        send_to_watchtower(&statistics, &mut websocket_handle).await
      {
        eprintln_styled!(rg_red, "{error}");
      };

      sleep(Duration::from_secs(1)).await;
    }
  });

  joinset.join_all().await;
}
