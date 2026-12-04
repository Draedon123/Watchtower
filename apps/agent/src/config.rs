use std::{env, fs, path::PathBuf};

use misc::{parse_args, uri::Uri};

#[derive(Clone)]
pub enum RunMode {
  Normal,
  Test(usize),
  Help,
}

#[derive(Clone)]
pub struct Config {
  pub password: String,
  pub watchtower_uri: Uri,
  pub file_root: PathBuf,
  pub mode: RunMode,
}

impl Config {
  pub fn new(args: &[String]) -> Self {
    let (arguments, flags, _) = parse_args(args);

    let mut watchtower_address = arguments
      .get("watchtower-address")
      .cloned()
      .unwrap_or(String::from("http://127.0.0.1:9824"));

    if !watchtower_address.starts_with("http://")
      && !watchtower_address.starts_with("https://")
    {
      println!("Automatically appending \"http://\" to watchtower address");
      watchtower_address = format!("http://{watchtower_address}");
    }

    let password = arguments.get("password").cloned().unwrap_or_default();

    let file_root = arguments
      .get("file-root")
      .cloned()
      .map(|root| {
        fs::canonicalize(PathBuf::from(root))
          .expect("File root should be a valid path")
      })
      .unwrap_or_else(|| {
        env::current_dir()
          .expect("Current working directory should be accessible")
      });

    if !file_root.exists() {
      panic!(
        "File root does not exist or this program does not have permissions to access it"
      );
    }

    if !file_root.is_dir() {
      panic!("File root is not a directory");
    }

    let mode = if flags.contains("h") {
      RunMode::Help
    } else {
      match arguments.get("test-instances") {
        Some(string) => match string.parse::<usize>() {
          Ok(num_test_instances) => {
            if num_test_instances > 0 {
              RunMode::Test(num_test_instances)
            } else {
              RunMode::Normal
            }
          }
          Err(error) => {
            panic!(
              "Failed to parse number of test instances \"{string}\": {error}"
            );
          }
        },
        None => RunMode::Normal,
      }
    };

    let watchtower_uri =
      Uri::new(&watchtower_address).expect("Expected valid watchtower address");

    Self {
      password,
      watchtower_uri,
      file_root,
      mode,
    }
  }
}
