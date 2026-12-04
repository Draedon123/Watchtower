use std::error::Error;

use http::{
  body::Body,
  client::{Client, ClientError},
  http_method::HttpMethod,
};
use misc::{eprintln_styled, styled_strings::IntoStyled};
use watchtower_server::data::DataEntry;

use crate::config::Config;

pub trait Bridge {
  fn get_data(&mut self) -> Result<DataEntry, Box<dyn Error>>;
  fn key(&self) -> &'static str;
}

pub async fn send_to_watchtower<T: Bridge + ?Sized>(
  data: &mut Vec<Box<T>>,
  http_client: &mut Client,
  config: &Config,
  hostname: &str,
) -> Result<(), ClientError> {
  let mut request = http_client
    .request(
      HttpMethod::Post,
      config
        .watchtower_uri
        .with_path(format!("/machine/{hostname}/set")),
      None,
    )
    .await?;

  let mut serialised_data = String::new();

  for client in data {
    match client.get_data() {
      Ok(data) => {
        let key = client.key();
        serialised_data.push_str(&format!("{key}\n{}\n", data.serialise()));
      }
      Err(error) => eprintln_styled!(rg_red, "{error}"),
    }
  }

  request.body = Body::from(serialised_data);
  http_client.request_rude(&mut request).await?;

  Ok(())
}
