use http::{client::Client, header::Headers};
use tokio::time::{self, sleep};
use websocket::client_handle::ClientHandle;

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

  websocket_handle
    .send_text(String::from("test"))
    .await
    .unwrap();

  tokio::spawn(async move {
    while let Some(event) = receiver.recv().await {
      println!("Received event: {:#?}", event);
    }
  });
}
