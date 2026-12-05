use std::{error::Error, ops::DerefMut, sync::Arc};

use misc::{eprintln_styled, styled_strings::IntoStyled};
use tokio::sync::RwLock;
use watchtower_server::data::DataEntry;
use websocket::{client_handle::ClientHandle, ws_message::WsReply};

pub trait Bridge {
  fn get_data(&mut self) -> Result<DataEntry, Box<dyn Error>>;
  fn key(&self) -> &'static str;
}

pub async fn send_to_watchtower<T: Bridge + ?Sized>(
  data: &Arc<RwLock<Vec<Box<T>>>>,
  handle: &mut ClientHandle,
) -> WsReply {
  let mut serialised_data = String::from("set_stats\n");

  for entry in data.write().await.deref_mut() {
    match entry.get_data() {
      Ok(data) => {
        let key = entry.key();
        serialised_data.push_str(&format!("{key}\n{}\n", data.serialise()));
      }
      Err(error) => eprintln_styled!(rg_red, "{error}"),
    }
  }

  handle.send_text(serialised_data).await
}
