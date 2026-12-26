//! app::backend::remote -- Phone remote: server ownership, phone queries and machine setting patches.
//! Layer: app  Rank: 4 (remote-server, services::{bible, search, settings, storage})
//! Invariant: the server lock is taken after the state lock is released, never while it is held.

use std::net::Ipv4Addr;
use std::path::PathBuf;
use std::sync::{Arc, MutexGuard, PoisonError};

use presenting_core::bible::{BibleLookupResult, BibleTranslationInfo};
use presenting_core::error::{AppError, AppResult};
use presenting_core::ports::remote::RemotePort;
use presenting_core::remote_model::{
  RemoteCommand, RemoteDeckSnapshot, RemoteServerStatus, RemoteServiceSnapshot,
};
use presenting_core::search::{REMOTE_SONG_SEARCH_LIMIT, RemoteSongHit};
use presenting_core::settings::MachineSettings;
use presenting_remote_server::server::RemoteServer;
use presenting_remote_server::shared::{RemoteHost, RemoteServerConfig};
use presenting_services::settings::update_machine_settings;
use presenting_services::{bible, search, storage};
use serde_json::json;

use super::{AppBackend, BackendEvent, Core};

/// App side of the server. Paths are read per call, so a moved library is honoured.
struct RemoteBridge(Arc<Core>);

impl RemoteHost for RemoteBridge {
  fn on_command(&self, command: RemoteCommand) {
    self.0.emit(BackendEvent::RemoteCommand(command));
  }

  fn on_status_change(&self, status: &RemoteServerStatus) {
    self.0.emit(BackendEvent::RemoteStatus(status.clone()));
  }

  fn on_error(&self, error: &AppError) {
    tracing::error!(code = ?error.code, message = %error.message, detail = ?error.detail, "Remote server");
  }

  fn search_songs(&self, text: &str) -> AppResult<Vec<RemoteSongHit>> {
    let paths = self.0.paths();
    let songs = storage::list_songs(&paths)?.songs;
    search::search_remote_songs(&paths, &songs, text, REMOTE_SONG_SEARCH_LIMIT)
  }

  fn list_translations(&self) -> AppResult<Vec<BibleTranslationInfo>> {
    bible::list_bible_translations(&self.0.paths())
  }

  fn lookup_passage(&self, translation_id: &str, reference: &str) -> AppResult<BibleLookupResult> {
    bible::lookup_bible_reference(&self.0.paths(), translation_id, reference)
  }
}

/// Stopped server that answers from `core`.
pub(super) fn new_server(
  core: &Arc<Core>,
  static_dir: PathBuf,
  listen_on: Ipv4Addr,
) -> AppResult<RemoteServer> {
  let config = {
    let state = core.state();
    RemoteServerConfig {
      static_dir,
      listen_on,
      enabled: state.machine.remote.enabled,
      port: state.machine.remote.port,
      pin_length: state.machine.pin_length,
      output_state: state.output.clone(),
    }
  };
  RemoteServer::new(config, Arc::new(RemoteBridge(Arc::clone(core))))
}

impl AppBackend {
  /// Lock the remote server; no `state` guard may live here.
  pub(super) fn remote(&self) -> MutexGuard<'_, RemoteServer> {
    self.remote.lock().unwrap_or_else(PoisonError::into_inner)
  }

  /// Start, stop or restart the server to match `machine`.
  pub(super) fn sync_remote(&self, machine: &MachineSettings) -> RemoteServerStatus {
    self.remote().sync_config(
      machine.remote.enabled,
      machine.remote.port,
      machine.pin_length,
    )
  }

  /// Save a partial machine settings update and keep the result as the current state.
  pub(super) fn patch_machine(&self, patch: &serde_json::Value) -> AppResult<MachineSettings> {
    let (app_data_dir, current) = {
      let state = self.core.state();
      (state.paths.app_data_dir.clone(), state.machine.clone())
    };
    let result = update_machine_settings(&app_data_dir, &current, patch)?;
    let mut state = self.core.state();
    state.machine = result.machine.clone();
    state.paths = result.paths;
    Ok(result.machine)
  }
}

impl RemotePort for AppBackend {
  fn get_remote_status(&self) -> AppResult<RemoteServerStatus> {
    Ok(self.remote().status())
  }

  fn set_remote_enabled(&self, enabled: bool) -> AppResult<RemoteServerStatus> {
    let machine = self.patch_machine(&json!({ "remote": { "enabled": enabled } }))?;
    Ok(self.sync_remote(&machine))
  }

  fn regenerate_remote_pin(&self) -> AppResult<RemoteServerStatus> {
    Ok(self.remote().regenerate_pin())
  }

  fn revoke_remote_sessions(&self) -> AppResult<RemoteServerStatus> {
    Ok(self.remote().revoke_all_sessions())
  }

  fn select_remote_interface(&self, address: &str) -> AppResult<RemoteServerStatus> {
    Ok(self.remote().select_interface(address))
  }

  fn publish_remote_service(&self, snapshot: &RemoteServiceSnapshot) -> AppResult<()> {
    self.remote().set_service_snapshot(snapshot);
    Ok(())
  }

  fn publish_remote_deck(&self, snapshot: Option<&RemoteDeckSnapshot>) -> AppResult<()> {
    self.remote().set_deck_snapshot(snapshot);
    Ok(())
  }
}
