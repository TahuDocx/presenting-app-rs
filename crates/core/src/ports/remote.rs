//! presenting_core::ports::remote -- Phone remote server calls and snapshot publishing.
//! Layer: core  Rank: 1
//! Invariant: defaults return `not_wired("<camelName>")`; status/commands arrive through
//! `ControlState::handle_remote_status` / `handle_remote_command`, not this port.

use super::not_wired;
use crate::error::AppResult;
use crate::remote_model::{RemoteDeckSnapshot, RemoteServerStatus, RemoteServiceSnapshot};

/// Remote calls (`getRemoteStatus` .. `publishRemoteDeck`).
pub trait RemotePort {
  /// `getRemoteStatus`.
  fn get_remote_status(&self) -> AppResult<RemoteServerStatus> {
    not_wired("getRemoteStatus")
  }
  /// `setRemoteEnabled`.
  fn set_remote_enabled(&self, _enabled: bool) -> AppResult<RemoteServerStatus> {
    not_wired("setRemoteEnabled")
  }
  /// `regenerateRemotePin`.
  fn regenerate_remote_pin(&self) -> AppResult<RemoteServerStatus> {
    not_wired("regenerateRemotePin")
  }
  /// `revokeRemoteSessions`.
  fn revoke_remote_sessions(&self) -> AppResult<RemoteServerStatus> {
    not_wired("revokeRemoteSessions")
  }
  /// `selectRemoteInterface`.
  fn select_remote_interface(&self, _address: &str) -> AppResult<RemoteServerStatus> {
    not_wired("selectRemoteInterface")
  }
  /// `publishRemoteService`.
  fn publish_remote_service(&self, _snapshot: &RemoteServiceSnapshot) -> AppResult<()> {
    not_wired("publishRemoteService")
  }
  /// `publishRemoteDeck` (`None` = no active deck).
  fn publish_remote_deck(&self, _snapshot: Option<&RemoteDeckSnapshot>) -> AppResult<()> {
    not_wired("publishRemoteDeck")
  }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
  use super::*;
  use crate::error::{AppErrorCode, AppResult};
  use crate::ports::backup::BackupPort;
  use crate::recovery::RecoverySessionSnapshot;

  struct Fake;

  impl BackupPort for Fake {
    fn get_recovery_session(&self) -> AppResult<Option<RecoverySessionSnapshot>> {
      Ok(None)
    }
  }

  impl RemotePort for Fake {}

  #[test]
  fn ports_backup_remote_defaults() {
    let err = Fake.create_backup(None).unwrap_err();
    assert_eq!(err.message, "Port not wired: createBackup");

    let err = Fake.publish_remote_deck(None).unwrap_err();
    assert_eq!(err.message, "Port not wired: publishRemoteDeck");

    let err = Fake.set_remote_enabled(true).unwrap_err();
    assert_eq!(err.code, AppErrorCode::Internal);
    assert_eq!(err.message, "Port not wired: setRemoteEnabled");

    assert_eq!(Fake.get_recovery_session(), Ok(None));
  }
}
