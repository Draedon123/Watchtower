use std::time::Duration;

use http::{client::Client, header::Headers};
use tokio::time::{self, sleep};
use websocket::{
  client_handle::ClientHandle, server_client::EventType,
  ws_status_code::WsStatusCode,
};

use crate::{
  config::Config,
  system::{cpu_usage::CpuUsage, memory::Memory, register::loop_register},
  watchtower_bridge::{Bridge, send_to_watchtower},
};

pub async fn run_normal(config: &Config, hostname: String) {
  println!("Connecting to server on {}", config.watchtower_uri);

  let mut client = Client::new();
  let headers = Headers::from(vec![
    ("Host", &config.watchtower_uri.authority as &str),
    ("Authorization", &config.password),
  ]);

  client.default_headers = headers;

  loop_register(config, &mut client, &hostname).await;

  listen_on_websocket(config, &hostname).await;
  report_to_watchtower(&mut client, config, &hostname).await;
}

/// Loops indefinitely
async fn report_to_watchtower(
  client: &mut Client,
  config: &Config,
  hostname: &str,
) {
  let mut cpu_usage = CpuUsage::new();
  let physical_memory = Memory::Physical;
  let swap_memory = Memory::Swap;

  let _ = cpu_usage.get_usage();

  let mut statistics: Vec<Box<dyn Bridge>> = vec![
    Box::new(cpu_usage),
    Box::new(physical_memory),
    Box::new(swap_memory),
  ];

  loop {
    sleep(time::Duration::from_millis(1000)).await;

    if let Err(error) =
      send_to_watchtower(&mut statistics, client, config, hostname).await
    {
      eprintln!("{error}");
      println!("Attempting reconnection");

      match client.try_reconnect_once().await {
        Ok(_) => println!("Reconnected"),
        Err(error) => eprintln!("Failed to reconnect: {error}"),
      };
    };
  }
}

async fn listen_on_websocket(config: &Config, hostname: &str) {
  let (websocket_handle, mut receiver) = ClientHandle::new(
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
  .await
  .unwrap();

  if let Err(error) = websocket_handle.ping(None).await {
    eprintln!("Failed to send ping: {error}");
  };

  tokio::spawn(async move {
    // move it in!
    let websocket_handle = websocket_handle;
    let mut missed_pongs = 0;

    loop {
      tokio::select! {
        message = receiver.recv() => {
          match message {
            Some(event) => {
              let ok = match event.event {
                EventType::Text(message) => {
                  handle_websocket_message(message, &websocket_handle).await
                }
                EventType::Ping(_) => {
                  true
                },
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
  });
}

async fn handle_websocket_message(
  message: String,
  handle: &ClientHandle,
) -> bool {
  let mut lines = message.lines();
  let first_line = lines.next();

  match first_line {
    Some(message_type) => match message_type {
      "list_directory" => match lines.next() {
        Some(directory) => handle_list_directory(directory, handle).await,
        None => handle
          .send_text(String::from("Missing directory parameter"))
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

async fn handle_list_directory(directory: &str, handle: &ClientHandle) -> bool {
  handle.send_text(directory.to_owned()).await.is_ok()
}
