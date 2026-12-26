//! presenting_ui::state::control::playlist_save -- Service Plan mutation, history entry and debounced autosave.
//! Layer: ui  Rank: 3 (pure state; `core` types and `core::ports::Backend` only)
//! Invariant: autosave timing reads `self.now_ms` (never wall clock); pending saves replace the timer due time.

use presenting_core::ports::Backend;
use presenting_core::service::{ServicePlaylist, ServicePlaylistSummary};
use presenting_core::service_plan::service_item_id_from_uuid;
use presenting_core::time::format_iso_timestamp;

use crate::state::history::HistoryCommand;

use super::{ControlState, HistoryAction};

/// History scope tag for Service Plan mutations.
pub const PLAYLIST_HISTORY_SCOPE: &str = "playlist";

/// React module vars `pending_playlist_save`, `last_playlist_save_at_ms`, the autosave timer.
#[derive(Debug, Default)]
pub struct PlaylistRuntime {
  /// Pending playlist waiting for the trailing autosave flush.
  pub pending_save: Option<ServicePlaylist>,
  /// Epoch milliseconds of the most recent `save_playlist` attempt.
  pub last_save_at_ms: i64,
  /// Epoch milliseconds when the scheduled trailing autosave fires, if armed.
  pub timer_due_at_ms: Option<i64>,
  /// Wrapping sequence counter for deterministic service item ids.
  pub item_id_seq: u32,
}

/// React `applyPlaylistMutation` options; `Some(None)` = explicit null, `None` = default.
#[derive(Debug, Clone, Default)]
pub struct PlaylistMutationOptions {
  /// Active service item id before the mutation (`None` keeps the current selection).
  pub before_active_item_id: Option<Option<String>>,
  /// Active service item id after the mutation (`None` reuses `before_active_item_id`).
  pub after_active_item_id: Option<Option<String>>,
  /// Optional status bar message to show when applying the mutation.
  pub status_message: Option<String>,
}

/// Replace the summary matching `playlist.id` in `summaries`, or prepend a new summary when missing.
#[must_use]
pub fn sync_playlist_summary_in_list(
  summaries: &[ServicePlaylistSummary],
  playlist: &ServicePlaylist,
) -> Vec<ServicePlaylistSummary> {
  let next_summary = ServicePlaylistSummary {
    id: playlist.id.clone(),
    name: playlist.name.clone(),
    item_count: u32::try_from(playlist.items.len()).unwrap_or(u32::MAX),
    updated_at: playlist.updated_at.clone(),
    corrupt: None,
    error_message: None,
  };
  if summaries.iter().any(|summary| summary.id == playlist.id) {
    summaries
      .iter()
      .map(|summary| {
        if summary.id == playlist.id {
          next_summary.clone()
        } else {
          summary.clone()
        }
      })
      .collect()
  } else {
    let mut out = Vec::with_capacity(summaries.len() + 1);
    out.push(next_summary);
    out.extend_from_slice(summaries);
    out
  }
}

impl ControlState {
  /// Generate the next deterministic `svc-` service item id from `now_ms` and `item_id_seq`.
  pub fn new_service_item_id(&mut self) -> String {
    self.playlist_runtime.item_id_seq = self.playlist_runtime.item_id_seq.wrapping_add(1);
    let uuid_prefix = format!(
      "{:04x}{:04x}",
      self.now_ms.rem_euclid(65_536),
      self.playlist_runtime.item_id_seq % 65_536
    );
    service_item_id_from_uuid(&uuid_prefix)
  }

  /// Persist `playlist` immediately through `be`, updating save status and reporting errors as toasts.
  pub fn persist_playlist_now(&mut self, be: &dyn Backend, playlist: &ServicePlaylist) -> bool {
    self.playlist_runtime.last_save_at_ms = self.now_ms;
    match be.save_playlist(playlist) {
      Err(err) => {
        self.toasts.report_app_error(
          be,
          &err,
          Some("Failed to save service playlist"),
          self.now_ms,
        );
        self.playlist_save_status = "Save failed".to_string();
        false
      }
      Ok(saved) => {
        let update_active = self.playlist_runtime.pending_save.is_none()
          && self
            .active_playlist
            .as_ref()
            .is_some_and(|current| current.id == saved.id);
        if update_active {
          if let Some(current) = self.active_playlist.as_mut() {
            current.updated_at.clone_from(&saved.updated_at);
          }
          self.playlist_save_status = "Autosaved".to_string();
        }
        self.playlists = sync_playlist_summary_in_list(&self.playlists, &saved);
        true
      }
    }
  }

  /// Persist immediately on the leading edge, or queue a trailing debounced autosave.
  pub fn schedule_playlist_autosave(&mut self, be: &dyn Backend, playlist: ServicePlaylist) {
    let interval = i64::from(self.settings.library.autosave_interval_ms).max(100);
    let elapsed = self
      .now_ms
      .saturating_sub(self.playlist_runtime.last_save_at_ms);

    if self.playlist_runtime.timer_due_at_ms.is_none() && elapsed >= interval {
      self.playlist_runtime.pending_save = None;
      let _ = self.persist_playlist_now(be, &playlist);
      return;
    }

    self.playlist_runtime.pending_save = Some(playlist);
    self.playlist_save_status = "Saving\u{2026}".to_string();
    let wait_ms = interval.saturating_sub(elapsed).max(50);
    self.playlist_runtime.timer_due_at_ms = Some(self.now_ms.saturating_add(wait_ms));
  }

  /// Make `snapshot` active, sync its summary, set non-empty `status_message`, and schedule autosave.
  pub fn apply_playlist_snapshot(
    &mut self,
    be: &dyn Backend,
    snapshot: ServicePlaylist,
    item_id: Option<String>,
    status_message: Option<&str>,
  ) {
    self.playlists = sync_playlist_summary_in_list(&self.playlists, &snapshot);
    self.active_playlist = Some(snapshot.clone());
    self.active_service_item_id = item_id;
    if let Some(message) = status_message.filter(|msg| !msg.is_empty()) {
      self.status_message = message.to_string();
    }
    self.schedule_playlist_autosave(be, snapshot);
  }

  /// Apply a playlist mutation, schedule autosave, and record a reversible `playlist` history entry.
  pub fn apply_playlist_mutation(
    &mut self,
    be: &dyn Backend,
    label: &str,
    before: &ServicePlaylist,
    after: ServicePlaylist,
    options: PlaylistMutationOptions,
  ) {
    let before_copy = before.clone();
    let mut after_copy = after;
    after_copy.updated_at = format_iso_timestamp(self.now_ms);
    let before_item_id = options
      .before_active_item_id
      .unwrap_or_else(|| self.active_service_item_id.clone());
    let after_item_id = options
      .after_active_item_id
      .unwrap_or_else(|| before_item_id.clone());

    self.apply_playlist_snapshot(
      be,
      after_copy.clone(),
      after_item_id.clone(),
      options.status_message.as_deref(),
    );

    let id = format!(
      "playlist-{}-{}-{}",
      after_copy.id,
      self.now_ms,
      self.history.past.len()
    );
    self.history.push(HistoryCommand {
      id,
      label: label.to_string(),
      scope: Some(PLAYLIST_HISTORY_SCOPE.to_string()),
      undo: HistoryAction::Playlist {
        playlist: before_copy,
        item_id: before_item_id,
        status_message: format!("Undo: {label}"),
      },
      redo: HistoryAction::Playlist {
        playlist: after_copy,
        item_id: after_item_id,
        status_message: format!("Redo: {label}"),
      },
    });
  }

  /// Cancel any armed autosave timer and persist the pending playlist immediately, if one exists.
  pub fn flush_pending_autosave(&mut self, be: &dyn Backend) {
    self.playlist_runtime.timer_due_at_ms = None;
    if let Some(to_save) = self.playlist_runtime.pending_save.take() {
      let _ = self.persist_playlist_now(be, &to_save);
    }
  }

  /// Fire the trailing autosave if a timer is armed and `now_ms` has reached `timer_due_at_ms`.
  pub fn tick_playlist_autosave(&mut self, be: &dyn Backend) {
    if self
      .playlist_runtime
      .timer_due_at_ms
      .is_some_and(|due| self.now_ms >= due)
    {
      self.flush_pending_autosave(be);
    }
  }
}
