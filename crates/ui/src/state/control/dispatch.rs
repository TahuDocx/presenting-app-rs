//! presenting_ui::state::control::dispatch -- Undo/redo execution and history payload dispatch.
//! Layer: ui  Rank: 3 (pure state; `core::ports::Backend` and sibling control actions only)
//! Invariant: matches React history-store undo/redo.

use presenting_core::content::DeckItemKind;
use presenting_core::group_colors::build_flat_deck_slides;
use presenting_core::ports::Backend;
use presenting_core::slide_elements::{
  ElementsPatch, SlideOverridePatch, delete_slide_from_presentation,
};

use super::{ControlState, DangerAction, DangerConfirmRequest, HistoryAction};

impl ControlState {
  /// Applies the newest undo command if not already applying; returns `true` if one ran.
  pub fn undo(&mut self, be: &dyn Backend) -> bool {
    let Some(action) = self.history.start_undo() else {
      return false;
    };
    self.apply_history_action(be, &action);
    self.history.finish(true)
  }

  /// Applies the newest redo command if not already applying; returns `true` if one ran.
  pub fn redo(&mut self, be: &dyn Backend) -> bool {
    let Some(action) = self.history.start_redo() else {
      return false;
    };
    self.apply_history_action(be, &action);
    self.history.finish(true)
  }

  /// Undo or redo of a Stage mode draft edit: put the layout and the selection back and mark the
  /// draft dirty. Nothing happens without a draft.
  pub(super) fn apply_stage_history(
    &mut self,
    layout: &presenting_core::types::StageLayout,
    selected_id: Option<String>,
  ) {
    if let Some(draft) = self.stage_draft.as_mut() {
      draft.layout = layout.clone();
      draft.selected_id = selected_id;
      draft.dirty = true;
    }
  }

  /// Runs a single history action payload against `self` and `be`.
  pub fn apply_history_action(&mut self, be: &dyn Backend, action: &HistoryAction) {
    match action {
      HistoryAction::SlideDraft {
        snapshot,
        selected_id,
      } => self.apply_slide_history(snapshot, selected_id.as_deref()),
      HistoryAction::TemplateDraft {
        template,
        selected_id,
      } => self.apply_template_history(template, selected_id.as_deref()),
      HistoryAction::StageDraft {
        layout,
        selected_id,
      } => {
        self.apply_stage_history(layout, selected_id.clone());
      }
      HistoryAction::Playlist {
        playlist,
        item_id,
        status_message,
      } => {
        self.apply_playlist_snapshot(
          be,
          playlist.clone(),
          item_id.clone(),
          Some(status_message.as_str()),
        );
      }
      HistoryAction::QuickEditLyrics { .. } | HistoryAction::SongArrangement { .. } => {
        let _ = self.apply_song_history_action(be, action);
      }
    }
  }
}

impl ControlState {
  /// Resets the slide `slide_id` of the open presentation to its template (React
  /// `handleResetSlideToTemplate`, store half).
  ///
  /// # Side Effects
  /// Saves the presentation through the backend; toasts on failure.
  pub fn reset_slide_to_template(&mut self, be: &dyn Backend, slide_id: &str) {
    self.reset_slide_draft(slide_id);
    if self.library_lock.read_only {
      return;
    }
    let Some(slug) = self.active_presentation.as_ref().map(|p| p.slug.clone()) else {
      return;
    };
    let _ = self.save_presentation_slide_override(
      be,
      &slug,
      slide_id,
      &SlideOverridePatch {
        elements: ElementsPatch::Reset,
        lines: None,
      },
    );
  }

  /// Deletes the slide `slide_id` from the open presentation (React
  /// `handleDeletePresentationSlide`, store half).
  ///
  /// # Side Effects
  /// Saves the presentation sections through the backend and selects the next slide for editing.
  pub fn delete_presentation_slide(&mut self, be: &dyn Backend, slide_id: &str) {
    let flat_count = match self.active_deck.as_ref() {
      Some(deck) if deck.kind == DeckItemKind::Presentation => {
        build_flat_deck_slides(Some(deck)).len()
      }
      _ => 0,
    };
    if self.library_lock.read_only || flat_count <= 1 {
      return;
    }
    let Some(presentation) = self.active_presentation.clone() else {
      return;
    };
    let result = delete_slide_from_presentation(&presentation, slide_id);
    let saved =
      self.save_presentation_sections(be, &presentation.slug, result.presentation.sections);
    if saved.is_some()
      && let Some(id) = result.next_slide_id
    {
      self.editing_slide_id = Some(id);
    }
  }
}

impl ControlState {
  /// Runs the action a danger confirmation guards (React `onConfirm` closure, by caller).
  ///
  /// # Side Effects
  /// Calls the backend and mutates state through the action's own method.
  pub fn run_danger_action(&mut self, be: &dyn Backend, action: DangerAction) {
    match action {
      DangerAction::CloseApp => {
        self.flush_pending_autosave(be);
        let _ = be.confirm_window_close();
      }
      DangerAction::RestoreBackup { zip_path } => {
        let _ = self.restore_backup(be, &zip_path);
      }
      DangerAction::ImportTransfer { options } => {
        let _ = self.import_transfer_archive(be, &options);
      }
      DangerAction::RemoveMedia { media_id } => self.remove_media(be, &media_id),
      DangerAction::DeletePlaylist { id } => self.delete_playlist(be, &id),
      DangerAction::DeleteMessage { id } => {
        let _ = self.delete_message(be, &id);
      }
      DangerAction::ResetShortcuts => self.reset_shortcuts(be),
      DangerAction::OverrideLibraryLock => {
        let _ = self.override_library_lock(be);
      }
      DangerAction::ResetSlideToTemplate { slide_id } => {
        self.reset_slide_to_template(be, &slide_id);
      }
      DangerAction::DeletePresentationSlide { slide_id } => {
        self.delete_presentation_slide(be, &slide_id);
      }
      DangerAction::DeleteSlide { slide_id } => self.delete_slide(&slide_id),
      DangerAction::DeleteStageLayout { id } => {
        let _ = self.delete_stage_layout(be, &id);
      }
    }
  }

  /// Accepts the pending danger confirmation and runs its action (React `acceptDangerConfirm`);
  /// returns `false` when nothing was pending.
  ///
  /// # Side Effects
  /// Clears `pending_confirm` first, then runs the action.
  pub fn confirm_pending_danger(&mut self, be: &dyn Backend) -> bool {
    let Some(action) = self.accept_danger_confirm() else {
      return false;
    };
    self.run_danger_action(be, action);
    true
  }

  /// Requests a danger confirmation and runs the action at once when no prompt is needed
  /// (React `requestDangerConfirm` immediate path).
  ///
  /// # Side Effects
  /// Either sets `pending_confirm` or runs the action.
  pub fn request_danger_confirm_and_run(
    &mut self,
    be: &dyn Backend,
    request: DangerConfirmRequest,
  ) {
    if let Some(action) = self.request_danger_confirm(request) {
      self.run_danger_action(be, action);
    }
  }
}
