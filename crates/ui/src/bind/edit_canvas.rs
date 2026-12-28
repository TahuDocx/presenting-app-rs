//! ui::bind::edit_canvas -- Canvas of the Edit mode: layer boxes, dragging, snap lines and the title-safe guide
//! (React canvas overlay of `EditMode.tsx` and `SlideEditor.tsx`).
//! Layer: ui  Rank: 4 (see `ui::bind`)
//! Invariant: both editors use this canvas; places are shares of the whole stage picture.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

use presenting_core::geometry::{
  GuideOrientation, ResizeHandle, SnapGuide, SnapGuideKind, compute_safe_area_rect,
};
use presenting_core::types::LayoutElementType;
use presenting_core::workspace::{EditModeTarget, StudioMode};
use slint::{ComponentHandle, Timer};

use super::edit_mode::layers_top_first;
use super::service::row_number;
use super::{Studio, sync_rows};
use crate::state::control::{CanvasLayer, CanvasSpot, ControlState, SAFE_AREA_REFERENCE_PCT};
use crate::{ControlWindow, EditBoxData, EditBridge, EditGuideData, EditSpot};

/// A window that draws nothing for this long does not hold up a drag.
const PATIENCE: Duration = Duration::from_millis(100);

/// Where the pointer is during a drag.
#[derive(Debug, Clone, Copy)]
pub(super) struct Place {
  pub(super) x: f64,
  pub(super) y: f64,
  pub(super) snaps: bool,
  pub(super) shows_safe_area: bool, // Edit mode only
}

/// Lets the window draw between two moves. A fast mouse reports more places than the window can draw, and
/// Windows draws only when no input waits: with every place handled, a drag showed 11 pictures a second.
#[derive(Default)]
pub(super) struct CanvasPace {
  /// The newest place, not handled yet.
  newest: RefCell<Option<Place>>,
  /// When the picture changed that the window has not drawn yet.
  sent: Cell<Option<Instant>>,
}

impl Studio {
  /// The pointer moved during a drag in Edit mode or Stage mode. While the window has a picture to draw,
  /// the place waits.
  pub(super) fn canvas_moved(&self, place: Place) {
    self.canvas_pace.newest.replace(Some(place));
    let sent = self.canvas_pace.sent.get();
    if sent.is_none_or(|at| at.elapsed() > PATIENCE) {
      self.canvas_catch_up();
    }
  }

  /// Handle the newest place now, also before a release.
  pub(super) fn canvas_catch_up(&self) {
    let Some(to) = self.canvas_pace.newest.take() else {
      return;
    };
    let is_new = self.dispatch_edit(|state| {
      if state.mode == StudioMode::Stage {
        state.stage_drag_to(to.x, to.y, to.snaps);
      } else {
        state.canvas_drag_to(to.x, to.y, to.snaps, to.shows_safe_area);
      }
    });
    self.canvas_pace.sent.set(is_new.then(Instant::now));
  }

  /// The window draws the canvas now: the place that waited is next, but not while it draws.
  pub(super) fn canvas_drawn(&self) {
    self.canvas_pace.sent.set(None);
    if self.canvas_pace.newest.borrow().is_some() {
      let me = self.me.clone();
      Timer::single_shot(Duration::ZERO, move || {
        if let Some(studio) = me.upgrade() {
          studio.canvas_catch_up();
        }
      });
    }
  }
}

/// Pointer shape over a handle.
pub(super) fn handle_shape(handle: ResizeHandle) -> &'static str {
  match handle {
    ResizeHandle::Nw | ResizeHandle::Se => "nwse",
    ResizeHandle::Ne | ResizeHandle::Sw => "nesw",
    ResizeHandle::N | ResizeHandle::S => "ns",
    ResizeHandle::E | ResizeHandle::W => "ew",
  }
}

/// What the pointer is over: box, row of the layer list and pointer shape.
fn spot(state: &ControlState, x: f32, y: f32, reach: (f32, f32)) -> EditSpot {
  let reach = (f64::from(reach.0), f64::from(reach.1));
  let layers = state.canvas_layers();
  let (at, shape) = match state.canvas_spot(f64::from(x), f64::from(y), reach) {
    CanvasSpot::Empty => (None, ""),
    CanvasSpot::Layer(id) => {
      let at = layers.iter().position(|layer| layer.element.id == id);
      let is_locked = at.is_some_and(|at| layers[at].element.locked == Some(true));
      (at, if is_locked { "locked" } else { "move" })
    }
    CanvasSpot::Handle(handle) => (
      layers.iter().position(|layer| layer.is_selected),
      handle_shape(handle),
    ),
  };
  let in_list = at.and_then(|at| {
    let id = &layers[at].element.id;
    layers_top_first(state).iter().position(|el| el.id == *id)
  });
  EditSpot {
    row: row_or_none(at),
    layer_row: row_or_none(in_list),
    shape: shape.into(),
  }
}

pub(super) fn row_or_none(at: Option<usize>) -> i32 {
  at.map_or(-1, |at| row_number(Some(at)))
}

/// React `formatSnapGuideLabel`.
fn guide_label(guide: &SnapGuide) -> String {
  match guide.kind {
    SnapGuideKind::Center => "CENTER".to_string(),
    SnapGuideKind::Quarter => format!("{}%", (guide.position * 100.0).round()),
    SnapGuideKind::Edge if guide.position == 0.0 => "EDGE 0%".to_string(),
    SnapGuideKind::Edge => "EDGE 100%".to_string(),
    SnapGuideKind::SafeArea => "SAFE".to_string(),
    SnapGuideKind::Element => "ALIGN".to_string(),
  }
}

fn box_row(layer: &CanvasLayer) -> EditBoxData {
  let el = &layer.element;
  let has_file = el.src.as_deref().is_some_and(|src| !src.is_empty());
  EditBoxData {
    x: layer.rect.x as f32,
    y: layer.rect.y as f32,
    w: layer.rect.w as f32,
    h: layer.rect.h as f32,
    selected: layer.is_selected,
    handles: layer.has_handles,
    locked: el.locked == Some(true),
    hint: match el.element_type {
      LayoutElementType::Image if !has_file => "Pick image in Inspector",
      LayoutElementType::Media if !has_file => "Pick media in Inspector",
      _ => "",
    }
    .into(),
  }
}

/// Connect the pointer.
pub(super) fn wire(window: &ControlWindow, studio: &Rc<Studio>) {
  let bridge = window.global::<EditBridge>();
  let st = Rc::clone(studio);
  // The last argument only makes Slint ask again when it changes.
  bridge.on_canvas_spot(move |x, y, reach_x, reach_y, _revision| {
    let state = st.state.try_borrow();
    state.map_or_else(
      |_| EditSpot::default(),
      |state| spot(&state, x, y, (reach_x, reach_y)),
    )
  });
  let st = Rc::clone(studio);
  let weak = window.as_weak();
  bridge.on_canvas_pressed(move |x, y, reach_x, reach_y| {
    if let Some(window) = weak.upgrade() {
      window.invoke_focus_keys(); // so that Ctrl+Z undoes the drag
    }
    let reach = (f64::from(reach_x), f64::from(reach_y));
    st.dispatch(move |state, _| state.canvas_press(f64::from(x), f64::from(y), reach));
  });
  let st = Rc::clone(studio);
  bridge.on_canvas_dragged(move |x, y, snaps, shows_safe_area| {
    st.canvas_moved(Place {
      x: f64::from(x),
      y: f64::from(y),
      snaps,
      shows_safe_area,
    });
  });
  let st = Rc::clone(studio);
  bridge.on_canvas_released(move || {
    st.canvas_catch_up();
    st.dispatch(|state, _| state.canvas_release());
  });
}

/// Copy boxes, snap lines and the title-safe guide to the canvas.
pub(super) fn refresh(window: &ControlWindow, state: &ControlState) {
  let bridge = window.global::<EditBridge>();
  let boxes = state.canvas_layers().iter().map(box_row).collect();
  if let Some(model) = sync_rows(&bridge.get_canvas_boxes(), boxes) {
    bridge.set_canvas_boxes(model);
  }

  let pct = state.settings.machine.safe_area_pct;
  let inset = compute_safe_area_rect(pct);
  let guides = state.canvas.guides.iter().map(|guide| {
    let vertical = guide.orientation == GuideOrientation::Vertical;
    let (from, size) = if vertical {
      (inset.x, inset.w)
    } else {
      (inset.y, inset.h)
    };
    EditGuideData {
      vertical,
      at: (from + guide.position * size) as f32,
      label: guide_label(guide).into(),
    }
  });
  if let Some(model) = sync_rows(&bridge.get_canvas_guides(), guides.collect()) {
    bridge.set_canvas_guides(model);
  }
  bridge.set_canvas_inset(inset.x as f32);

  let (shown, label) = if state.edit_mode_target == EditModeTarget::Slide {
    (pct, format!("Title Safe ({pct}%)"))
  } else if pct > 0.0 {
    (pct, format!("Title Safe {pct}%"))
  } else {
    let label = format!("Title Safe {SAFE_AREA_REFERENCE_PCT}% ref (0% active)");
    (SAFE_AREA_REFERENCE_PCT, label)
  };
  bridge.set_safe_guide_pct(shown as f32);
  bridge.set_safe_guide_label(label.into());
}
