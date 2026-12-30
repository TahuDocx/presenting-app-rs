//! presenting_ui::state::control::backup_recovery -- Backup modal, listing backups, and creating backups.
//! Layer: ui  Rank: 3 (pure state; `core` types and `core::ports` only; no Slint, services, or std::fs)
//! Invariant: matches React `control-store.ts` lines 3979-4013; flushes pending autosave before modal open/backup create.

use presenting_core::AppResult;
use presenting_core::content::DeckItemKind;
use presenting_core::library_types::{BackupArchiveInfo, CreateBackupOptions, RestoreBackupResult};
use presenting_core::ports::Backend;
use presenting_core::recovery::{RecoveryDeckKind, RecoveryInput, build_recovery_snapshot};
use presenting_core::time::format_iso_timestamp;
use presenting_core::timer_names::apply_timer_names;
use presenting_core::timers::create_default_timers;

use crate::state::toasts::ToastTone;

use super::{BackupModalMode, BackupWork, ControlState};

impl ControlState {
  /// Opens the backup modal in `mode`, flushes any pending autosave, and reloads the backups list.
  pub fn open_backup_modal(&mut self, be: &dyn Backend, mode: BackupModalMode) {
    self.begin_backup_modal(be, mode);
    self.load_backups(be);
  }

  /// Opens the backup modal and flushes any pending autosave; the list comes with `finish_load_backups`.
  pub fn begin_backup_modal(&mut self, be: &dyn Backend, mode: BackupModalMode) {
    self.flush_pending_autosave(be);
    self.backup_modal_mode = Some(mode);
  }

  /// Closes the backup modal without clearing the cached `backups` list.
  pub fn close_backup_modal(&mut self) {
    self.backup_modal_mode = None;
  }

  /// Fetches available backup archives via `be`, reporting any error as a toast.
  pub fn load_backups(&mut self, be: &dyn Backend) {
    self.finish_load_backups(be, be.list_backups());
  }

  /// Shows the archives that were read, or the error as a toast.
  pub fn finish_load_backups(
    &mut self,
    be: &dyn Backend,
    result: AppResult<Vec<BackupArchiveInfo>>,
  ) {
    match result {
      Ok(list) => self.backups = list,
      Err(err) => {
        self
          .toasts
          .report_app_error(be, &err, Some("Failed to list backups"), self.now_ms);
      }
    }
  }

  /// Flushes any pending autosave, creates a backup archive via `be`, refreshes `backups`, and shows a success status/toast.
  pub fn create_backup(
    &mut self,
    be: &dyn Backend,
    options: Option<&CreateBackupOptions>,
  ) -> Option<BackupArchiveInfo> {
    if !self.begin_create_backup(be) {
      return None;
    }
    let made = be.create_backup(options);
    self.finish_create_backup(be, made.map(|info| (info, be.list_backups())))
  }

  /// Flushes any pending autosave and notes that a backup is being written; false while other backup work runs.
  pub fn begin_create_backup(&mut self, be: &dyn Backend) -> bool {
    if self.backup_busy.is_some() {
      return false;
    }
    self.flush_pending_autosave(be);
    self.backup_busy = Some(BackupWork::Create);
    true
  }

  /// Shows the new archive and the list read after it, or the error as a toast.
  pub fn finish_create_backup(
    &mut self,
    be: &dyn Backend,
    made: AppResult<(BackupArchiveInfo, AppResult<Vec<BackupArchiveInfo>>)>,
  ) -> Option<BackupArchiveInfo> {
    self.backup_busy = None;
    let (info, list) = match made {
      Ok(made) => made,
      Err(err) => {
        self
          .toasts
          .report_app_error(be, &err, Some("Failed to create backup"), self.now_ms);
        return None;
      }
    };
    self.finish_load_backups(be, list);
    self.status_message = format!("Backup created: {}", info.file_name);
    let detail = format!("{} ({} files)", info.file_name, info.entry_count);
    self
      .toasts
      .push_toast(ToastTone::Success, "Backup created", Some(&detail));
    Some(info)
  }

  /// Flushes autosave, restores the backup archive at `zip_path`, clears live state and reloads the library.
  ///
  /// # Side Effects
  /// Restores files via `be`, clears history and the live selection, reloads settings, timers and
  /// every library list, and pushes a toast (success or error).
  pub fn restore_backup(&mut self, be: &dyn Backend, zip_path: &str) -> bool {
    if !self.begin_restore_backup(be) {
      return false;
    }
    self.finish_restore_backup(be, be.restore_backup(zip_path))
  }

  /// Flushes autosave and notes that a restore runs; false while other backup work runs.
  pub fn begin_restore_backup(&mut self, be: &dyn Backend) -> bool {
    if self.backup_busy.is_some() {
      return false;
    }
    self.flush_pending_autosave(be);
    self.backup_busy = Some(BackupWork::Restore);
    true
  }

  /// Clears live state and reloads the library after a restore, or shows the error as a toast.
  ///
  /// # Side Effects
  /// As `restore_backup`, without the files.
  pub fn finish_restore_backup(
    &mut self,
    be: &dyn Backend,
    result: AppResult<RestoreBackupResult>,
  ) -> bool {
    self.backup_busy = None;
    let restored = match result {
      Ok(restored) => restored,
      Err(err) => {
        self
          .toasts
          .report_app_error(be, &err, Some("Failed to restore backup"), self.now_ms);
        return false;
      }
    };
    self.history.clear();
    self.backup_modal_mode = None;
    self.active_song = None;
    self.active_song_slug = None;
    self.active_presentation = None;
    self.active_presentation_slug = None;
    self.active_playlist = None;
    self.active_service_item_id = None;
    self.active_deck = None;
    self.active_slide_index = None;
    self.selected_slide_index = None;

    // A failed settings load only records `last_error`; no toast (React ignores it too).
    let _ = self.settings.load_settings(be);
    let next = apply_timer_names(
      &self.timers,
      &create_default_timers(),
      &self.settings.library.timer_names,
    );
    self.timers = next.clone();
    self.output.set_timers(be, next);

    self.load_shortcuts(be);
    self.load_section_types(be);
    self.load_songs(be);
    self.load_presentations(be);
    self.load_media(be);
    self.load_playlists(be);
    self.load_templates(be);
    self.load_stage_layouts(be);
    self.load_messages(be);

    self.status_message = format!("Restored backup ({} files)", restored.restored_files);
    let detail = format!(
      "Restored {} file(s). Computer settings preserved.",
      restored.restored_files
    );
    self
      .toasts
      .push_toast(ToastTone::Success, "Library backup restored", Some(&detail));
    true
  }

  /// Saves the live session for crash recovery; skipped before the startup check or while a snapshot is pending.
  pub fn save_recovery_snapshot_now(&self, be: &dyn Backend) {
    if !self.has_checked_recovery || self.recovery_snapshot.is_some() {
      return;
    }
    let kind = self.active_deck.as_ref().map(|deck| match deck.kind {
      DeckItemKind::Song => RecoveryDeckKind::Song,
      DeckItemKind::Presentation => RecoveryDeckKind::Presentation,
      DeckItemKind::Bible => RecoveryDeckKind::Bible,
    });
    let slug = match kind {
      Some(RecoveryDeckKind::Song) => self.active_song_slug.clone(),
      Some(RecoveryDeckKind::Presentation) => self.active_presentation_slug.clone(),
      _ => None,
    };
    let saved_at = format_iso_timestamp(self.now_ms);
    let snapshot = build_recovery_snapshot(
      RecoveryInput {
        active_playlist_id: self.active_playlist.as_ref().map(|pl| pl.id.clone()),
        active_service_item_id: self.active_service_item_id.clone(),
        active_deck_kind: kind,
        active_deck_slug: slug,
        active_slide_index: self.active_slide_index.map(|i| i as u32),
        output_state: self.output.output_state.clone(),
      },
      &saved_at,
    );
    let _ = be.save_recovery_session(&snapshot);
  }

  /// Re-opens the recovered deck, restores the output fields, and clears the recovery file.
  pub fn resume_recovered_session(&mut self, be: &dyn Backend) {
    let Some(snapshot) = self.recovery_snapshot.clone() else {
      return;
    };
    match (
      snapshot.active_deck_kind,
      snapshot.active_deck_slug.as_deref(),
    ) {
      (Some(RecoveryDeckKind::Song), Some(slug)) => self.select_song(be, slug, false),
      (Some(RecoveryDeckKind::Presentation), Some(slug)) => {
        self.select_presentation(be, slug, false);
      }
      _ => {}
    }
    let saved = snapshot.output_state;
    self.output.set_output(be, |state| {
      state.show_state = saved.show_state;
      state.clear_held = saved.clear_held;
      state.idle_output = saved.idle_output;
      state.background = saved.background;
      state.background_source = saved.background_source;
      state.content = saved.content;
      state.next_preview = saved.next_preview;
      state.next_item_title = saved.next_item_title;
      state.template = saved.template;
      state.cleared = saved.cleared;
    });
    let index = snapshot.active_slide_index.map(|i| i as usize);
    self.recovery_snapshot = None;
    self.active_service_item_id = snapshot.active_service_item_id;
    self.active_slide_index = index;
    self.selected_slide_index = index;
    self.status_message = "Recovered previous live session".to_string();
    let _ = be.clear_recovery_session();
  }

  /// Drops the pending recovery snapshot and clears the recovery file.
  pub fn dismiss_recovery_session(&mut self, be: &dyn Backend) {
    self.recovery_snapshot = None;
    self.status_message = "Crash recovery dismissed".to_string();
    let _ = be.clear_recovery_session();
  }
}
