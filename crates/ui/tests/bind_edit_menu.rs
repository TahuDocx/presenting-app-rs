//! The menus of the Edit mode: layer rows, filmstrip slides and "+ Element".
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::rc::Rc;
use std::sync::Arc;

use i_slint_backend_testing::ElementHandle;
use presenting_core::content::Presentation;
use presenting_core::presentations::presentation_to_deck_item;
use presenting_core::types::LayoutElementType;
use presenting_core::workspace::{EditModeTarget, StudioMode};
use presenting_ui::bind::Studio;
use presenting_ui::{ControlWindow, EditBridge};
use serde_json::{Value, json};
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, LogicalSize, Model};
use support::FakeBackend;

fn pres_json() -> Value {
  json!({
    "schemaVersion": 1, "slug": "welcome", "title": "Welcome", "tags": [], "collections": [],
    "sections": [{"id": "s", "label": "Main", "type": "other", "slides": [
      {"id": "p1", "lines": ["Hello"]}, {"id": "p2", "lines": ["World"]},
      {"id": "p3", "lines": ["Three"], "elements": [
        {"id": "own-1", "type": "text", "x": 0.1, "y": 0.1, "w": 0.3, "h": 0.2, "z": 1, "text": "Own", "style": {}}]}]}],
    "createdAt": "2026-12-20T00:00:00.000Z", "updatedAt": "2026-12-20T00:00:00.000Z"
  })
}

/// The Slide editor open on `p1` of a three-slide presentation.
fn open_slide() -> (Arc<FakeBackend>, ControlWindow, Rc<Studio>) {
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

fn click(window: &ControlWindow, label: &str, nth: usize, button: PointerEventButton) {
  // An open menu swallows the next press: dismiss it first (a click on the empty canvas).
  let slint_window = window.window();
  let away = LogicalPosition::new(720.0, 450.0);
  slint_window.dispatch_event(WindowEvent::PointerPressed {
    position: away,
    button: PointerEventButton::Left,
  });
  slint_window.dispatch_event(WindowEvent::PointerReleased {
    position: away,
    button: PointerEventButton::Left,
  });
  let found = ElementHandle::find_by_accessible_label(window, label).nth(nth);
  let element = found.expect(label);
  let (at, size) = (element.absolute_position(), element.size());
  let position = LogicalPosition::new(at.x + size.width / 2.0, at.y + size.height / 2.0);
  let slint_window = window.window();
  slint_window.dispatch_event(WindowEvent::PointerMoved { position });
  slint_window.dispatch_event(WindowEvent::PointerPressed { position, button });
  slint_window.dispatch_event(WindowEvent::PointerReleased { position, button });
}

/// `id|label` per entry, `!` when disabled, `-` for a separator.
fn entries(window: &ControlWindow) -> Vec<String> {
  let items = window.get_context_menu_items();
  let lines = items.iter().map(|entry| {
    if entry.is_separator {
      return "-".to_string();
    }
    format!(
      "{}{}|{}",
      if entry.disabled { "!" } else { "" },
      entry.id,
      entry.label
    )
  });
  lines.collect()
}

#[test]
fn edit_menu_slide_layer_entries_and_actions() {
  let (_backend, window, studio) = open_slide();
  studio.dispatch(|state, _| state.slide_add_element(LayoutElementType::Text));
  // Rows, top first: Heading Text (z 2), Slide Content (z 1). Right-click the text row.
  click(&window, "Heading Text", 0, PointerEventButton::Right);
  assert_eq!(window.get_context_menu_kind(), "edit-slide-layer");
  assert_eq!(window.get_context_menu_index(), 0);
  assert_eq!(
    entries(&window),
    [
      "layer-front|Bring to Front",
      "layer-up|Bring Forward",
      "layer-down|Send Backward",
      "layer-back|Send to Back",
      "-",
      "layer-dup|Duplicate",
      "layer-lock|Lock",
      "layer-hide|Hide Layer",
      "-",
      "layer-del|Delete"
    ]
  );
  assert!(window.get_context_menu_items().row_data(9).unwrap().danger);
  window.invoke_menu_action("layer-lock".into());
  assert_eq!(
    studio.state().slide_draft.snapshot.elements[1].locked,
    Some(true)
  );
  click(&window, "Heading Text", 0, PointerEventButton::Right);
  assert_eq!(entries(&window)[6], "layer-lock|Unlock");
  window.invoke_menu_action("layer-hide".into());
  assert_eq!(
    studio.state().slide_draft.snapshot.elements[1].hidden,
    Some(true)
  );
  click(&window, "Heading Text", 0, PointerEventButton::Right);
  assert_eq!(entries(&window)[7], "layer-hide|Show Layer");
  window.invoke_menu_action("layer-front".into());
  window.invoke_menu_action("layer-del".into());
  assert_eq!(studio.state().slide_draft.snapshot.elements.len(), 1);
  // The last layer cannot be deleted; a read-only library disables every entry.
  click(&window, "Slide Content", 0, PointerEventButton::Right);
  assert_eq!(entries(&window)[9], "!layer-del|Delete");
  studio.dispatch(|state, _| state.library_lock.read_only = true);
  click(&window, "Slide Content", 0, PointerEventButton::Right);
  assert!(
    entries(&window)
      .iter()
      .all(|e| e == "-" || e.starts_with('!'))
  );
  window.invoke_menu_action("layer-dup".into());
  assert_eq!(studio.state().slide_draft.snapshot.elements.len(), 1);
}

#[test]
fn edit_menu_filmstrip_entries_and_actions() {
  let (backend, window, studio) = open_slide();
  click(&window, "03", 0, PointerEventButton::Right);
  assert_eq!(window.get_context_menu_kind(), "edit-slide-thumb");
  assert_eq!(window.get_context_menu_index(), 2);
  assert_eq!(
    entries(&window),
    [
      "thumb-dup|Duplicate Slide",
      "thumb-reset|Reset Slide to Template",
      "-",
      "thumb-del|Delete Slide"
    ]
  );
  window.invoke_menu_action("thumb-reset".into());
  assert_eq!(
    studio.state().pending_confirm.clone().unwrap().title,
    "Reset Slide to Template"
  );
  studio.dispatch(|state, _| state.cancel_danger_confirm());
  // A slide without an override cannot be reset.
  click(&window, "01", 0, PointerEventButton::Right);
  assert_eq!(entries(&window)[1], "!thumb-reset|Reset Slide to Template");
  window.invoke_menu_action("thumb-reset".into());
  assert!(studio.state().pending_confirm.is_none());
  window.invoke_menu_action("thumb-del".into());
  let request = studio.state().pending_confirm.clone().unwrap();
  assert_eq!(
    request.description,
    "Do you really want to permanently delete Slide 1 from \"Welcome\"?"
  );
  studio.dispatch(|state, _| state.cancel_danger_confirm());
  backend.ok("savePresentation", pres_json());
  backend.ok(
    "listPresentations",
    json!({"presentations": [], "corruptCount": 0}),
  );
  window.invoke_menu_action("thumb-dup".into());
  assert_eq!(
    studio.state().editing_slide_id.as_deref(),
    Some("p1-copy-1")
  );
}

#[test]
fn edit_menu_add_element_and_template_layers() {
  let (_backend, window, studio) = open_slide();
  click(&window, "+ Element", 0, PointerEventButton::Left);
  assert_eq!(window.get_context_menu_kind(), "edit-add-element");
  let labels: Vec<String> = window
    .get_context_menu_items()
    .iter()
    .map(|e| e.label.to_string())
    .collect();
  assert_eq!(
    labels,
    [
      "Text Box",
      "Shape",
      "Image",
      "Video / Media",
      "Timer",
      "Copyright",
      "Slide Content"
    ]
  );
  window.invoke_menu_action("add-shape".into());
  assert_eq!(studio.state().slide_draft.snapshot.elements.len(), 2);
  studio.dispatch(|state, _| state.library_lock.read_only = true);
  window.invoke_menu_action("add-text".into());
  assert_eq!(studio.state().slide_draft.snapshot.elements.len(), 2);

  // The Template editor's layer menu.
  studio.dispatch(|state, _| {
    state.library_lock.read_only = false;
    state.edit_mode_target = EditModeTarget::Template;
  });
  let bridge = window.global::<EditBridge>();
  assert_eq!(bridge.get_edit_target(), 1);
  click(&window, "Lyric Content", 0, PointerEventButton::Right);
  assert_eq!(window.get_context_menu_kind(), "edit-template-layer");
  assert_eq!(
    entries(&window),
    [
      "layer-up|Bring Forward",
      "layer-down|Send Backward",
      "layer-front|Bring to Front",
      "layer-back|Send to Back",
      "-",
      "layer-dup|Duplicate Layer",
      "!layer-del|Delete Layer"
    ]
  );
  window.invoke_menu_action("layer-dup".into());
  assert_eq!(studio.state().template_draft.template.elements.len(), 2);
  click(&window, "Lyric Content", 0, PointerEventButton::Right);
  assert_eq!(entries(&window)[6], "layer-del|Delete Layer");
  window.invoke_menu_action("layer-del".into());
  assert_eq!(studio.state().template_draft.template.elements.len(), 1);
}
