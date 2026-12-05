use std::{env, error::Error, sync::Arc};

use http::{client::Client, header::Headers};
use misc::{eprintln_styled, println_styled, styled_strings::IntoStyled};
use rand::{RngExt, rngs::SmallRng};
use tokio::{sync::RwLock, task::JoinSet};
use watchtower_server::data::DataEntry;

use crate::{
  config::Config,
  system::{
    cpu_usage::KEY as CPU_USAGE_KEY, hostname::get_hostname, memory::Memory,
    register::loop_register,
  },
  watchtower_bridge::Bridge,
  websocket::initiate_websocket_connection,
};

pub struct TestCpuUsage {
  cpu_usage: f32,
  rng: SmallRng,
}

impl TestCpuUsage {
  pub fn new() -> Self {
    let mut rng: SmallRng = rand::make_rng();
    let cpu_usage: f32 = rng.random_range(0.3..0.7);

    Self { cpu_usage, rng }
  }
}

impl Bridge for TestCpuUsage {
  fn get_data(&mut self) -> Result<DataEntry, Box<dyn Error>> {
    self.cpu_usage = f32::clamp(
      self.cpu_usage * self.rng.random_range((1.0 / 1.1)..1.1),
      0.0,
      1.0,
    );

    Ok(DataEntry::from(self.cpu_usage))
  }

  fn key(&self) -> &'static str {
    CPU_USAGE_KEY
  }
}

impl Default for TestCpuUsage {
  fn default() -> Self {
    Self::new()
  }
}

pub struct TestMemoryUsage {
  memory_type: Memory,
  max: u64,
  free: u64,
  rng: SmallRng,
}

impl TestMemoryUsage {
  pub fn new(memory_type: Memory) -> Self {
    let mut rng: SmallRng = rand::make_rng();
    let possible_max_gib: Vec<u64> = match memory_type {
      Memory::Physical => vec![2, 4, 8, 16, 32, 64],
      Memory::Swap => vec![2, 4, 8, 16],
    };

    let max_kib = 1024
      * 1024
      * possible_max_gib[rng.random::<u8>() as usize % possible_max_gib.len()];
    let free_kib =
      rng.random_range(0.2 * (max_kib as f32)..0.8 * (max_kib as f32)) as u64;

    Self {
      memory_type,
      max: max_kib,
      free: free_kib,
      rng,
    }
  }
}

impl Bridge for TestMemoryUsage {
  fn get_data(&mut self) -> Result<DataEntry, Box<dyn Error>> {
    self.free = u64::clamp(
      (self.free as f32 * self.rng.random_range((1.0 / 1.1)..1.1)) as u64,
      0,
      self.max,
    );

    Ok(DataEntry::from((self.free, self.max)))
  }

  fn key(&self) -> &'static str {
    self.memory_type.key()
  }
}

pub struct Instance {
  hostname: String,
  config: Config,
  http_client: Client,
  test_stats: Vec<Box<dyn Bridge + Send + Sync>>,
}

impl Instance {
  pub fn new(id: usize, config: Config) -> Result<Self, String> {
    let hostname = get_hostname()?;
    let hostname = format!("{hostname} {id}");

    println_styled!(
      fg_blue,
      "Instance {id} connecting to server on {}",
      config.watchtower_uri
    );

    let mut http_client = Client::new();
    let headers = Headers::from(vec![
      ("Host", &config.watchtower_uri.authority as &str),
      ("Authorization", &config.password),
    ]);

    http_client.default_headers = headers;

    let test_stats: Vec<Box<dyn Bridge + Send + Sync>> = vec![
      Box::new(TestCpuUsage::new()),
      Box::new(TestMemoryUsage::new(Memory::Physical)),
      Box::new(TestMemoryUsage::new(Memory::Swap)),
    ];

    Ok(Self {
      hostname,
      config,
      http_client,
      test_stats,
    })
  }

  pub async fn register(&mut self) {
    loop_register(&self.config, &mut self.http_client, &self.hostname).await;
  }

  pub async fn spawn_instances(num_instances: usize) {
    let args: Vec<String> = env::args().collect();
    let config = Config::new(&args);
    let mut joinset = JoinSet::<()>::new();

    for id in 1..=num_instances {
      let config = config.clone();
      let instance = Self::new(id, config.clone());

      match instance {
        Ok(mut instance) => {
          let hostname = instance.hostname.clone();

          instance.register().await;

          joinset.spawn(async move {
            initiate_websocket_connection(
              &config,
              &hostname,
              Arc::new(RwLock::new(instance.test_stats)),
            )
            .await
          });
        }
        Err(error) => eprintln_styled!(
          rg_red,
          "Failed to spawn test instance {id}: {error}"
        ),
      }
    }

    joinset.join_all().await;
  }
}
