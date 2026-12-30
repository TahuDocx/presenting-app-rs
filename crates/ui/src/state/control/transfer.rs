//! presenting_ui::state::control::transfer -- Full Machine Transfer & Single Service Bundle state actions (M33.4).
//! Layer: ui  Rank: 3 (pure state; `core` types and `core::ports` only; no Slint, services, or std::fs)
//! Invariant: Flushes pending autosave before export/import; reloads library lists and clears history after import.

use presenting_core::AppResult;
use presenting_core::ports::Backend;
use presenting_core::timer_names::apply_timer_names;
use presenting_core::timers::create_default_timers;
use presenting_core::transfer::{
  ExportLibraryTransferOptions, ExportServiceBundleOptions, ImportTransferOptions,
  TransferArchiveKind, TransferConflictPolicy, TransferExportResult, TransferImportResult,
  TransferInspectResult,
};
use presenting_core::types::{resolve_empty_background, resolve_logo_media};

use super::{ControlState, TransferModalMode, TransferWork};
use crate::state::toasts::ToastTone;

impl ControlState {
  /// Open the Transfer Library dialog in `mode`, flushing pending autosave first.
  pub fn open_transfer_modal(&mut self, be: &dyn Backend, mode: TransferModalMode) {
    self.flush_pending_autosave(be);
    self.transfer_modal_mode = Some(mode);
    if mode == TransferModalMode::ExportLibrary {
      self.transfer_preview = None;
    }
  }

  /// Close the Transfer Library dialog and clear any staged inspection preview.
  pub fn close_transfer_modal(&mut self) {
    if self.transfer_busy.is_some() {
      return;
    }
    self.transfer_modal_mode = None;
    self.transfer_preview = None;
  }

  /// Select the conflict policy for the pending import preview.
  pub fn set_transfer_policy(&mut self, policy: TransferConflictPolicy) {
    if policy == TransferConflictPolicy::ReplaceLibrary
      && self
        .transfer_preview
        .as_ref()
        .is_some_and(|preview| !preview.can_replace_library)
    {
      return;
    }
    self.transfer_policy = policy;
  }

  /// Mark that a transfer export has started; returns `false` while other transfer work runs.
  pub fn begin_transfer_work(&mut self, be: &dyn Backend, work: TransferWork) -> bool {
    if self.transfer_busy.is_some() {
      return false;
    }
    self.flush_pending_autosave(be);
    self.transfer_busy = Some(work);
    true
  }

  /// Finish a Full Library Transfer or Single Service Bundle export with toast feedback.
  pub fn finish_export_transfer(
    &mut self,
    be: &dyn Backend,
    result: AppResult<TransferExportResult>,
  ) -> Option<TransferExportResult> {
    self.transfer_busy = None;
    let exported = match result {
      Ok(exported) => exported,
      Err(err) => {
        self.toasts.report_app_error(
          be,
          &err,
          Some("Failed to export transfer archive"),
          self.now_ms,
        );
        return None;
      }
    };
    let label = match exported.kind {
      TransferArchiveKind::FullLibrary => "Library transfer exported",
      TransferArchiveKind::ServiceBundle => "Service bundle exported",
    };
    let detail = if exported.missing_media_count > 0 {
      format!(
        "{} ({} files; {} missing media skipped)",
        exported.file_name, exported.entry_count, exported.missing_media_count
      )
    } else {
      format!("{} ({} files)", exported.file_name, exported.entry_count)
    };
    self.status_message = format!("{label}: {}", exported.file_name);
    let tone = if exported.missing_media_count > 0 {
      ToastTone::Warning
    } else {
      ToastTone::Success
    };
    self.toasts.push_toast(tone, label, Some(&detail));
    Some(exported)
  }

  /// Store the dry-run archive inspection result and open the Import tab.
  pub fn finish_inspect_transfer(
    &mut self,
    be: &dyn Backend,
    result: AppResult<TransferInspectResult>,
  ) -> Option<TransferInspectResult> {
    self.transfer_busy = None;
    let inspected = match result {
      Ok(inspected) => inspected,
      Err(err) => {
        self.toasts.report_app_error(
          be,
          &err,
          Some("Failed to inspect transfer archive"),
          self.now_ms,
        );
        return None;
      }
    };
    if !inspected.can_replace_library
      && self.transfer_policy == TransferConflictPolicy::ReplaceLibrary
    {
      self.transfer_policy = TransferConflictPolicy::MergeKeepNewer;
    }
    self.transfer_preview = Some(inspected.clone());
    self.transfer_modal_mode = Some(TransferModalMode::ImportArchive);
    Some(inspected)
  }

  /// Reload library lists and settings after importing a transfer or service bundle archive.
  pub fn finish_import_transfer(
    &mut self,
    be: &dyn Backend,
    result: AppResult<TransferImportResult>,
  ) -> bool {
    self.transfer_busy = None;
    let imported = match result {
      Ok(imported) => imported,
      Err(err) => {
        self.toasts.report_app_error(
          be,
          &err,
          Some("Failed to import transfer archive"),
          self.now_ms,
        );
        return false;
      }
    };
    self.history.clear();
    self.transfer_modal_mode = None;
    self.transfer_preview = None;
    self.active_song = None;
    self.active_song_slug = None;
    self.active_presentation = None;
    self.active_presentation_slug = None;
    self.active_playlist = None;
    self.active_service_item_id = None;
    self.active_deck = None;
    self.active_slide_index = None;
    self.selected_slide_index = None;

    let _ = self.settings.load_settings(be);
    let lib = self.settings.library.clone();
    self.output.set_empty_background(
      be,
      resolve_empty_background(&lib.empty_background, lib.logo_media.as_deref()),
    );
    self
      .output
      .set_logo_media(be, resolve_logo_media(lib.logo_media.as_deref()));
    let next_timers = apply_timer_names(&self.timers, &create_default_timers(), &lib.timer_names);
    self.timers = next_timers.clone();
    self.output.set_timers(be, next_timers);

    self.load_shortcuts(be);
    self.load_section_types(be);
    self.load_songs(be);
    self.load_presentations(be);
    self.load_media(be);
    self.load_playlists(be);
    self.load_templates(be);
    self.load_stage_layouts(be);
    self.load_messages(be);

    if let Some(pl_id) = imported.imported_playlist_id.as_deref() {
      self.open_playlist(be, pl_id);
    }

    let label = match imported.kind {
      TransferArchiveKind::FullLibrary => "Library transfer imported",
      TransferArchiveKind::ServiceBundle => "Service bundle imported",
    };
    let detail = format!(
      "{} file(s) imported, {} skipped, {} overwritten. Computer settings preserved.",
      imported.imported_files, imported.skipped_conflicts, imported.overwritten_conflicts
    );
    self.status_message = format!("{label} ({} files)", imported.imported_files);
    self
      .toasts
      .push_toast(ToastTone::Success, label, Some(&detail));
    true
  }

  /// Synchronous Full Library Transfer export (used by tests and non-async callers).
  pub fn export_library_transfer(
    &mut self,
    be: &dyn Backend,
    options: &ExportLibraryTransferOptions,
  ) -> Option<TransferExportResult> {
    if !self.begin_transfer_work(be, TransferWork::ExportLibrary) {
      return None;
    }
    self.finish_export_transfer(be, be.export_library_transfer(options))
  }

  /// Synchronous Single Service Bundle export (used by tests and non-async callers).
  pub fn export_service_bundle(
    &mut self,
    be: &dyn Backend,
    options: &ExportServiceBundleOptions,
  ) -> Option<TransferExportResult> {
    if !self.begin_transfer_work(be, TransferWork::ExportBundle) {
      return None;
    }
    self.finish_export_transfer(be, be.export_service_bundle(options))
  }

  /// Synchronous dry-run archive inspection (used by tests and non-async callers).
  pub fn inspect_transfer_archive(
    &mut self,
    be: &dyn Backend,
    zip_path: &str,
  ) -> Option<TransferInspectResult> {
    if !self.begin_transfer_work(be, TransferWork::Inspect) {
      return None;
    }
    self.finish_inspect_transfer(be, be.inspect_transfer_archive(zip_path))
  }

  /// Synchronous transfer archive import (used by tests and danger-action dispatch).
  pub fn import_transfer_archive(
    &mut self,
    be: &dyn Backend,
    options: &ImportTransferOptions,
  ) -> bool {
    if !self.begin_transfer_work(be, TransferWork::Import) {
      return false;
    }
    self.finish_import_transfer(be, be.import_transfer_archive(options))
  }
}
