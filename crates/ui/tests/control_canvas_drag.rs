//! Moving and resizing layers on the Edit mode canvas: hit test, snapping, undo and the guards.
//! Rectangles and guides come from React's `render/geometry.ts`, run with node on 2026-12-28.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use presenting_core::content::Presentation;
use presenting_core::geometry::{GuideOrientation, ResizeHandle, SnapGuideKind};
use presenting_core::presentations::presentation_to_deck_item;
use presenting_core::types::{LayoutElement, LayoutElementType};
use presenting_core::workspace::{EditModeTarget, StudioMode};
use presenting_ui::state::control::{CanvasSpot, ControlState};
use serde_json::json;

const REACH: (f64, f64) = (0.01, 0.01);

/// The Template editor on "Default Center" with a title-safe area of 5 %.
fn template_editor() -> ControlState {
  let mut ctl = ControlState::new();
  ctl.mode = StudioMode::Edit;
  ctl.edit_mode_target = EditModeTarget::Template;
  ctl.settings.machine.safe_area_pct = 5.0;
  ctl.sync_edit_drafts();
  ctl
}

/// The Slide editor on a slide without own layers.
fn slide_editor() -> ControlState {
  let mut ctl = template_editor();
  let presentation: Presentation = serde_json::from_value(json!({
    "schemaVersion": 1, "slug": "welcome", "title": "Welcome", "tags": [], "collections": [],
    "sections": [{"id": "s", "label": "Main", "type": "other",
      "slides": [{"id": "p1", "lines": ["Hello"]}]}],
    "createdAt": "2026-12-20T00:00:00.000Z", "updatedAt": "2026-12-20T00:00:00.000Z"
  }))
  .unwrap();
  ctl.active_deck = Some(presentation_to_deck_item(&presentation));
  ctl.active_presentation = Some(presentation);
  ctl.edit_mode_target = EditModeTarget::Slide;
  ctl.sync_edit_drafts();
  ctl
}

/// A share of the title-safe part as a share of the whole picture.
fn at(share: f64) -> f64 {
  0.05 + share * 0.9
}

fn place(element: &LayoutElement) -> [f64; 4] {
  [element.x, element.y, element.w, element.h]
}

fn layer<'a>(ctl: &'a ControlState, id: &str) -> &'a LayoutElement {
  let elements = match ctl.edit_mode_target {
    EditModeTarget::Slide => &ctl.slide_draft.snapshot.elements,
    EditModeTarget::Template => &ctl.template_draft.template.elements,
  };
  elements.iter().find(|el| el.id == id).unwrap()
}

/// Press at one place and go to another; both are shares of the title-safe part.
fn drag(ctl: &mut ControlState, from: (f64, f64), to: (f64, f64), snaps: bool) {
  ctl.canvas_press(at(from.0), at(from.1), REACH);
  // On the way it is somewhere else: only the last place counts.
  ctl.canvas_drag_to(at(0.6), at(0.9), snaps, false);
  ctl.canvas_drag_to(at(to.0), at(to.1), snaps, false);
}

#[test]
fn canvas_layers_lie_in_the_title_safe_part() {
  for ctl in [template_editor(), slide_editor()] {
    let layers = ctl.canvas_layers();
    assert_eq!(layers.len(), 1);
    let rect = layers[0].rect;
    for (is, want) in [
      (rect.x, 0.122),
      (rect.y, 0.176),
      (rect.w, 0.756),
      (rect.h, 0.648),
    ] {
      assert!((is - want).abs() < 1e-9, "{is} is not {want}");
    }
    assert!(layers[0].is_selected && layers[0].has_handles);
  }
}

#[test]
fn canvas_spot_finds_handles_then_the_selected_layer_then_the_top_one() {
  let mut ctl = template_editor();
  let content = CanvasSpot::Layer("el-content".to_string());
  assert_eq!(ctl.canvas_spot(at(0.5), at(0.3), REACH), content);
  assert_eq!(ctl.canvas_spot(at(0.02), at(0.5), REACH), CanvasSpot::Empty);
  for (x, y, handle) in [
    (0.08, 0.14, ResizeHandle::Nw),
    (0.5, 0.14, ResizeHandle::N),
    (0.92, 0.5, ResizeHandle::E),
    (0.925, 0.865, ResizeHandle::Se),
  ] {
    let spot = ctl.canvas_spot(at(x), at(y), REACH);
    assert_eq!(spot, CanvasSpot::Handle(handle));
  }
  // The shape lies below the text but is selected, so it is hit first; without the selection the text is.
  ctl.template_add_element(LayoutElementType::Shape);
  ctl.template_draft.template.elements[0].z = 9.0;
  let shape = ctl.template_draft.selected_id.clone().unwrap();
  let spot = ctl.canvas_spot(at(0.5), at(0.3), REACH);
  assert_eq!(spot, CanvasSpot::Layer(shape));
  ctl.template_draft.selected_id = None;
  assert_eq!(ctl.canvas_spot(at(0.5), at(0.3), REACH), content);
}

#[test]
fn canvas_drag_moves_and_snaps_in_one_undo_step() {
  let mut ctl = template_editor();
  ctl.template_add_element(LayoutElementType::Text);
  let heading = ctl.template_draft.selected_id.clone().unwrap();
  ctl.select_template_layer("el-content");
  let steps = ctl.history.past.len();

  drag(&mut ctl, (0.3, 0.1), (0.4, 0.3), true);
  assert_eq!(place(layer(&ctl, &heading)), [0.25, 0.28, 0.7, 0.12]);
  let guide = ctl.canvas.guides[0];
  assert_eq!(ctl.canvas.guides.len(), 1);
  assert_eq!(
    (guide.orientation, guide.position, guide.kind),
    (GuideOrientation::Vertical, 0.25, SnapGuideKind::Quarter)
  );
  assert_eq!(ctl.history.past.len(), steps, "not before the release");
  ctl.canvas_release();
  assert!(ctl.canvas.guides.is_empty() && ctl.template_draft.is_dirty);
  assert_eq!(ctl.history.past.len(), steps + 1);
  assert_eq!(ctl.history.past.last().unwrap().label, "Move layer");

  // Undo brings back the place and the layer that was selected before.
  let undo = ctl.history.past.last().unwrap().undo.clone();
  let presenting_ui::state::control::HistoryAction::TemplateDraft {
    template,
    selected_id,
  } = undo
  else {
    panic!("{undo:?}");
  };
  ctl.apply_template_history(&template, selected_id.as_deref());
  assert_eq!(place(layer(&ctl, &heading)), [0.15, 0.08, 0.7, 0.12]);
  assert_eq!(
    ctl.template_draft.selected_id.as_deref(),
    Some("el-content")
  );
}

#[test]
fn canvas_drag_resizes_from_a_handle() {
  let mut ctl = template_editor();
  drag(&mut ctl, (0.92, 0.86), (0.82, 0.76), true);
  assert_eq!(place(layer(&ctl, "el-content")), [0.08, 0.14, 0.74, 0.61]);
  ctl.canvas_release();
  assert_eq!(ctl.history.past.last().unwrap().label, "Resize layer");

  let mut ctl = template_editor();
  drag(&mut ctl, (0.08, 0.14), (0.24, 0.24), true);
  assert_eq!(place(layer(&ctl, "el-content")), [0.25, 0.25, 0.67, 0.61]);
  assert_eq!(ctl.canvas.guides.len(), 2);
}

#[test]
fn canvas_drag_snaps_to_the_safe_area_only_when_there_is_one() {
  let pull = |ctl: &mut ControlState, shows: bool| {
    let inset = ctl.settings.machine.safe_area_pct / 100.0;
    let at = |share: f64| inset + share * (1.0 - 2.0 * inset);
    ctl.canvas_press(at(0.08), at(0.5), REACH);
    ctl.canvas_drag_to(at(0.045), at(0.5), true, shows);
    ctl.canvas_release();
    place(layer(ctl, "el-content"))
  };
  let mut ctl = template_editor();
  assert_eq!(pull(&mut ctl, false), [0.05, 0.14, 0.87, 0.72]);
  let mut ctl = template_editor();
  ctl.settings.machine.safe_area_pct = 0.0;
  assert_eq!(pull(&mut ctl, false), [0.045, 0.14, 0.875, 0.72]);
  // Shown at 0 %, the guide stands at 5 % and the layer snaps to it.
  let mut ctl = template_editor();
  ctl.settings.machine.safe_area_pct = 0.0;
  assert_eq!(pull(&mut ctl, true), [0.05, 0.14, 0.87, 0.72]);
}

#[test]
fn canvas_drag_without_snapping_or_without_a_move() {
  let mut ctl = template_editor();
  ctl.template_add_element(LayoutElementType::Text);
  let steps = ctl.history.past.len();
  ctl.template_draft.is_dirty = false;
  // A click, also with a small shake that snaps back, changes nothing.
  ctl.select_template_layer("el-content");
  ctl.canvas_press(at(0.5), at(0.3), REACH);
  ctl.canvas_release();
  ctl.canvas_press(at(0.5), at(0.3), REACH);
  ctl.canvas_drag_to(at(0.51), at(0.31), true, false);
  ctl.canvas_release();
  assert_eq!(place(layer(&ctl, "el-content")), [0.08, 0.14, 0.84, 0.72]);
  assert_eq!(ctl.history.past.len(), steps);
  assert!(!ctl.template_draft.is_dirty);
  // Without a press nothing moves; beside every layer the selection stays.
  ctl.canvas_drag_to(at(0.9), at(0.9), true, false);
  ctl.canvas_press(at(0.02), at(0.5), REACH);
  ctl.canvas_drag_to(at(0.9), at(0.9), true, false);
  assert_eq!(place(layer(&ctl, "el-content")), [0.08, 0.14, 0.84, 0.72]);
  assert_eq!(
    ctl.template_draft.selected_id.as_deref(),
    Some("el-content")
  );

  drag(&mut ctl, (0.3, 0.5), (0.31, 0.51), false);
  assert_eq!(place(layer(&ctl, "el-content")), [0.09, 0.15, 0.84, 0.72]);
  assert!(ctl.canvas.guides.is_empty());
}

#[test]
fn canvas_drag_ends_when_another_template_opens() {
  let mut ctl = template_editor();
  let mut other = ctl.templates[0].clone();
  other.id = "other".to_string();
  ctl.templates.push(other);
  ctl.canvas_press(at(0.5), at(0.3), REACH);
  ctl.set_editing_template_id("other");
  ctl.sync_edit_drafts();
  ctl.canvas_drag_to(at(0.7), at(0.7), false, false);
  ctl.canvas_release();
  assert_eq!(place(layer(&ctl, "el-content")), [0.08, 0.14, 0.84, 0.72]);
  assert!(!ctl.history.can_undo());
}

#[test]
fn canvas_drag_on_a_slide_makes_an_override() {
  let mut ctl = slide_editor();
  let id = ctl.slide_draft.selected_id.clone().unwrap();
  assert!(!ctl.slide_draft.snapshot.has_override);
  drag(&mut ctl, (0.3, 0.5), (0.31, 0.51), false);
  ctl.canvas_release();
  assert_eq!(place(layer(&ctl, &id)), [0.09, 0.15, 0.84, 0.72]);
  assert!(ctl.slide_draft.snapshot.has_override && ctl.slide_draft.is_dirty);
  assert_eq!(ctl.history.past.last().unwrap().label, "Move slide layer");
  // Beside every layer: none is selected.
  ctl.canvas_press(at(0.01), at(0.01), REACH);
  assert_eq!(ctl.slide_draft.selected_id, None);
}

#[test]
fn canvas_drag_leaves_locked_layers_and_read_only_slides() {
  let mut ctl = slide_editor();
  let id = ctl.slide_draft.selected_id.clone().unwrap();
  ctl.slide_toggle_lock(&id);
  assert!(!ctl.canvas_layers()[0].has_handles);
  let steps = ctl.history.past.len();
  ctl.select_slide_layer(None);
  drag(&mut ctl, (0.3, 0.5), (0.4, 0.6), false);
  ctl.canvas_release();
  assert_eq!(ctl.slide_draft.selected_id.as_deref(), Some(id.as_str()));
  assert_eq!(place(layer(&ctl, &id)), [0.08, 0.14, 0.84, 0.72]);
  assert_eq!(ctl.history.past.len(), steps);

  let mut ctl = slide_editor();
  ctl.library_lock.read_only = true;
  assert!(!ctl.canvas_layers()[0].has_handles);
  drag(&mut ctl, (0.3, 0.5), (0.4, 0.6), false);
  assert_eq!(place(layer(&ctl, &id)), [0.08, 0.14, 0.84, 0.72]);
  // A hidden layer is not there.
  ctl.slide_draft.snapshot.elements[0].hidden = Some(true);
  assert!(ctl.canvas_layers().is_empty());
  assert_eq!(ctl.canvas_spot(at(0.5), at(0.5), REACH), CanvasSpot::Empty);
}
