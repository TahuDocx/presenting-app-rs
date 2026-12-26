//! remote_server::server -- `RemoteServer`: start, stop, settings sync and pushes to phones.
//! Layer: remote-server  Rank: 5 (http, shared)
//! Invariant: the async runtime stays inside this type; every method is synchronous.

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use presenting_core::error::{AppError, AppErrorCode, AppResult};
use presenting_core::remote_model::{
  RemoteDeckSnapshot, RemoteServerStatus, RemoteServiceSnapshot,
};
use presenting_core::types::OutputState;
use presenting_core::workspace::WindowsOpenPatch;
use tokio::net::TcpListener;
use tokio::sync::oneshot;
use tokio::task::JoinHandle;

use crate::http::handle_request;
use crate::messages::RemoteWsServerMessage;
use crate::shared::{RemoteHost, RemoteServerConfig, Shared};

const STOP_GRACE: Duration = Duration::from_millis(500);

struct Listening {
  shutdown: oneshot::Sender<()>,
  task: JoinHandle<()>,
}

/// LAN remote server. Owns its own async runtime: call it from ordinary threads only (the UI
/// thread), never from inside a tokio task.
pub struct RemoteServer {
  runtime: tokio::runtime::Runtime,
  shared: Arc<Shared>,
  listening: Option<Listening>,
}

impl RemoteServer {
  /// Create a stopped server.
  ///
  /// # Errors
  /// `Internal` when the async runtime cannot start.
  pub fn new(config: RemoteServerConfig, host: Arc<dyn RemoteHost>) -> AppResult<Self> {
    let runtime = tokio::runtime::Builder::new_multi_thread()
      .worker_threads(2)
      .thread_name("remote-server")
      .enable_all()
      .build()
      .map_err(|err| {
        AppError::new(
          AppErrorCode::Internal,
          "Could not start the remote server runtime",
        )
        .with_detail(err.to_string())
      })?;
    Ok(Self {
      runtime,
      shared: Arc::new(Shared::new(config, host)),
      listening: None,
    })
  }

  /// Current status, without telling the host.
  #[must_use]
  pub fn status(&self) -> RemoteServerStatus {
    self.shared.build_status()
  }

  /// Port really listened on, while running.
  #[must_use]
  pub fn bound_port(&self) -> Option<u16> {
    self.shared.inner().bound_port
  }

  /// Listen on `port` of the configured address. A failure goes to `RemoteHost::on_error` and into
  /// `RemoteServerStatus::error`; it is not returned as `Err`, as in React.
  pub fn start(&mut self, port: u16, pin_length: u32) -> RemoteServerStatus {
    self.shared.auth().set_pin_length(pin_length);
    self.stop_listening();
    {
      let mut inner = self.shared.inner();
      inner.configured_port = port;
      inner.enabled = true;
      inner.last_error = None;
    }

    let address = (self.shared.listen_on, port);
    let bound = self.runtime.block_on(async {
      let listener = TcpListener::bind(address).await?;
      let bound_port = listener.local_addr()?.port();
      Ok::<_, std::io::Error>((listener, bound_port))
    });
    let (listener, bound_port) = match bound {
      Ok(pair) => pair,
      Err(err) => {
        let code = if err.kind() == std::io::ErrorKind::AddrInUse {
          AppErrorCode::PortInUse
        } else {
          AppErrorCode::Internal
        };
        self.shared.inner().last_error = Some(err.to_string());
        self.shared.host.on_error(
          &AppError::new(
            code,
            format!("Could not start LAN Remote server on port {port}"),
          )
          .with_detail(err.to_string()),
        );
        return self.shared.emit_status();
      }
    };

    let router = Router::new()
      .fallback(handle_request)
      .with_state(Arc::clone(&self.shared));
    let (shutdown, on_shutdown) = oneshot::channel::<()>();
    let task = self.runtime.spawn(async move {
      let service = router.into_make_service_with_connect_info::<SocketAddr>();
      let _ = axum::serve(listener, service)
        .with_graceful_shutdown(async move {
          let _ = on_shutdown.await;
        })
        .await;
    });
    self.listening = Some(Listening { shutdown, task });
    {
      let mut inner = self.shared.inner();
      inner.bound_port = Some(bound_port);
      inner.running = true;
    }
    self.shared.emit_status()
  }

  /// Close every phone and the port.
  fn stop_listening(&mut self) {
    self.shared.close_all("Remote server stopped");
    {
      let mut inner = self.shared.inner();
      inner.running = false;
      inner.bound_port = None;
    }
    if let Some(Listening { shutdown, mut task }) = self.listening.take() {
      let _ = shutdown.send(());
      self.runtime.block_on(async {
        if tokio::time::timeout(STOP_GRACE, &mut task).await.is_err() {
          task.abort();
        }
      });
    }
  }

  /// Switch the remote off.
  pub fn stop(&mut self) -> RemoteServerStatus {
    self.stop_listening();
    {
      let mut inner = self.shared.inner();
      inner.enabled = false;
      inner.last_error = None;
    }
    self.shared.emit_status()
  }

  /// Apply settings: start, stop, or restart on a new port. A new PIN length makes a new PIN.
  pub fn sync_config(&mut self, enabled: bool, port: u16, pin_length: u32) -> RemoteServerStatus {
    self.shared.auth().set_pin_length(pin_length);
    if !enabled {
      self.shared.inner().configured_port = port;
      return self.stop();
    }
    let is_current = {
      let inner = self.shared.inner();
      inner.running && inner.configured_port == port
    };
    if is_current {
      self.shared.emit_status()
    } else {
      self.start(port, pin_length)
    }
  }

  /// Make a new PIN; connected phones stay.
  pub fn regenerate_pin(&self) -> RemoteServerStatus {
    self.shared.auth().regenerate_pin();
    self.shared.emit_status()
  }

  /// Drop every session and disconnect every phone.
  pub fn revoke_all_sessions(&self) -> RemoteServerStatus {
    self.shared.auth().revoke_all_sessions();
    self.shared.close_all("Session revoked by operator");
    self.shared.emit_status()
  }

  /// Choose the interface shown in the QR code; an unknown address falls back to the best one.
  pub fn select_interface(&self, address: &str) -> RemoteServerStatus {
    self.shared.inner().selected_address = Some(address.to_string());
    self.shared.emit_status()
  }

  /// Store the output state and push it to every phone.
  pub fn broadcast_state(&self, state: &OutputState) {
    let mut inner = self.shared.inner();
    inner.output_state = state.clone();
    inner.broadcast(&inner.state_message());
  }

  /// Store which output windows are open and push the state again.
  pub fn set_outputs_open(&self, outputs_open: WindowsOpenPatch) {
    let mut inner = self.shared.inner();
    inner.outputs_open = Some(outputs_open);
    inner.broadcast(&inner.state_message());
  }

  /// Store the service plan and push it.
  pub fn set_service_snapshot(&self, snapshot: &RemoteServiceSnapshot) {
    let mut inner = self.shared.inner();
    inner.service = Some(snapshot.clone());
    inner.broadcast(&RemoteWsServerMessage::Service {
      service: snapshot.clone(),
    });
  }

  /// Store the active deck and push it; `None` clears it on phones.
  pub fn set_deck_snapshot(&self, snapshot: Option<&RemoteDeckSnapshot>) {
    let mut inner = self.shared.inner();
    inner.deck = snapshot.cloned();
    inner.broadcast(&RemoteWsServerMessage::Deck {
      deck: snapshot.cloned(),
    });
  }
}

impl Drop for RemoteServer {
  fn drop(&mut self) {
    self.stop_listening();
  }
}
