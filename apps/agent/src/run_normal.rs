use std::{sync::Arc, time::Duration};

use http::{client::Client, header::Headers};
use misc::{eprintln_styled, println_styled, styled_strings::IntoStyled};
use tokio::{sync::RwLock, time::sleep};

use crate::{
  config::Config,
  initiate_websocket_connection,
  system::{cpu_usage::CpuUsage, memory::Memory, register::loop_register},
  watchtower_bridge::Bridge,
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

  let config = config.clone();
  let hostname = hostname.clone();

  let mut cpu_usage = CpuUsage::new();
  let physical_memory = Memory::Physical;
  let swap_memory = Memory::Swap;

  let _ = cpu_usage.get_usage();

  let statistics: Vec<Box<dyn Bridge + Send + Sync>> = vec![
    Box::new(cpu_usage),
    Box::new(physical_memory),
    Box::new(swap_memory),
  ];

  let statistics = Arc::new(RwLock::new(statistics));

  loop {
    initiate_websocket_connection(&config, &hostname, statistics.clone()).await;

    sleep(Duration::from_secs(1)).await;
    eprintln_styled!(fg_blue, "Attempting reconnection");
  }
}
