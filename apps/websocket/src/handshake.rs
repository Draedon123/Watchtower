use std::{error::Error, fmt::Display};

use crypto::base_64;
use http::{
  http_method::HttpMethod, http_status_codes::HttpStatusCode, request::Request,
};
use misc::uri::Uri;

#[derive(Debug, PartialEq, Eq)]
pub struct Handshake {
  pub resource_name: String,
  pub host: String,
  pub key: String,
  pub protocols: Vec<String>,
  pub extensions: Vec<String>,
  pub version: u8,
}

impl Handshake {
  pub fn from_request(request: &Request) -> Result<Self, HandshakeFail> {
    // https://datatracker.ietf.org/doc/html/rfc6455#section-4.2.1

    if let HttpMethod::Get = request.method {
    } else {
      return Err(HandshakeFail::InvalidHttpMethod(request.method.clone()));
    };

    let host = request
      .headers
      .get_header("Host")
      .ok_or(HandshakeFail::MissingHost)?
      .clone();

    let upgrade = request
      .headers
      .get_header("Upgrade")
      .map(|header| header.to_ascii_lowercase())
      .unwrap_or_default();

    if upgrade != "websocket" {
      return Err(HandshakeFail::InvalidUpgradeHeader(upgrade));
    };

    let connection = request
      .headers
      .get_header("Connection")
      .map(|header| header.to_ascii_lowercase())
      .unwrap_or_default();

    if connection != "upgrade" {
      return Err(HandshakeFail::InvalidConnectionHeader(connection));
    };

    let key = request
      .headers
      .get_header("Sec-Websocket-Key")
      .cloned()
      .ok_or(HandshakeFail::InvalidKey(String::new()))?;

    if base_64::decode(&key).len() != 16 {
      return Err(HandshakeFail::InvalidKey(key));
    }

    let protocols: Vec<_> = request
      .headers
      .get_headers("Sec-Websocket-Protocol")
      .unwrap_or_default()
      .iter()
      .map(|protocol| (*protocol).to_owned())
      .collect();
    // TODO: extract into struct and handle parameters properly
    let extensions: Vec<_> = request
      .headers
      .get_headers("Sec-Websocket-Extensions")
      .unwrap_or_default()
      .iter()
      .map(|extension| (*extension).to_owned())
      .collect();

    let version = request
      .headers
      .get_header("Sec-Websocket-Version")
      .map(|header| header.parse::<u8>())
      .ok_or(HandshakeFail::InvalidVersion(None))?
      .map_err(|_| HandshakeFail::InvalidVersion(None))?;

    Ok(Self {
      resource_name: Self::get_resource_name(&request.uri),
      host,
      key,
      protocols,
      extensions,
      version,
    })
  }

  fn get_resource_name(uri: &Uri) -> String {
    let mut resource_name =
      String::with_capacity(uri.path.len() + uri.fragment.len() + 2);

    if uri.path.is_empty() {
      resource_name.push('/');
    }

    resource_name.push_str(&uri.path);

    if !uri.query.is_empty() {
      resource_name.push('?');
      resource_name.push_str(&uri.query);
    };

    resource_name
  }
}

#[derive(Debug)]
pub enum HandshakeFail {
  InvalidHttpMethod(HttpMethod),
  InvalidStatusCode(HttpStatusCode),
  InvalidURI(Uri),
  // TODO: invalid host
  MissingHost,
  InvalidUpgradeHeader(String),
  InvalidConnectionHeader(String),
  InvalidKey(String),
  InvalidAcceptHeader(String),
  InvalidVersion(Option<u16>),
  UnrecognisedExtension(String),
  UnrecognisedProtocol(String),
  SendFail(Option<String>),
}

impl Error for HandshakeFail {}

impl Display for HandshakeFail {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    match self {
      Self::InvalidHttpMethod(method) => {
        write!(
          f,
          "Invalid Http Method \"{method}\": Method must be {}",
          HttpMethod::Get
        )
      }
      Self::InvalidStatusCode(status) => {
        write!(
          f,
          "Invalid status code \"{status}\". Code must be {}",
          HttpStatusCode::Status101
        )
      }
      Self::InvalidURI(uri) => write!(f, "Invalid URI \"{uri}\""),

      Self::MissingHost => write!(f, "Missing \"Host\" HTTP header"),
      Self::InvalidUpgradeHeader(header) => write!(
        f,
        "Invalid \"Upgrade\" HTTP header \"{header}\". Header must be \"websocket\""
      ),
      Self::InvalidConnectionHeader(header) => write!(
        f,
        "Invalid \"Connection\" HTTP header \"{header}\". Header must be \"upgrade\""
      ),
      Self::InvalidKey(key) => write!(f, "Invalid WebSocket key \"{key}\""),
      Self::InvalidAcceptHeader(header) => {
        write!(f, "Invalid WebSocket accept header \"{header}\"")
      }
      Self::InvalidVersion(version) => match version {
        Some(version) => {
          write!(
            f,
            "Invalid WebSocket version \"{version}\". Version must be \"13\""
          )
        }
        None => {
          write!(f, "WebSocket version not specified")
        }
      },
      Self::UnrecognisedExtension(extension) => {
        write!(f, "Unrecognised extension \"{extension}\" negotiated")
      }
      Self::UnrecognisedProtocol(protocol) => {
        write!(f, "Unrecognised protocol \"{protocol}\" negotiated")
      }
      Self::SendFail(reason) => match reason {
        Some(reason) => {
          write!(f, "Failed to send handshake response: {reason}")
        }
        None => {
          write!(f, "Failed to send handshake response")
        }
      },
    }
  }
}

#[cfg(test)]
mod tests {
  use http::{body::Body, header::Headers};

  use super::*;

  #[test]
  fn resource_name_empty() {
    let uri = Uri::new("").expect("Empty URI should be valid");
    let resource_name = Handshake::get_resource_name(&uri);

    assert_eq!(resource_name, "/");
  }

  #[test]
  fn resource_name_no_fragment() {
    let uri = Uri::new("/foo").expect("URI should be valid");
    let resource_name = Handshake::get_resource_name(&uri);

    assert_eq!(resource_name, "/foo");
  }

  #[test]
  fn resource_name_empty_with_fragment() {
    let uri = Uri::new("/?bar").expect("URI should be valid");
    let resource_name = Handshake::get_resource_name(&uri);

    assert_eq!(resource_name, "/?bar");
  }

  #[test]
  fn resource_name_full() {
    let uri = Uri::new("/foo?bar").expect("URI should be valid");
    let resource_name = Handshake::get_resource_name(&uri);

    assert_eq!(resource_name, "/foo?bar");
  }

  #[test]
  fn valid_request() {
    // https://datatracker.ietf.org/doc/html/rfc6455#section-1.3
    // https://datatracker.ietf.org/doc/html/rfc6455#section-9.1

    let headers = Headers::from(vec![
      ("Host", "server.example.com"),
      ("Upgrade", "websocket"),
      ("Connection", "Upgrade"),
      ("Sec-Websocket-Key", "dGhlIHNhbXBsZSBub25jZQ=="),
      ("Sec-Websocket-Protocol", "chat, superchat"),
      ("Sec-Websocket-Version", "13"),
      ("Sec-WebSocket-Extensions", "foo, bar; baz=2"),
    ]);

    let request = Request {
      method: HttpMethod::Get,
      uri: Uri::new("/foo?bar").expect("URI should be valid"),
      headers,
      body: Body::None,
    };

    let handshake = Handshake::from_request(&request)
      .expect("Provided request should be valid");

    assert_eq!(
      handshake,
      Handshake {
        resource_name: String::from("/foo?bar"),
        host: String::from("server.example.com"),
        key: String::from("dGhlIHNhbXBsZSBub25jZQ=="),
        protocols: vec![String::from("chat"), String::from("superchat")],
        extensions: vec![String::from("foo"), String::from("bar; baz=2")],
        version: 13
      }
    );
  }
}
