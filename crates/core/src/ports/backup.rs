//! presenting_core::ports::backup -- Backup archives and crash-recovery session calls.
//! Layer: core  Rank: 1
//! Invariant: defaults return `not_wired("<camelName>")`.

use super::not_wired;
use crate::error::AppResult;
use crate::library_types::{BackupArchiveInfo, CreateBackupOptions, RestoreBackupResult};
use crate::recovery::RecoverySessionSnapshot;
use crate::transfer::{
  ExportLibraryTransferOptions, ExportServiceBundleOptions, ImportTransferOptions,
  TransferExportResult, TransferImportResult, TransferInspectResult,
};

/// Backup, transfer, and recovery calls (`listBackups` .. `importTransferArchive`).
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
  /// `pickTransferExportPath` (`Ok(None)` = cancelled).
  fn pick_transfer_export_path(&self, _default_file_name: &str) -> AppResult<Option<String>> {
    not_wired("pickTransferExportPath")
  }
  /// `pickTransferImportFile` (`Ok(None)` = cancelled).
  fn pick_transfer_import_file(&self) -> AppResult<Option<String>> {
    not_wired("pickTransferImportFile")
  }
  /// `exportLibraryTransfer`.
  fn export_library_transfer(
    &self,
    _options: &ExportLibraryTransferOptions,
  ) -> AppResult<TransferExportResult> {
    not_wired("exportLibraryTransfer")
  }
  /// `exportServiceBundle`.
  fn export_service_bundle(
    &self,
    _options: &ExportServiceBundleOptions,
  ) -> AppResult<TransferExportResult> {
    not_wired("exportServiceBundle")
  }
  /// `inspectTransferArchive`.
  fn inspect_transfer_archive(&self, _zip_path: &str) -> AppResult<TransferInspectResult> {
    not_wired("inspectTransferArchive")
  }
  /// `importTransferArchive`.
  fn import_transfer_archive(
    &self,
    _options: &ImportTransferOptions,
  ) -> AppResult<TransferImportResult> {
    not_wired("importTransferArchive")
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
