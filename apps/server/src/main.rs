use http::header::Headers;
use std::env;
use std::sync::Arc;
use tokio::sync::RwLock;
use tokio::task::JoinSet;
use websocket::server::Server as WsServer;
use websocket::ws_server_handle::WsServerHandle;

use http::http_method::HttpMethod;

use watchtower_server::{
  config::{Config, RunMode},
  data::Data,
  help::display_help_message,
  route::Routes,
  server::Server as HttpServer,
};

use crate::routes::machine_fs::list_directory;
use crate::routes::machine_get::machine_get;
use crate::routes::machine_list::machine_list;
use crate::routes::machine_register::machine_register;
use crate::routes::machine_set::machine_set;
use crate::routes::root::root;
use crate::routes::stats::machine_stats;
use crate::routes::websocket::initialise_websocket_connection;

mod routes;

#[tokio::main]
async fn main() {
  let args: Vec<String> = env::args().collect();
  let config = Config::new(&args);

  if let RunMode::Help = config.mode {
    display_help_message();

    return;
  };

  let data = Arc::new(RwLock::new(Data::new()));

  let mut http_server = HttpServer::new(config.port).unwrap();
  let mut websocket_server = WsServer::new();
  let ws_server_handle = Arc::new(websocket_server.get_handle());

  http_server.routes =
    Arc::new(get_routes(&config, &data, ws_server_handle.clone()));

  let default_response_headers =
    Headers::from(vec![("Access-Control-Allow-Origin", "*")]);
  http_server.set_default_response_headers(default_response_headers);

  let data_writer = data.clone();
  http_server.set_on_connection_close(move |_, request_id| {
    let data = data_writer.clone();

    async move {
      let machine = data.write().await.unregister_machine(request_id);

      if let Some(machine) = machine {
        println!("Successfully unregistered {machine} (id: {request_id})")
      }
    }
  });

  let mut joinset = JoinSet::<()>::new();

  joinset.spawn(async move {
    http_server.start().await.unwrap();
  });

  joinset.spawn(async move {
    websocket_server.start().await;
  });

  joinset.join_all().await;
}

fn get_routes(
  config: &Config,
  data: &Arc<RwLock<Data>>,
  handle: Arc<WsServerHandle>,
) -> Routes {
  let mut routes = Routes::new();

  let password = Arc::new(config.password.clone());

  routes.route("/", HttpMethod::Get, |_, response, connection| {
    root(response, connection)
  });

  let data_reader = data.clone();
  routes.route(
    "/machine/[machine]/get",
    HttpMethod::Post,
    move |request, response, connection| {
      let data = data_reader.clone();

      machine_get(request, response, connection, data)
    },
  );

  let data_reader = data.clone();
  routes.route(
    "/machine/list",
    HttpMethod::Post,
    move |_, response, connection| {
      let data = data_reader.clone();

      machine_list(response, connection, data)
    },
  );

  let data_writer = data.clone();
  let server_password = password.clone();
  routes.route(
    "/machine/register/[machine]",
    HttpMethod::Post,
    move |request, response, connection| {
      let data = data_writer.clone();
      let server_password = Arc::clone(&server_password);

      machine_register(request, response, connection, data, server_password)
    },
  );

  let data_writer = data.clone();
  let server_password = password.clone();
  routes.route(
    "/machine/[machine]/set",
    HttpMethod::Post,
    move |request, response, connection| {
      let data = data_writer.clone();
      let server_password = server_password.clone();

      machine_set(request, response, connection, data, server_password)
    },
  );

  let data_reader = data.clone();
  routes.route(
    "/stats/[key]",
    HttpMethod::Post,
    move |request, response, connection| {
      let data = data_reader.clone();

      machine_stats(request, response, connection, data)
    },
  );

  let ws_server_handle = handle.clone();
  let server_password = password.clone();
  routes.route(
    "/machine/[machine]/websocket",
    HttpMethod::Get,
    move |request, response, connection| {
      let ws_server_handle = ws_server_handle.clone();
      let server_password = server_password.clone();

      initialise_websocket_connection(
        request,
        response,
        connection,
        server_password,
        ws_server_handle,
      )
    },
  );

  let ws_server_handle = handle.clone();
  let data_reader = data.clone();
  routes.route(
    "/machine/[machine]/fs",
    HttpMethod::Post,
    move |request, response, connection| {
      let ws_server_handle = ws_server_handle.clone();
      let data = data_reader.clone();

      list_directory(request, response, connection, data, ws_server_handle)
    },
  );

  routes
}
