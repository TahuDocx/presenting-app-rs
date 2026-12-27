//! The Edit mode shell and the Slide editor on `ControlState`: layers, filmstrip, toolbar and the guards.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::rc::Rc;
use std::sync::Arc;

use presenting_core::content::Presentation;
use presenting_core::presentations::presentation_to_deck_item;
use presenting_core::settings::MachineSettings;
use presenting_core::workspace::{EditModeTarget, StudioMode};
use presenting_ui::bind::Studio;
use presenting_ui::{ControlWindow, EditBridge};
use serde_json::{Value, json};
use slint::{Color, ComponentHandle, LogicalSize, Model};
use support::FakeBackend;

fn pres_json() -> Value {
  json!({
    "schemaVersion": 1, "slug": "welcome", "title": "Welcome", "tags": [], "collections": [],
    "sections": [
      {"id": "sec-1", "label": "Main", "type": "other", "slides": [
        {"id": "p1", "lines": ["Hello"]}, {"id": "p2", "lines": ["World"]}]},
      {"id": "sec-2", "label": "More", "type": "other", "slides": [
        {"id": "p3", "lines": ["Three"], "elements": [
          {"id": "own-1", "type": "shape", "x": 0.1, "y": 0.1, "w": 0.3, "h": 0.2, "z": 1,
           "fill": "rgba(13, 11, 8, 0.65)", "style": {}}]}]}],
    "createdAt": "2026-12-20T00:00:00.000Z", "updatedAt": "2026-12-20T00:00:00.000Z"
  })
}

/// The window with the Slide editor open on slide `p1` of a three-slide presentation.
fn open() -> (Arc<FakeBackend>, ControlWindow, Rc<Studio>) {
  i_slint_backend_testing::init_no_event_loop();
  let backend = Arc::new(FakeBackend::new());
  let window = ControlWindow::new().unwrap();
  window.window().set_size(LogicalSize::new(1440.0, 900.0));
  let studio = Studio::new(&window, backend.clone());
  studio.dispatch(|state, _| {
    let presentation: Presentation = serde_json::from_value(pres_json()).unwrap();
    state.active_deck = Some(presentation_to_deck_item(&presentation));
    state.active_presentation = Some(presentation);
    state.active_presentation_slug = Some("welcome".to_string());
    state.editing_slide_id = Some("p1".to_string());
    state.edit_mode_target = EditModeTarget::Slide;
    state.mode = StudioMode::Edit;
  });
  (backend, window, studio)
}

fn titles(bridge: &EditBridge<'_>) -> Vec<String> {
  bridge
    .get_slide_layers()
    .iter()
    .map(|row| format!("{}|{}|{}", row.title, row.kind, row.z))
    .collect()
}

#[test]
fn editui_slide_shows_the_open_slide() {
  let (_backend, window, _studio) = open();
  let bridge = window.global::<EditBridge>();
  assert!(bridge.get_bound());
  assert_eq!(titles(&bridge), ["Slide Content|content|1"]);
  assert_eq!(bridge.get_slide_layer(), 0);
  assert!(!bridge.get_layer_actions_disabled() && !bridge.get_read_only());
  assert_eq!(bridge.get_slide_count(), 3);
  assert_eq!(bridge.get_selected_slide(), 0);
  let film: Vec<String> = bridge
    .get_filmstrip()
    .iter()
    .map(|t| format!("{}|{}|{}", t.number, t.body, t.overridden))
    .collect();
  assert_eq!(film, ["01|Hello|false", "02|World|false", "03|Three|true"]);
  assert_eq!(
    bridge.get_override_text(),
    "Slide 1 inherits Default Center."
  );
  assert!(!bridge.get_can_reset());
  let boxes = bridge.get_canvas_boxes();
  assert_eq!(boxes.row_count(), 1);
  let content = boxes.row_data(0).unwrap();
  assert_eq!(
    (content.x, content.y, content.w, content.h),
    (0.08, 0.14, 0.84, 0.72)
  );
  assert!(content.selected && content.handles);
  assert_eq!(
    (content.text.as_str(), content.size, content.weight),
    ("Hello", 64.0, 600)
  );
  assert_eq!(content.color, Color::from_rgb_u8(255, 255, 255));
}

#[test]
fn editui_slide_layer_buttons_edit_the_draft() {
  let (_backend, window, studio) = open();
  let bridge = window.global::<EditBridge>();
  bridge.invoke_add_element("text".into());
  bridge.invoke_add_element("shape".into());
  bridge.invoke_add_element("nonsense".into());
  // Top first: shape (z 3), text (z 2), content (z 1); the new layer is selected.
  assert_eq!(
    titles(&bridge),
    [
      "Backdrop Shape|shape|3",
      "Heading Text|text|2",
      "Slide Content|content|1"
    ]
  );
  assert_eq!(bridge.get_slide_layer(), 0);
  assert_eq!(bridge.get_canvas_boxes().row_count(), 3);
  bridge.invoke_layer_clicked(2);
  assert_eq!(
    studio.state().slide_draft.selected_id.as_deref(),
    Some("el-content")
  );
  bridge.invoke_bring_up();
  assert_eq!(titles(&bridge)[1], "Slide Content|content|2");
  bridge.invoke_send_down();
  assert_eq!(titles(&bridge)[2], "Slide Content|content|1");
  bridge.invoke_duplicate_layer();
  assert_eq!(bridge.get_slide_layers().row_count(), 4);
  bridge.invoke_layer_lock_clicked(0);
  bridge.invoke_layer_visibility_clicked(1);
  let rows = bridge.get_slide_layers();
  assert!(rows.row_data(0).unwrap().locked && rows.row_data(1).unwrap().hidden);
  // A hidden layer leaves the canvas.
  assert_eq!(bridge.get_canvas_boxes().row_count(), 3);
  assert_eq!(
    bridge.get_override_text(),
    "Slide 1 overrides Default Center (4 layers)."
  );
  assert!(bridge.get_can_reset());
  // A row that does not exist changes nothing.
  let before = studio.state().history.past.len();
  bridge.invoke_layer_clicked(9);
  bridge.invoke_layer_lock_clicked(-1);
  assert_eq!(studio.state().history.past.len(), before);
}

#[test]
fn editui_slide_filmstrip_and_slides() {
  let (backend, window, studio) = open();
  let bridge = window.global::<EditBridge>();
  bridge.invoke_slide_clicked(2);
  assert_eq!(studio.state().editing_slide_id.as_deref(), Some("p3"));
  assert_eq!(bridge.get_selected_slide(), 2);
  assert_eq!(titles(&bridge), ["Backdrop Shape|shape|1"]);
  let shape = bridge.get_canvas_boxes().row_data(0).unwrap();
  assert_eq!(shape.fill, Color::from_argb_u8(166, 13, 11, 8));
  assert!(bridge.get_can_reset());
  bridge.invoke_slide_clicked(7);
  assert_eq!(studio.state().editing_slide_id.as_deref(), Some("p3"));
  bridge.invoke_slide_clicked(0);
  backend.ok("savePresentation", pres_json());
  backend.ok(
    "listPresentations",
    json!({"presentations": [], "corruptCount": 0}),
  );
  bridge.invoke_add_slide_clicked();
  let sections = backend.calls_to("savePresentation")[0][0]["sections"].clone();
  assert_eq!(sections[0]["slides"][1]["id"], "slide-1");
  assert_eq!(studio.state().editing_slide_id.as_deref(), Some("slide-1"));
}

#[test]
fn editui_slide_reset_asks_first() {
  let (_backend, window, studio) = open();
  let bridge = window.global::<EditBridge>();
  bridge.invoke_reset_slide_clicked();
  let request = studio.state().pending_confirm.clone().unwrap();
  assert_eq!(request.title, "Reset Slide to Template");
  assert_eq!(
    request.description,
    "Do you really want to reset Slide 1 back to \"Default Center\"?"
  );
}

#[test]
fn editui_slide_tabs_and_safe_area() {
  let (backend, window, studio) = open();
  let bridge = window.global::<EditBridge>();
  bridge.invoke_target_selected(1);
  assert_eq!(studio.state().edit_mode_target, EditModeTarget::Template);
  bridge.invoke_target_selected(0);
  assert_eq!(studio.state().edit_mode_target, EditModeTarget::Slide);
  assert_eq!(studio.state().editing_slide_id.as_deref(), Some("p1"));
  backend.ok(
    "saveMachineSettings",
    serde_json::to_value(MachineSettings::default()).unwrap(),
  );
  bridge.invoke_safe_area_changed(8);
  assert_eq!(
    backend.calls_to("saveMachineSettings")[0],
    json!([{"safeAreaPct": 8.0}])
  );
  assert_eq!(bridge.get_safe_area_pct(), 8);
}

#[test]
fn editui_slide_read_only_library_changes_nothing() {
  let (backend, window, studio) = open();
  let bridge = window.global::<EditBridge>();
  studio.dispatch(|state, _| state.library_lock.read_only = true);
  assert!(bridge.get_read_only() && bridge.get_layer_actions_disabled());
  assert!(!bridge.get_can_reset());
  bridge.invoke_add_element("text".into());
  bridge.invoke_duplicate_layer();
  bridge.invoke_bring_up();
  bridge.invoke_layer_lock_clicked(0);
  bridge.invoke_layer_visibility_clicked(0);
  bridge.invoke_add_slide_clicked();
  bridge.invoke_reset_slide_clicked();
  assert_eq!(studio.state().slide_draft.snapshot.elements.len(), 1);
  assert!(!studio.state().history.can_undo());
  assert!(studio.state().pending_confirm.is_none());
  assert!(backend.call_names().is_empty());
}
