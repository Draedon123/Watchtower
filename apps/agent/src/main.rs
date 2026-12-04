use std::env;

use misc::{eprintln_styled, println_styled, styled_strings::IntoStyled};
use watchtower_agent::{
  config::{Config, RunMode},
  display_help_message, run_normal,
  system::hostname::get_hostname,
  test::Instance,
};

#[tokio::main]
async fn main() {
  let args: Vec<String> = env::args().collect();
  let config = Config::new(&args);
  let hostname = match get_hostname() {
    Ok(hostname) => hostname,
    Err(error) => {
      eprintln_styled!(rg_red, "{error}");
      return;
    }
  };

  match config.mode {
    RunMode::Normal => {
      run_normal(&config, hostname).await;
    }
    RunMode::Test(num_test_instances) => {
      println_styled!(fg_blue, "Spawning {num_test_instances} test instances");
      Instance::spawn_instances(num_test_instances).await;
    }
    RunMode::Help => {
      display_help_message();
    }
  };
}
