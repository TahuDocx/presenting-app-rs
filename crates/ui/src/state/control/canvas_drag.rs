//! presenting_ui::state::control::canvas_drag -- Moving and resizing layers on the Edit mode canvas
//! (React `startDrag`, `handlePointerMove`, `endDrag` of `EditMode.tsx` and `SlideEditor.tsx`).
//! Layer: ui  Rank: 3 (pure state; `core` geometry and types only)
//! Invariant: points are shares of the whole stage picture; layers live in its title-safe part. One
//! gesture gives one undo entry.

use presenting_core::geometry::{
  NormalizedRect, ResizeHandle, SnapGuide, SnapMode, SnapOptions, SnapResult,
  compute_safe_area_rect, move_rect, resize_rect, snap_rect,
};
use presenting_core::types::LayoutElement;
use presenting_core::workspace::EditModeTarget;

use super::{ControlState, EDIT_HISTORY_SCOPE, HistoryAction, SLIDE_HISTORY_SCOPE};
use crate::state::history::HistoryCommand;

/// Title-safe share for snapping while the guide is shown but the setting is 0 (React's `5`).
pub const SAFE_AREA_REFERENCE_PCT: f64 = 5.0;

/// The 8 handles, the one drawn on top last (React `RESIZE_HANDLES`).
const HANDLES: [ResizeHandle; 8] = [
  ResizeHandle::Nw,
  ResizeHandle::N,
  ResizeHandle::Ne,
  ResizeHandle::E,
  ResizeHandle::Se,
  ResizeHandle::S,
  ResizeHandle::Sw,
  ResizeHandle::W,
];

/// A layer as the canvas shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct CanvasLayer {
  /// The layer itself.
  pub element: LayoutElement,
  /// Its place as a share of the whole picture.
  pub rect: NormalizedRect,
  /// It is the selected layer.
  pub is_selected: bool,
  /// It shows the 8 handles.
  pub has_handles: bool,
}

/// What lies under a point of the canvas.
#[derive(Debug, Clone, PartialEq)]
pub enum CanvasSpot {
  /// No layer.
  Empty,
  /// The layer with this id.
  Layer(String),
  /// A handle of the selected layer.
  Handle(ResizeHandle),
}

/// A running drag of a layer, or of a box on the Stage mode canvas.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Drag {
  /// The draft the drag began in, see `canvas_owner`.
  pub(super) owner: String,
  pub(super) element_id: String,
  /// `None` moves the layer.
  pub(super) handle: Option<ResizeHandle>,
  pub(super) start: NormalizedRect,
  /// Where the pointer went down.
  pub(super) from: (f64, f64),
  /// Puts back what was there before.
  pub(super) before: HistoryAction,
}

impl Drag {
  /// The place after the pointer went (`dx`, `dy`), snapped to lines of the canvas and of `siblings`.
  pub(super) fn place(
    &self,
    (dx, dy): (f64, f64),
    siblings: &[NormalizedRect],
    snaps: bool,
    safe_area_pct: f64,
  ) -> SnapResult {
    let wanted = match self.handle {
      Some(handle) => resize_rect(self.start, handle, dx, dy),
      None => move_rect(self.start, dx, dy),
    };
    let mode = if self.handle.is_some() {
      SnapMode::Resize
    } else {
      SnapMode::Move
    };
    let options = SnapOptions {
      safe_area_pct: Some(safe_area_pct),
      enabled: Some(snaps),
      mode: Some(mode),
      handle: self.handle,
      threshold: None,
    };
    snap_rect(wanted, siblings, options)
  }
}

/// The running drag and the lines it snaps to; Edit mode and Stage mode share it, only one is open.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CanvasGesture {
  pub(super) drag: Option<Drag>,
  /// Snap lines to draw, as shares of the title-safe part (Stage mode: of the whole canvas).
  pub guides: Vec<SnapGuide>,
}

fn rect_of(element: &LayoutElement) -> NormalizedRect {
  NormalizedRect {
    x: element.x,
    y: element.y,
    w: element.w,
    h: element.h,
  }
}

/// Middle of a handle on the edge of `rect`.
fn handle_place(handle: ResizeHandle, rect: NormalizedRect) -> (f64, f64) {
  use ResizeHandle::{E, N, Ne, Nw, S, Se, Sw, W};
  let x = match handle {
    Nw | W | Sw => 0.0,
    N | S => 0.5,
    Ne | E | Se => 1.0,
  };
  let y = match handle {
    Nw | N | Ne => 0.0,
    W | E => 0.5,
    Sw | S | Se => 1.0,
  };
  (rect.x + x * rect.w, rect.y + y * rect.h)
}

/// The handle of a box at `rect` that lies up to `reach` (width, height) from (`x`, `y`).
pub(super) fn handle_at(
  rect: NormalizedRect,
  (x, y): (f64, f64),
  reach: (f64, f64),
) -> Option<ResizeHandle> {
  HANDLES.into_iter().rev().find(|handle| {
    let (at_x, at_y) = handle_place(*handle, rect);
    (x - at_x).abs() <= reach.0 && (y - at_y).abs() <= reach.1
  })
}

/// (`x`, `y`) lies in `rect` or on its edge.
pub(super) fn is_inside(rect: NormalizedRect, (x, y): (f64, f64)) -> bool {
  (rect.x..=rect.x + rect.w).contains(&x) && (rect.y..=rect.y + rect.h).contains(&y)
}

impl ControlState {
  /// The layers on the canvas of the open editor, lowest first; hidden ones are left out.
  #[must_use]
  pub fn canvas_layers(&self) -> Vec<CanvasLayer> {
    let inset = compute_safe_area_rect(self.settings.machine.safe_area_pct);
    let (elements, selected) = self.canvas_elements();
    let mut layers: Vec<CanvasLayer> = elements
      .iter()
      .filter(|el| el.hidden != Some(true))
      .map(|el| {
        let is_selected = Some(el.id.as_str()) == selected;
        CanvasLayer {
          rect: NormalizedRect {
            x: inset.x + el.x * inset.w,
            y: inset.y + el.y * inset.h,
            w: el.w * inset.w,
            h: el.h * inset.h,
          },
          is_selected,
          has_handles: is_selected && self.canvas_may_move(el),
          element: el.clone(),
        }
      })
      .collect();
    layers.sort_by(|a, b| a.element.z.total_cmp(&b.element.z));
    layers
  }

  /// Layers and selected id of the open editor's draft.
  fn canvas_elements(&self) -> (&[LayoutElement], Option<&str>) {
    match self.edit_mode_target {
      EditModeTarget::Slide => (
        &self.slide_draft.snapshot.elements,
        self.slide_draft.selected_id.as_deref(),
      ),
      EditModeTarget::Template => (
        &self.template_draft.template.elements,
        self.template_draft.selected_id.as_deref(),
      ),
    }
  }

  /// React's Template editor also moves layers of a read-only library: only saving is refused.
  fn canvas_may_move(&self, element: &LayoutElement) -> bool {
    let is_slide = self.edit_mode_target == EditModeTarget::Slide;
    element.locked != Some(true) && !(is_slide && self.library_lock.read_only)
  }

  /// Names the open draft; `None` while no slide or template is loaded.
  fn canvas_owner(&self) -> Option<String> {
    match self.edit_mode_target {
      EditModeTarget::Slide => self
        .slide_draft
        .key
        .as_ref()
        .map(|key| format!("slide {key}")),
      EditModeTarget::Template => {
        let source = self.template_draft.source.as_ref()?;
        Some(format!("template {}", source.id))
      }
    }
  }

  /// The open draft as a history step that selects `selected_id`.
  fn canvas_snapshot(&self, selected_id: Option<String>) -> HistoryAction {
    match self.edit_mode_target {
      EditModeTarget::Slide => HistoryAction::SlideDraft {
        snapshot: Box::new(self.slide_draft.snapshot.clone()),
        selected_id,
      },
      EditModeTarget::Template => HistoryAction::TemplateDraft {
        template: Box::new(self.template_draft.template.clone()),
        selected_id,
      },
    }
  }

  /// What lies at (`x`, `y`). A handle is hit up to `reach` (width, height) from its middle; the selected
  /// layer lies above the others.
  #[must_use]
  pub fn canvas_spot(&self, x: f64, y: f64, reach: (f64, f64)) -> CanvasSpot {
    let layers = self.canvas_layers();
    let selected = layers.iter().find(|layer| layer.is_selected);
    let handle = selected
      .filter(|layer| layer.has_handles)
      .and_then(|layer| handle_at(layer.rect, (x, y), reach));
    if let Some(handle) = handle {
      return CanvasSpot::Handle(handle);
    }
    let is_under = |layer: &&CanvasLayer| is_inside(layer.rect, (x, y));
    selected
      .filter(is_under)
      .or_else(|| layers.iter().rev().find(is_under))
      .map_or(CanvasSpot::Empty, |layer| {
        CanvasSpot::Layer(layer.element.id.clone())
      })
  }

  /// The pointer went down at (`x`, `y`): selects the layer there and starts to move or resize it. A locked
  /// layer, or a slide of a read-only library, is only selected. Beside every layer the Slide editor selects
  /// none; the Template editor keeps its selection.
  pub fn canvas_press(&mut self, x: f64, y: f64, reach: (f64, f64)) {
    self.canvas_release(); // the end of an earlier drag may have got lost
    let (_, selected) = self.canvas_elements();
    let selected = selected.map(str::to_string);
    let (id, handle) = match self.canvas_spot(x, y, reach) {
      CanvasSpot::Layer(id) => (Some(id), None),
      CanvasSpot::Handle(handle) => (selected.clone(), Some(handle)),
      CanvasSpot::Empty => (None, None),
    };
    match (self.edit_mode_target, &id) {
      (EditModeTarget::Slide, _) => self.select_slide_layer(id.as_deref()),
      (EditModeTarget::Template, Some(id)) => self.select_template_layer(id),
      (EditModeTarget::Template, None) => {}
    }
    let Some((element_id, owner)) = id.zip(self.canvas_owner()) else {
      return;
    };
    let (elements, _) = self.canvas_elements();
    let Some(element) = elements.iter().find(|el| el.id == element_id) else {
      return;
    };
    if !self.canvas_may_move(element) {
      return;
    }
    self.canvas.drag = Some(Drag {
      owner,
      start: rect_of(element),
      element_id,
      handle,
      from: (x, y),
      before: self.canvas_snapshot(selected),
    });
  }

  /// The pointer is at (`x`, `y`) now. `snaps` lets the layer jump to lines nearby; `shows_safe_area` is the
  /// Safe Area button.
  pub fn canvas_drag_to(&mut self, x: f64, y: f64, snaps: bool, shows_safe_area: bool) {
    let Some(drag) = self.canvas.drag.clone() else {
      return;
    };
    if self.canvas_owner().as_ref() != Some(&drag.owner) {
      self.canvas = CanvasGesture::default();
      return;
    }
    let safe_area_pct = self.settings.machine.safe_area_pct;
    let inset = compute_safe_area_rect(safe_area_pct);
    let by = ((x - drag.from.0) / inset.w, (y - drag.from.1) / inset.h);
    let is_slide = self.edit_mode_target == EditModeTarget::Slide;
    let (elements, _) = self.canvas_elements();
    let siblings: Vec<NormalizedRect> = elements
      .iter()
      .filter(|el| el.id != drag.element_id && !(is_slide && el.hidden == Some(true)))
      .map(rect_of)
      .collect();
    let shows_reference = shows_safe_area && !is_slide && safe_area_pct <= 0.0;
    let snap_pct = if shows_reference {
      SAFE_AREA_REFERENCE_PCT
    } else {
      safe_area_pct
    };
    let snapped = drag.place(by, &siblings, snaps, snap_pct);
    self.canvas.guides = snapped.guides;

    let elements = match self.edit_mode_target {
      EditModeTarget::Slide => &mut self.slide_draft.snapshot.elements,
      EditModeTarget::Template => &mut self.template_draft.template.elements,
    };
    let moved = elements
      .iter_mut()
      .find(|el| el.id == drag.element_id && rect_of(el) != snapped.rect);
    let Some(element) = moved else {
      return;
    };
    element.x = snapped.rect.x;
    element.y = snapped.rect.y;
    element.w = snapped.rect.w;
    element.h = snapped.rect.h;
    if is_slide {
      self.slide_draft.snapshot.has_override = true;
      self.slide_draft.is_dirty = true;
    } else {
      self.template_draft.is_dirty = true;
    }
  }

  /// The pointer was released: a layer that changed its place gives one undo entry.
  pub fn canvas_release(&mut self) {
    let Some(drag) = std::mem::take(&mut self.canvas).drag else {
      return;
    };
    let (elements, _) = self.canvas_elements();
    let has_moved = elements
      .iter()
      .any(|el| el.id == drag.element_id && rect_of(el) != drag.start);
    if !has_moved || self.canvas_owner().as_ref() != Some(&drag.owner) {
      return;
    }
    let is_resize = drag.handle.is_some();
    let (label, scope) = match self.edit_mode_target {
      EditModeTarget::Slide if is_resize => ("Resize slide layer", SLIDE_HISTORY_SCOPE),
      EditModeTarget::Slide => ("Move slide layer", SLIDE_HISTORY_SCOPE),
      EditModeTarget::Template if is_resize => ("Resize layer", EDIT_HISTORY_SCOPE),
      EditModeTarget::Template => ("Move layer", EDIT_HISTORY_SCOPE),
    };
    let redo = self.canvas_snapshot(Some(drag.element_id));
    self.history.push(HistoryCommand {
      id: format!("canvas-{}-{}", self.now_ms, self.history.past.len()),
      label: label.to_string(),
      scope: Some(scope.to_string()),
      undo: drag.before,
      redo,
    });
  }
}
