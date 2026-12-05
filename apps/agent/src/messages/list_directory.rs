use std::{fs, path::Path};

use websocket::{client_handle::ClientHandle, ws_message::WsError};

use crate::config::Config;

pub async fn try_list_directory(
  handle: &mut ClientHandle,
  config: &Config,
  mut lines: std::str::Lines<'_>,
) -> Result<String, WsError> {
  match lines.next() {
    Some(directory) => {
      list_directory(&config.file_root, directory, handle).await
    }
    None => {
      handle
        .send_text(String::from("Error\nMissing directory parameter"))
        .await
    }
  }
}

async fn list_directory(
  file_root: &Path,
  directory: &str,
  handle: &mut ClientHandle,
) -> Result<String, WsError> {
  match fs::canonicalize(file_root.join(Path::new(&format!("./{directory}")))) {
    Ok(path) => {
      if !(path.starts_with(file_root)) {
        handle
          .send_text(String::from("Error\nPermission denied"))
          .await
      } else {
        if !path.exists() {
          handle
            .send_text(String::from("Error\nFile does not exist"))
            .await
        } else {
          match fs::read_dir(path) {
            Ok(dir_iter) => {
              let concatenated = dir_iter
                .filter_map(|entry| {
                  entry.ok().and_then(|entry| {
                    let path = entry.path();

                    let entry_type = if path.is_dir() { "dir" } else { "file" };
                    let parent = path
                      .trim_prefix(file_root)
                      .parent()
                      .map(|parent| parent.display())
                      .unwrap_or(Path::new("./").display());
                    let file_name = path.file_name()?.display();

                    Some(format!("{entry_type}\n{parent}\n{file_name}",))
                  })
                })
                .collect::<Vec<_>>()
                .join("\n");

              let message = format!("Ok\n{concatenated}");

              handle.send_text(message).await
            }
            Err(error) => handle.send_text(error.to_string()).await,
          }
        }
      }
    }
    Err(error) => {
      handle
        .send_text(format!("Error\nCould not resolve path: {error}"))
        .await
    }
  }
}
