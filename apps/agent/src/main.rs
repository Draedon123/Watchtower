use std::{env, thread::sleep, time};

use http::{client::Client, header::Headers};

use misc::uri::Uri;
use watchtower_agent::{
  config::{Config, RunMode},
  help::display_help_message,
  system::{
    cpu_usage::CpuUsage, hostname::get_hostname, memory::Memory,
    register::loop_register,
  },
  test::Instance,
  watchtower_bridge::{Bridge, send_to_watchtower},
};
use websocket::client_handle::ClientHandle;

#[tokio::main]
async fn main() {
  let args: Vec<String> = env::args().collect();
  let config = Config::new(&args);
  let hostname = match get_hostname() {
    Ok(hostname) => hostname,
    Err(error) => {
      eprintln!("{error}");
      return;
    }
  };

  match config.mode {
    RunMode::Normal => {
      println!("Connecting to server on {}", config.watchtower_uri);

      let mut client = Client::new();
      let headers = Headers::from(vec![
        ("Host", &config.watchtower_uri.authority as &str),
        ("Authorization", &config.password),
      ]);

      client.default_headers = headers;

      loop_register(&config, &mut client, &hostname).await;

      let mut cpu_usage = CpuUsage::new();
      let physical_memory = Memory::Physical;
      let swap_memory = Memory::Swap;

      let _ = cpu_usage.get_usage();

      let mut statistics: Vec<Box<dyn Bridge>> = vec![
        Box::new(cpu_usage),
        Box::new(physical_memory),
        Box::new(swap_memory),
      ];

      let (websocket_handle, mut server_client) = ClientHandle::new(
        Uri::new(&format!(
          "http://{}/machine/{hostname}/websocket",
          config.watchtower_uri.authority
        ))
        .unwrap(),
        hostname.clone(),
      )
      .await
      .unwrap();

      tokio::spawn(async move { server_client.run().await });

      let reply = websocket_handle
        .send_text(String::from("test"))
        .await
        .unwrap();

      println!("reply: {}", reply);

      loop {
        sleep(time::Duration::from_millis(1000));
        if let Err(error) =
          send_to_watchtower(&mut statistics, &mut client, &config, &hostname)
            .await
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
    RunMode::Test(num_test_instances) => {
      println!("Spawning {num_test_instances} test instances");
      Instance::spawn_instances(num_test_instances).await;
    }
    RunMode::Help => {
      display_help_message();
    }
    RunMode::Error => {
      println!("Exiting");
    }
  };
}
