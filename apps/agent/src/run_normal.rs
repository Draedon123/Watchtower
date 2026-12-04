use std::time::Duration;

use http::{client::Client, header::Headers};
use misc::{eprintln_styled, println_styled, styled_strings::IntoStyled};
use tokio::time::sleep;

use crate::{
  config::Config,
  initiate_websocket_connection,
  system::{cpu_usage::CpuUsage, memory::Memory, register::loop_register},
  watchtower_bridge::{Bridge, send_to_watchtower},
};

pub async fn run_normal(config: &Config, hostname: String) {
  println_styled!(
    bg_blue.fg_bright,
    "File root is set to {:?}",
    config.file_root
  );
  println_styled!(fg_blue, "Connecting to server on {}", config.watchtower_uri);

  let mut client = Client::new();
  let headers = Headers::from(vec![
    ("Host", &config.watchtower_uri.authority as &str),
    ("Authorization", &config.password),
  ]);

  client.default_headers = headers;

  loop_register(config, &mut client, &hostname).await;

  let config_1 = config.clone();
  let hostname_1 = hostname.clone();
  tokio::spawn(async move {
    loop {
      initiate_websocket_connection(&config_1, &hostname_1).await;

      sleep(Duration::from_secs(1)).await;
      eprintln_styled!(fg_blue, "Attempting reconnection");
    }
  });

  let config_2 = config.clone();
  let hostname_2 = hostname.clone();

  report_to_watchtower(&mut client, &config_2, &hostname_2).await;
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

  let mut statistics: Vec<Box<dyn Bridge + Send>> = vec![
    Box::new(cpu_usage),
    Box::new(physical_memory),
    Box::new(swap_memory),
  ];

  loop {
    sleep(Duration::from_millis(1000)).await;

    if let Err(error) =
      send_to_watchtower(&mut statistics, client, config, hostname).await
    {
      eprintln_styled!(rg_red, "{error}");
      println_styled!(fg_blue, "Attempting reconnection");

      match client.try_reconnect_once().await {
        Ok(_) => println_styled!(fg_green, "Reconnected"),
        Err(error) => eprintln_styled!(rg_red, "{error}"),
      };
    };
  }
}
