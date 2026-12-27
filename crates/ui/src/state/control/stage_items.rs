//! presenting_ui::state::control::stage_items -- align, duplicate and remove items of the Stage draft,
//! and the layout buttons (React `StageMode.tsx` `handleAlignItem`, `handleDuplicateItem`,
//! `handleDeleteItem`, `handleSaveLayout`, New, Copy, Delete Layout).
//! Layer: ui  Rank: 3 (pure state; `core` geometry and types, the draft of `stage_draft`)
//! Invariant: each item action is one undoable `stage-mode` history command; every action is a
//! no-op in a read-only library.

use presenting_core::geometry::{AlignAction, NormalizedRect, align_rect};
use presenting_core::ports::Backend;
use presenting_core::types::StageItem;

use super::stage_draft::{STAGE_HISTORY_SCOPE, base36_tail};
use super::{ControlState, DangerAction, DangerConfirmRequest, StageDraft};

impl ControlState {
  /// Align the selected item on the stage, safe area 0 (`handleAlignItem`).
  pub fn stage_align_item(&mut self, action: AlignAction) {
    self.sync_stage_draft();
    let selected = self
      .stage_draft
      .as_ref()
      .and_then(|d| d.selected_id.clone());
    let Some(selected) = selected else {
      return;
    };
    if self.library_lock.read_only {
      return;
    }
    self.commit_stage_draft("Align stage item", None, |layout| {
      for item in layout.items.iter_mut().filter(|item| item.id == selected) {
        let rect = NormalizedRect {
          x: item.x,
          y: item.y,
          w: item.w,
          h: item.h,
        };
        let aligned = align_rect(rect, action, 0.0);
        (item.x, item.y, item.w, item.h) = (aligned.x, aligned.y, aligned.w, aligned.h);
      }
    });
  }

  /// Copy an item 2 % down and right, inside the stage, and select the copy (`handleDuplicateItem`).
  pub fn stage_duplicate_item(&mut self, item_id: &str) {
    self.sync_stage_draft();
    if self.library_lock.read_only {
      return;
    }
    let source = self
      .stage_draft
      .as_ref()
      .and_then(|d| d.layout.items.iter().find(|item| item.id == item_id))
      .cloned();
    let Some(source) = source else {
      return;
    };
    let new_id = format!("{}-copy-{}", source.id, base36_tail(self.now_ms, 3));
    let copy = StageItem {
      id: new_id.clone(),
      x: (1.0 - source.w).max(0.0).min(source.x + 0.02),
      y: (1.0 - source.h).max(0.0).min(source.y + 0.02),
      ..source
    };
    self.commit_stage_draft("Duplicate stage item", Some(Some(new_id)), |layout| {
      layout.items.push(copy);
    });
  }

  /// Remove an item; the last item stays (`handleDeleteItem`). The selection moves to the first
  /// remaining item when the removed one was selected.
  pub fn stage_delete_item(&mut self, item_id: &str) {
    self.sync_stage_draft();
    let Some(draft) = self.stage_draft.as_ref() else {
      return;
    };
    if self.library_lock.read_only || draft.layout.items.len() <= 1 {
      return;
    }
    let next_selected = if draft.selected_id.as_deref() == Some(item_id) {
      draft
        .layout
        .items
        .iter()
        .find(|item| item.id != item_id)
        .map(|item| item.id.clone())
    } else {
      draft.selected_id.clone()
    };
    self.commit_stage_draft("Remove stage item", Some(next_selected), |layout| {
      layout.items.retain(|item| item.id != item_id);
    });
  }

  /// Save the draft (`handleSaveLayout`). React's store update replaces the source layout, so the
  /// draft is loaded again from what was saved: clean, first item selected, history cleared.
  /// `false` when read-only, without a draft or when the save failed (the draft stays).
  ///
  /// # Side Effects
  /// Calls `saveStageLayout`; updates the layouts, the live stage output and the status line.
  pub fn stage_save_layout(&mut self, be: &dyn Backend) -> bool {
    self.sync_stage_draft();
    if self.library_lock.read_only {
      return false;
    }
    let Some(layout) = self.stage_draft.as_ref().map(|d| d.layout.clone()) else {
      return false;
    };
    let Some(saved) = self.save_stage_layout(be, &layout) else {
      return false;
    };
    self.stage_draft = Some(StageDraft::load(&saved));
    self.history.clear_scope(STAGE_HISTORY_SCOPE);
    true
  }

  /// The `+ New` button: a layout named `Custom Stage`. Read-only: nothing.
  pub fn stage_new_layout(&mut self, be: &dyn Backend) {
    if !self.library_lock.read_only {
      let _ = self.create_stage_layout(be, None);
    }
  }

  /// The `Copy` button: duplicate the layout of the draft. Read-only: nothing.
  pub fn stage_copy_layout(&mut self, be: &dyn Backend) {
    if self.library_lock.read_only {
      return;
    }
    let id = self.stage_view().layout.id;
    let _ = self.duplicate_stage_layout(be, &id);
  }

  /// The `Delete Layout` button: ask first (React's texts), then delete the draft's layout. Nothing
  /// when read-only or only one layout is left.
  pub fn stage_request_delete_layout(&mut self, be: &dyn Backend) {
    if self.library_lock.read_only || self.stage_layouts.len() <= 1 {
      return;
    }
    let draft = self.stage_view();
    let request = DangerConfirmRequest {
      title: "Delete Stage Layout".to_string(),
      description: format!(
        "Do you really want to permanently delete \"{}\"?",
        draft.layout.name
      ),
      detail: Some("This removes the layout file from stagelayouts/.".to_string()),
      confirm_label: "Delete Layout".to_string(),
      cancel_label: None,
      always_prompt: false,
      action: DangerAction::DeleteStageLayout {
        id: draft.layout.id,
      },
    };
    self.request_danger_confirm_and_run(be, request);
  }
}
