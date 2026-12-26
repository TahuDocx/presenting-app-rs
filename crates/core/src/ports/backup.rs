//! presenting_core::ports::backup -- Backup archives and crash-recovery session calls.
//! Layer: core  Rank: 1
//! Invariant: defaults return `not_wired("<camelName>")`.

use super::not_wired;
use crate::error::AppResult;
use crate::library_types::{BackupArchiveInfo, CreateBackupOptions, RestoreBackupResult};
use crate::recovery::RecoverySessionSnapshot;

/// Backup and recovery calls (`listBackups` .. `clearRecoverySession`).
pub trait BackupPort {
  /// `listBackups`.
  fn list_backups(&self) -> AppResult<Vec<BackupArchiveInfo>> {
    not_wired("listBackups")
  }
  /// `createBackup`.
  fn create_backup(&self, _options: Option<&CreateBackupOptions>) -> AppResult<BackupArchiveInfo> {
    not_wired("createBackup")
  }
  /// `pickBackupSavePath` (`Ok(None)` = cancelled).
  fn pick_backup_save_path(&self) -> AppResult<Option<String>> {
    not_wired("pickBackupSavePath")
  }
  /// `pickBackupRestoreFile` (`Ok(None)` = cancelled).
  fn pick_backup_restore_file(&self) -> AppResult<Option<String>> {
    not_wired("pickBackupRestoreFile")
  }
  /// `restoreBackup`.
  fn restore_backup(&self, _zip_path: &str) -> AppResult<RestoreBackupResult> {
    not_wired("restoreBackup")
  }
  /// `getRecoverySession`.
  fn get_recovery_session(&self) -> AppResult<Option<RecoverySessionSnapshot>> {
    not_wired("getRecoverySession")
  }
  /// `saveRecoverySession`.
  fn save_recovery_session(&self, _snapshot: &RecoverySessionSnapshot) -> AppResult<()> {
    not_wired("saveRecoverySession")
  }
  /// `clearRecoverySession`.
  fn clear_recovery_session(&self) -> AppResult<()> {
    not_wired("clearRecoverySession")
  }
}
