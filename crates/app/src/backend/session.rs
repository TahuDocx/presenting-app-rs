//! app::backend::session -- App info, window calls, backups, crash recovery, start and shutdown.
//! Layer: app  Rank: 4 (services::{backup, recovery}, infra::lock)
//! Invariant: only a confirmed close clears the recovery file and writes the closing backup.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, PoisonError};
use std::time::Duration;

use presenting_core::displays::{DisplayInfo, WindowCloseAction};
use presenting_core::error::{AppError, AppErrorCode, AppResult};
use presenting_core::library_types::{BackupArchiveInfo, CreateBackupOptions, RestoreBackupResult};
use presenting_core::lock::LOCK_HEARTBEAT_INTERVAL_MS;
use presenting_core::ports::app::AppPort;
use presenting_core::ports::backup::BackupPort;
use presenting_core::ports::output::OutputPort;
use presenting_core::recovery::RecoverySessionSnapshot;
use presenting_core::screens::second_screen;
use presenting_core::settings::MachineSettings;
use presenting_core::transfer::{
  ExportLibraryTransferOptions, ExportServiceBundleOptions, ImportTransferOptions,
  TransferExportResult, TransferImportResult, TransferInspectResult,
};
use presenting_core::types::{resolve_empty_background, resolve_logo_media};
use presenting_core::workspace::{AppInfo, WindowKind, WindowsOpenPatch};
use presenting_infra::config::load_library_settings;
use presenting_infra::lock::{current_host, refresh_library_lock, release_library_lock};
use presenting_services::backup::{self, BackupClock};
use presenting_services::{recovery, transfer};
use serde_json::json;

use super::{AppBackend, BackendEvent, FileFilter, now_ms, output_priority, own_pid};
use crate::local_time::utc_offset_minutes;

const ZIP_FILTERS: [FileFilter<'static>; 1] = [("ZIP Archives", &["zip"])];

impl AppBackend {
  /// Start the background work: search index, folder watcher, lock heartbeat, and the phone remote
  /// when it is enabled. Call once, after the UI can receive events.
  ///
  /// # Side Effects
  /// Starts threads and may open the remote port.
  pub fn start(&self) {
    self.sync_index_in_background();
    self.watch_library();
    let machine = self.core.state().machine.clone();
    if machine.remote.enabled {
      self.sync_remote(&machine);
    }

    let (stop, stopped) = mpsc::channel::<()>();
    let core = Arc::clone(&self.core);
    let interval = Duration::from_millis(LOCK_HEARTBEAT_INTERVAL_MS.unsigned_abs());
    std::thread::spawn(move || {
      let host = current_host();
      while stopped.recv_timeout(interval) == Err(RecvTimeoutError::Timeout) {
        let (lock_path, read_only) = {
          let state = core.state();
          (state.paths.library_lock.clone(), state.lock.read_only)
        };
        if !read_only {
          let _ = refresh_library_lock(&lock_path, own_pid(), &host, now_ms());
        }
      }
    });
    *self
      .heartbeat
      .lock()
      .unwrap_or_else(PoisonError::into_inner) = Some(stop);
  }

  /// Stop everything `start` began, then clear recovery, back up and release the lock as the close
  /// guard allows (React `cleanupOnExit`). A second call does nothing.
  ///
  /// # Side Effects
  /// Closes the remote port; may write a backup; removes `library.lock` when this process owns it.
  pub fn shutdown(&self) {
    let heartbeat = self
      .heartbeat
      .lock()
      .unwrap_or_else(PoisonError::into_inner)
      .take();
    if heartbeat.is_none() {
      return;
    }
    self
      .watcher
      .lock()
      .unwrap_or_else(PoisonError::into_inner)
      .take();
    self.remote().stop();

    let (paths, guard, read_only, keep_n) = {
      let state = self.core.state();
      (
        state.paths.clone(),
        state.close_guard,
        state.lock.read_only,
        i64::from(state.library.backup_keep_n),
      )
    };
    if guard.should_clear_recovery_on_exit() {
      recovery::clear_recovery_session(&paths);
    }
    if read_only {
      return;
    }
    if guard.should_run_auto_backup_on_exit()
      && let Err(err) = backup::create_auto_close_backup(&paths, keep_n, backup_clock())
    {
      tracing::warn!(message = %err.message, detail = ?err.detail, "Closing backup failed");
    }
    release_library_lock(&paths.library_lock, own_pid(), &current_host());
  }

  /// Put the open display windows where they belong; call it when the displays changed.
  pub fn place_windows(&self) {
    // In this order: the main output keeps off the display chosen for the second one, Stage off both, and
    // Confidence off all three.
    for kind in [
      WindowKind::Second,
      WindowKind::Output,
      WindowKind::Stage,
      WindowKind::Confidence,
    ] {
      self.place_window(kind);
    }
  }

  fn place_window(&self, kind: WindowKind) {
    let monitor = self.monitor_of(kind);
    self.shell.place_window(kind, monitor.as_deref());
  }

  /// The display the user chose for `kind`.
  pub(super) fn monitor_of(&self, kind: WindowKind) -> Option<String> {
    let machine = &self.core.state().machine;
    let monitor = match kind {
      WindowKind::Second => {
        return second_screen(machine).and_then(|screen| screen.monitor.clone());
      }
      WindowKind::Output => &machine.output_monitor,
      WindowKind::Stage => &machine.stage_monitor,
      WindowKind::Confidence => &machine.confidence_monitor,
    };
    monitor.clone()
  }

  /// The system closed the display window `kind`.
  ///
  /// # Side Effects
  /// Sends `BackendEvent::WindowsChanged`; phones see it too.
  pub fn window_closed(&self, kind: WindowKind) {
    let patch = self.note_window(kind, false);
    self.core.emit(BackendEvent::WindowsChanged(patch));
  }

  /// Remember whether a display window is open and tell the phones; returns the change.
  fn note_window(&self, kind: WindowKind, is_open: bool) -> WindowsOpenPatch {
    let mut patch = WindowsOpenPatch::default();
    let open = {
      let windows = &mut self.core.state().windows;
      let (window, change) = match kind {
        WindowKind::Output => (&mut windows.output, &mut patch.output),
        WindowKind::Second => (&mut windows.second, &mut patch.second),
        WindowKind::Stage => (&mut windows.stage, &mut patch.stage),
        WindowKind::Confidence => (&mut windows.confidence, &mut patch.confidence),
      };
      *window = is_open;
      *change = Some(is_open);
      *windows
    };
    self.remote().set_outputs_open(WindowsOpenPatch {
      output: Some(open.output || open.second),
      second: None,
      stage: Some(open.stage),
      confidence: Some(open.confidence),
    });
    patch
  }

  /// Save the display of `kind` under `key` and move its window there; an empty id clears the choice.
  fn set_monitor(
    &self,
    kind: WindowKind,
    key: &str,
    display_id: Option<&str>,
  ) -> AppResult<MachineSettings> {
    let machine = self.patch_machine(&json!({ key: display_id.filter(|id| !id.is_empty()) }))?;
    self.place_window(kind);
    Ok(machine)
  }
}

impl AppPort for AppBackend {
  fn get_app_info(&self) -> AppResult<AppInfo> {
    let paths = self.paths();
    let platform = match std::env::consts::OS {
      "windows" => "win32",
      "macos" => "darwin",
      other => other,
    };
    Ok(AppInfo {
      name: env!("CARGO_PKG_NAME").to_string(),
      version: env!("CARGO_PKG_VERSION").to_string(),
      platform: platform.to_string(),
      app_data_dir: paths.app_data_dir.display().to_string(),
      library_dir: paths.library_dir.display().to_string(),
    })
  }

  fn log_error(&self, message: &str, detail: Option<&str>) -> AppResult<()> {
    tracing::error!(detail, "{message}");
    Ok(())
  }

  fn force_test_error(&self) -> AppResult<()> {
    Err(
      AppError::new(AppErrorCode::Internal, "Intentional IPC error test").with_detail(
        "Triggered via Studio menu/shortcut to verify non-blocking error toast and logging.",
      ),
    )
  }

  fn minimize_window(&self) -> AppResult<()> {
    self.shell.minimize();
    Ok(())
  }

  fn maximize_window(&self) -> AppResult<()> {
    self.shell.toggle_maximized();
    Ok(())
  }

  fn close_window(&self) -> AppResult<()> {
    let action = self.core.state().close_guard.handle_window_close(true);
    match action {
      WindowCloseAction::Prompt => self.core.emit(BackendEvent::CloseRequested),
      WindowCloseAction::Allow => self.shell.quit(),
    }
    Ok(())
  }

  fn confirm_window_close(&self) -> AppResult<()> {
    self.core.state().close_guard.confirm_expected_close();
    self.shell.quit();
    Ok(())
  }

  fn toggle_window(&self, kind: WindowKind) -> AppResult<WindowsOpenPatch> {
    let monitor = self.monitor_of(kind);
    let is_open = self.shell.toggle_window(kind, monitor.as_deref())?;
    if kind == WindowKind::Second && is_open && monitor.is_some() {
      self.place_windows(); // another window may fill the display chosen for this one
    }
    Ok(self.note_window(kind, is_open))
  }

  fn list_displays(&self) -> AppResult<Vec<DisplayInfo>> {
    self.shell.list_displays()
  }

  fn set_output_display(&self, display_id: Option<&str>) -> AppResult<MachineSettings> {
    self.set_monitor(WindowKind::Output, "outputMonitor", display_id)
  }

  fn set_stage_display(&self, display_id: Option<&str>) -> AppResult<MachineSettings> {
    self.set_monitor(WindowKind::Stage, "stageMonitor", display_id)
  }

  fn set_confidence_display(&self, display_id: Option<&str>) -> AppResult<MachineSettings> {
    self.set_monitor(WindowKind::Confidence, "confidenceMonitor", display_id)
  }
}

/// Now, with the local time for the names of backup files.
fn backup_clock() -> BackupClock {
  BackupClock::at(now_ms(), utc_offset_minutes())
}

impl BackupPort for AppBackend {
  fn list_backups(&self) -> AppResult<Vec<BackupArchiveInfo>> {
    backup::list_library_backups(&self.paths())
  }

  fn create_backup(&self, options: Option<&CreateBackupOptions>) -> AppResult<BackupArchiveInfo> {
    let keep_n = i64::from(self.core.state().library.backup_keep_n);
    let options = options.cloned().unwrap_or_default();
    backup::create_library_backup(&self.paths(), &options, keep_n, backup_clock())
  }

  fn pick_backup_save_path(&self) -> AppResult<Option<String>> {
    let start = self.paths().backups_dir.join("presenting-app-backup.zip");
    let picked = self
      .shell
      .pick_save_path("Save Library Backup", &start, &ZIP_FILTERS);
    Ok(picked.map(|path| path.display().to_string()))
  }

  fn pick_backup_restore_file(&self) -> AppResult<Option<String>> {
    let start: PathBuf = self.paths().backups_dir;
    let picked = self.shell.pick_files(
      "Select Library Backup Archive",
      Some(&start),
      &ZIP_FILTERS,
      false,
    );
    Ok(picked.first().map(|path| path.display().to_string()))
  }

  fn restore_backup(&self, zip_path: &str) -> AppResult<RestoreBackupResult> {
    let paths = self.writable_paths()?;
    let restored = backup::restore_library_backup(&paths, Path::new(zip_path))?;
    let library = presenting_services::settings::hydrate_library_settings(
      &paths,
      load_library_settings(&paths, false)?,
    );
    self.core.state().library = library;
    Ok(restored)
  }

  fn pick_transfer_export_path(&self, default_file_name: &str) -> AppResult<Option<String>> {
    let fallback = if default_file_name.trim().is_empty() {
      "presenting-app-transfer.zip"
    } else {
      default_file_name
    };
    let start = self.paths().backups_dir.join(fallback);
    let picked = self
      .shell
      .pick_save_path("Export Transfer Archive", &start, &ZIP_FILTERS);
    Ok(picked.map(|path| path.display().to_string()))
  }

  fn pick_transfer_import_file(&self) -> AppResult<Option<String>> {
    let start: PathBuf = self.paths().backups_dir;
    let picked = self.shell.pick_files(
      "Select Transfer or Service Bundle Archive",
      Some(&start),
      &ZIP_FILTERS,
      false,
    );
    Ok(picked.first().map(|path| path.display().to_string()))
  }

  fn export_library_transfer(
    &self,
    options: &ExportLibraryTransferOptions,
  ) -> AppResult<TransferExportResult> {
    let media_folder = self.core.state().library.media_folder.clone();
    transfer::export_library_transfer(
      &self.paths(),
      media_folder.as_deref(),
      options,
      backup_clock(),
    )
  }

  fn export_service_bundle(
    &self,
    options: &ExportServiceBundleOptions,
  ) -> AppResult<TransferExportResult> {
    let media_folder = self.core.state().library.media_folder.clone();
    transfer::export_service_bundle(
      &self.paths(),
      media_folder.as_deref(),
      options,
      backup_clock(),
    )
  }

  fn inspect_transfer_archive(&self, zip_path: &str) -> AppResult<TransferInspectResult> {
    transfer::inspect_transfer_archive(&self.paths(), Path::new(zip_path))
  }

  fn import_transfer_archive(
    &self,
    options: &ImportTransferOptions,
  ) -> AppResult<TransferImportResult> {
    let paths = self.writable_paths()?;
    let imported = transfer::import_transfer_archive(&paths, options)?;
    let library = presenting_services::settings::hydrate_library_settings(
      &paths,
      load_library_settings(&paths, false)?,
    );
    let empty = resolve_empty_background(&library.empty_background, library.logo_media.as_deref());
    let logo = resolve_logo_media(library.logo_media.as_deref());
    let priority = output_priority(library.background_priority);

    let mut state = self.core.state();
    state.library = library;
    let mut output = state.output.clone();
    drop(state);
    if output.empty_background != empty
      || output.logo_media != Some(logo.clone())
      || output.background_priority != priority
    {
      output.empty_background = empty;
      output.logo_media = Some(logo);
      output.background_priority = priority;
      output.rev += 1;
      self.broadcast_output(&output)?;
    }
    Ok(imported)
  }

  fn get_recovery_session(&self) -> AppResult<Option<RecoverySessionSnapshot>> {
    Ok(self.core.state().recovery.clone())
  }

  fn save_recovery_session(&self, snapshot: &RecoverySessionSnapshot) -> AppResult<()> {
    let (paths, ignore) = {
      let state = self.core.state();
      (
        state.paths.clone(),
        state.close_guard.should_ignore_recovery_save(),
      )
    };
    if ignore {
      return Ok(());
    }
    recovery::write_recovery_session(&paths, snapshot, now_ms())
  }

  fn clear_recovery_session(&self) -> AppResult<()> {
    self.core.state().recovery = None;
    recovery::clear_recovery_session(&self.paths());
    Ok(())
  }
}
