//! remote_server::shared -- State shared by the controller, the HTTP handler and the sockets.
//! Layer: remote-server  Rank: 2 (sessions, network, messages)
//! Invariant: no lock is held while a `RemoteHost` method runs.

use std::net::Ipv4Addr;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use presenting_core::bible::{BibleLookupResult, BibleTranslationInfo};
use presenting_core::error::{AppError, AppErrorCode, AppResult};
use presenting_core::remote_model::{
  RemoteCommand, RemoteConnectedClient, RemoteDeckSnapshot, RemoteServerStatus,
  RemoteServiceSnapshot,
};
use presenting_core::search::RemoteSongHit;
use presenting_core::types::OutputState;
use presenting_core::workspace::WindowsOpenPatch;
use tokio::sync::mpsc;

use crate::messages::RemoteWsServerMessage;
use crate::network::{generate_remote_qr_svg, list_lan_interfaces};
use crate::sessions::{RemoteAuthManager, RemoteAuthOptions};

fn queries_unavailable<T>() -> AppResult<T> {
  Err(AppError::new(
    AppErrorCode::Internal,
    "Remote queries are not available",
  ))
}

/// What the server needs from the app. Methods run on server threads, or on the thread that
/// called a `RemoteServer` method.
pub trait RemoteHost: Send + Sync + 'static {
  /// A validated phone command.
  fn on_command(&self, command: RemoteCommand);

  /// The status changed (client joined or left, PIN, address, start, stop).
  fn on_status_change(&self, _status: &RemoteServerStatus) {}

  /// The server could not start.
  fn on_error(&self, _error: &AppError) {}

  /// Songs matching `text`; empty text lists the library.
  ///
  /// # Errors
  /// Any library error; its message is sent to the phone.
  fn search_songs(&self, _text: &str) -> AppResult<Vec<RemoteSongHit>> {
    queries_unavailable()
  }

  /// Installed Bible translations.
  ///
  /// # Errors
  /// Any library error; its message is sent to the phone.
  fn list_translations(&self) -> AppResult<Vec<BibleTranslationInfo>> {
    queries_unavailable()
  }

  /// Verses of `reference`.
  ///
  /// # Errors
  /// Any lookup error; its message is sent to the phone.
  fn lookup_passage(
    &self,
    _translation_id: &str,
    _reference: &str,
  ) -> AppResult<BibleLookupResult> {
    queries_unavailable()
  }
}

/// Start values of a `RemoteServer`.
#[derive(Debug, Clone)]
pub struct RemoteServerConfig {
  /// Folder with the built phone bundle.
  pub static_dir: PathBuf,
  /// Address to listen on: `UNSPECIFIED` (all interfaces) in the app, `LOCALHOST` in tests, where
  /// a wider address makes Windows Firewall prompt for every new test binary.
  pub listen_on: Ipv4Addr,
  /// Remote switched on in settings.
  pub enabled: bool,
  /// Port from settings; 0 picks a free one.
  pub port: u16,
  /// PIN digit count from settings.
  pub pin_length: u32,
  /// Output state phones see until the first broadcast.
  pub output_state: OutputState,
}

/// Item of a phone's send queue.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outgoing {
  /// One JSON text frame.
  Text(String),
  /// Close with code 4001 and a reason.
  Close(String),
}

/// One connected phone.
pub struct Client {
  /// Number of this socket; a client id may reconnect with a new socket.
  pub socket_id: u64,
  /// Entry shown in the client list.
  pub info: RemoteConnectedClient,
  /// Send queue of the socket.
  pub queue: mpsc::UnboundedSender<Outgoing>,
}

/// Data behind the lock.
pub struct Inner {
  /// Remote switched on.
  pub enabled: bool,
  /// Port is open.
  pub running: bool,
  /// Port asked for.
  pub configured_port: u16,
  /// Port really listened on.
  pub bound_port: Option<u16>,
  /// Interface shown in the QR code.
  pub selected_address: Option<String>,
  /// Last start error.
  pub last_error: Option<String>,
  /// Number of the newest socket.
  pub next_socket_id: u64,
  /// Connected phones, oldest first.
  pub clients: Vec<Client>,
  /// Output state phones mirror.
  pub output_state: OutputState,
  /// Open output windows.
  pub outputs_open: Option<WindowsOpenPatch>,
  /// Service plan, once published.
  pub service: Option<RemoteServiceSnapshot>,
  /// Active deck, when there is one.
  pub deck: Option<RemoteDeckSnapshot>,
}

impl Inner {
  /// `state` message for the current output.
  #[must_use]
  pub fn state_message(&self) -> RemoteWsServerMessage {
    RemoteWsServerMessage::State {
      output_state: Box::new(self.output_state.clone()),
      outputs_open: self.outputs_open,
    }
  }

  /// Queue one message for every connected phone.
  pub fn broadcast(&self, message: &RemoteWsServerMessage) {
    if self.clients.is_empty() {
      return;
    }
    let text = to_json(message);
    for client in &self.clients {
      let _ = client.queue.send(Outgoing::Text(text.clone()));
    }
  }
}

/// Shared state; cheap to pass around as `Arc<Shared>`.
pub struct Shared {
  /// Folder with the built phone bundle.
  pub static_dir: PathBuf,
  /// Address to listen on.
  pub listen_on: Ipv4Addr,
  /// App callbacks.
  pub host: Arc<dyn RemoteHost>,
  auth: Mutex<RemoteAuthManager>,
  inner: Mutex<Inner>,
}

/// Epoch milliseconds now.
#[must_use]
pub fn now_ms() -> i64 {
  SystemTime::now()
    .duration_since(UNIX_EPOCH)
    .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
}

/// JSON text of a server message.
#[must_use]
pub fn to_json(message: &RemoteWsServerMessage) -> String {
  serde_json::to_string(message).unwrap_or_default()
}

impl Shared {
  /// Stopped state from the start values.
  #[must_use]
  pub fn new(config: RemoteServerConfig, host: Arc<dyn RemoteHost>) -> Self {
    Self {
      static_dir: config.static_dir,
      listen_on: config.listen_on,
      host,
      auth: Mutex::new(RemoteAuthManager::new(&RemoteAuthOptions {
        pin_length: Some(config.pin_length),
        ..RemoteAuthOptions::default()
      })),
      inner: Mutex::new(Inner {
        enabled: config.enabled,
        running: false,
        configured_port: config.port,
        bound_port: None,
        selected_address: None,
        last_error: None,
        next_socket_id: 0,
        clients: Vec::new(),
        output_state: config.output_state,
        outputs_open: None,
        service: None,
        deck: None,
      }),
    }
  }

  /// Lock the PIN and session manager.
  pub fn auth(&self) -> MutexGuard<'_, RemoteAuthManager> {
    self.auth.lock().unwrap_or_else(PoisonError::into_inner)
  }

  /// Lock the server data. Never call a `host` method while the guard lives.
  pub fn inner(&self) -> MutexGuard<'_, Inner> {
    self.inner.lock().unwrap_or_else(PoisonError::into_inner)
  }

  /// Current status. An unknown selected address falls back to the best interface.
  #[must_use]
  pub fn build_status(&self) -> RemoteServerStatus {
    let (pin, pin_length, (max_failed_attempts, lockout_seconds)) = {
      let auth = self.auth();
      (
        auth.pin().to_string(),
        auth.pin_length(),
        auth.lockout_config(),
      )
    };
    let mut inner = self.inner();
    let port = inner.bound_port.unwrap_or(inner.configured_port);
    let interfaces = list_lan_interfaces(port);
    let chosen = interfaces
      .iter()
      .find(|item| Some(&item.address) == inner.selected_address.as_ref())
      .or(interfaces.first())
      .cloned();
    inner.selected_address = chosen.as_ref().map(|item| item.address.clone());
    let url = chosen.map(|item| item.url);
    RemoteServerStatus {
      enabled: inner.enabled,
      running: inner.running,
      port,
      pin,
      pin_length,
      selected_address: inner.selected_address.clone(),
      qr_svg: url.as_deref().and_then(generate_remote_qr_svg),
      url,
      interfaces,
      connected_clients: inner.clients.iter().map(|c| c.info.clone()).collect(),
      max_failed_attempts,
      lockout_seconds,
      error: inner.last_error.clone(),
    }
  }

  /// Build the status and report it to the host.
  pub fn emit_status(&self) -> RemoteServerStatus {
    let status = self.build_status();
    self.host.on_status_change(&status);
    status
  }

  /// Tell every phone why, close its socket, and forget it.
  pub fn close_all(&self, reason: &str) {
    let text = to_json(&RemoteWsServerMessage::Revoked {
      reason: reason.to_string(),
    });
    for client in self.inner().clients.drain(..) {
      let _ = client.queue.send(Outgoing::Text(text.clone()));
      let _ = client.queue.send(Outgoing::Close(reason.to_string()));
    }
  }
}
