//! presenting_ui::state::control::stage_drag -- Moving and resizing boxes on the Stage mode canvas
//! (React `beginDrag`, `handlePointerMove`, `handlePointerUp` of `StageMode.tsx`).
//! Layer: ui  Rank: 3 (pure state; `core` geometry and types only)
//! Invariant: points and boxes are shares of the whole canvas. One gesture gives one undo entry.

use presenting_core::geometry::NormalizedRect;
use presenting_core::types::StageItem;

use super::canvas_drag::{Drag, handle_at, is_inside};
use super::stage_draft::STAGE_HISTORY_SCOPE;
use super::{CanvasGesture, CanvasSpot, ControlState, HistoryAction, StageDraft};
use crate::state::history::HistoryCommand;

fn rect_of(item: &StageItem) -> NormalizedRect {
  NormalizedRect {
    x: item.x,
    y: item.y,
    w: item.w,
    h: item.h,
  }
}

/// Names the draft a drag belongs to; Edit mode uses other words (`canvas_owner`).
fn owner_of(draft: &StageDraft) -> String {
  format!("stage {}", draft.layout.id)
}

fn snapshot(draft: &StageDraft) -> HistoryAction {
  HistoryAction::StageDraft {
    layout: Box::new(draft.layout.clone()),
    selected_id: draft.selected_id.clone(),
  }
}

impl ControlState {
  /// What lies at (`x`, `y`). A handle is hit up to `reach` (width, height) from its middle; the selected box
  /// lies above the others. A read-only library has no handles.
  #[must_use]
  pub fn stage_spot(&self, x: f64, y: f64, reach: (f64, f64)) -> CanvasSpot {
    let view = self.stage_view();
    let items = &view.layout.items;
    let selected = items
      .iter()
      .find(|item| Some(&item.id) == view.selected_id.as_ref());
    let handle = selected
      .filter(|_| !self.library_lock.read_only)
      .and_then(|item| handle_at(rect_of(item), (x, y), reach));
    if let Some(handle) = handle {
      return CanvasSpot::Handle(handle);
    }
    let is_under = |item: &&StageItem| is_inside(rect_of(item), (x, y));
    selected
      .filter(is_under)
      .or_else(|| items.iter().rev().find(is_under))
      .map_or(CanvasSpot::Empty, |item| CanvasSpot::Layer(item.id.clone()))
  }

  /// The pointer went down at (`x`, `y`): selects the box there and starts to move or resize it. Beside every
  /// box, and anywhere in a read-only library, it selects none (React: the press reaches the canvas).
  pub fn stage_press(&mut self, x: f64, y: f64, reach: (f64, f64)) {
    self.stage_release(); // the end of an earlier drag may have got lost
    self.sync_stage_draft();
    let spot = self.stage_spot(x, y, reach);
    let read_only = self.library_lock.read_only;
    let Some(draft) = self.stage_draft.as_mut() else {
      return;
    };
    let before = snapshot(draft);
    let (id, handle) = match spot {
      CanvasSpot::Layer(id) if !read_only => (Some(id), None),
      CanvasSpot::Handle(handle) => (draft.selected_id.clone(), Some(handle)),
      CanvasSpot::Layer(_) | CanvasSpot::Empty => (None, None),
    };
    draft.selected_id.clone_from(&id);
    let items = &draft.layout.items;
    let Some(item) = items.iter().find(|item| Some(&item.id) == id.as_ref()) else {
      return;
    };
    self.canvas.drag = Some(Drag {
      owner: owner_of(draft),
      element_id: item.id.clone(),
      handle,
      start: rect_of(item),
      from: (x, y),
      before,
    });
  }

  /// The pointer is at (`x`, `y`) now. `snaps` lets the box jump to lines nearby.
  pub fn stage_drag_to(&mut self, x: f64, y: f64, snaps: bool) {
    let Some(drag) = self.canvas.drag.clone() else {
      return;
    };
    let draft = self.stage_draft.as_mut();
    let Some(draft) = draft.filter(|draft| owner_of(draft) == drag.owner) else {
      self.canvas = CanvasGesture::default();
      return;
    };
    let items = &mut draft.layout.items;
    let siblings: Vec<NormalizedRect> = items
      .iter()
      .filter(|item| item.id != drag.element_id)
      .map(rect_of)
      .collect();
    let by = (x - drag.from.0, y - drag.from.1);
    let snapped = drag.place(by, &siblings, snaps, 0.0);
    self.canvas.guides = snapped.guides;
    let to = snapped.rect;
    let moved = items
      .iter_mut()
      .find(|item| item.id == drag.element_id && rect_of(item) != to);
    if let Some(item) = moved {
      (item.x, item.y, item.w, item.h) = (to.x, to.y, to.w, to.h);
      draft.dirty = true;
    }
  }

  /// The pointer was released: a box that changed its place gives one undo entry.
  pub fn stage_release(&mut self) {
    let Some(drag) = std::mem::take(&mut self.canvas).drag else {
      return;
    };
    let draft = self.stage_draft.as_mut();
    let Some(draft) = draft.filter(|draft| owner_of(draft) == drag.owner) else {
      return;
    };
    let mut items = draft.layout.items.iter();
    if !items.any(|item| item.id == drag.element_id && rect_of(item) != drag.start) {
      return;
    }
    draft.edit_count += 1;
    let label = if drag.handle.is_some() {
      "Resize stage item"
    } else {
      "Move stage item"
    };
    self.history.push(HistoryCommand {
      id: format!("stage-edit-{}-{}", self.now_ms, draft.edit_count),
      label: label.to_string(),
      scope: Some(STAGE_HISTORY_SCOPE.to_string()),
      undo: drag.before,
      redo: snapshot(draft),
    });
  }
}
