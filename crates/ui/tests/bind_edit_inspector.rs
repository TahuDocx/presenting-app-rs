//! The Element Inspector of the Edit mode on `ControlState`: values shown, edits, save and the guards.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::rc::Rc;
use std::sync::Arc;

use i_slint_backend_testing::ElementHandle;
use presenting_core::content::Presentation;
use presenting_core::presentations::presentation_to_deck_item;
use presenting_core::types::{LayoutElementType, TextAlign, TransitionKind};
use presenting_core::workspace::{EditModeTarget, StudioMode};
use presenting_ui::bind::Studio;
use presenting_ui::{ControlWindow, EditBridge};
use serde_json::{Value, json};
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, LogicalSize, Model};
use support::FakeBackend;

/// The window with the Template editor open on the default template.
fn open_template() -> (Arc<FakeBackend>, ControlWindow, Rc<Studio>) {
  i_slint_backend_testing::init_no_event_loop();
  let backend = Arc::new(FakeBackend::new());
  let window = ControlWindow::new().unwrap();
  window.window().set_size(LogicalSize::new(1440.0, 900.0));
  let studio = Studio::new(&window, backend.clone());
  studio.dispatch(|state, _| {
    state.mode = StudioMode::Edit;
    state.edit_mode_target = EditModeTarget::Template;
  });
  (backend, window, studio)
}

fn pres_json() -> Value {
  json!({
    "schemaVersion": 1, "slug": "welcome", "title": "Welcome", "tags": [], "collections": [],
    "sections": [{"id": "s", "label": "Main", "type": "other", "slides": [
      {"id": "p1", "lines": ["Hello"]}, {"id": "p2", "lines": ["World"]}]}],
    "createdAt": "2026-12-20T00:00:00.000Z", "updatedAt": "2026-12-20T00:00:00.000Z"
  })
}

fn open_slide() -> (Arc<FakeBackend>, ControlWindow, Rc<Studio>) {
  let (backend, window, studio) = open_template();
  studio.dispatch(|state, _| {
    let presentation: Presentation = serde_json::from_value(pres_json()).unwrap();
    state.active_deck = Some(presentation_to_deck_item(&presentation));
    state.active_presentation = Some(presentation);
    state.active_presentation_slug = Some("welcome".to_string());
    state.editing_slide_id = Some("p1".to_string());
    state.edit_mode_target = EditModeTarget::Slide;
  });
  (backend, window, studio)
}

fn selected(studio: &Studio) -> presenting_core::types::LayoutElement {
  let state = studio.state();
  let draft = &state.template_draft;
  let id = draft.selected_id.clone().unwrap();
  draft
    .template
    .elements
    .iter()
    .find(|el| el.id == id)
    .cloned()
    .unwrap()
}

#[test]
fn edit_inspector_shows_the_selected_layer() {
  let (_backend, window, _studio) = open_template();
  let bridge = window.global::<EditBridge>();
  assert!(bridge.get_bound() && bridge.get_has_element());
  assert_eq!(bridge.get_kind_label(), "Lyric Content");
  assert_eq!(
    (
      bridge.get_pos_x_pct(),
      bridge.get_pos_y_pct(),
      bridge.get_pos_w_pct(),
      bridge.get_pos_h_pct()
    ),
    (8, 14, 84, 72)
  );
  assert_eq!(
    (
      bridge.get_font_size_pt(),
      bridge.get_line_height_pct(),
      bridge.get_weight_idx()
    ),
    (64, 125, 2)
  );
  assert_eq!(
    (
      bridge.get_text_align(),
      bridge.get_auto_shrink(),
      bridge.get_min_size_pt()
    ),
    (1, true, 16)
  );
  assert_eq!(
    (
      bridge.get_opacity_pct(),
      bridge.get_rotation_deg(),
      bridge.get_uppercase()
    ),
    (100, 0, false)
  );
  assert_eq!(bridge.get_text_color_draft(), "#FFFFFF");
  assert_eq!(
    bridge.get_text_shadow_draft(),
    "0 4px 20px rgba(0, 0, 0, 0.75)"
  );
  assert_eq!(bridge.get_save_label(), "Save Template");
  assert_eq!(bridge.get_banner_text(), "");
  assert!(!bridge.get_text_field_visible() && bridge.get_typography_visible());
  // Bundled fonts first, then every family by name: Inter is the second of the sorted list.
  let fonts: Vec<String> = bridge
    .get_font_options()
    .iter()
    .map(|f| f.to_string())
    .collect();
  assert_eq!(fonts.len(), 14);
  assert_eq!(fonts[0], "Inter (Bundled)");
  assert_eq!(fonts[7], "Bebas Neue");
  assert_eq!(bridge.get_font_idx(), 8);
  assert_eq!(bridge.get_transition_type(), 0);
  assert!(!bridge.get_radius_visible());
  assert_eq!(bridge.get_transition_ms(), 300);
}

#[test]
fn edit_inspector_edits_go_to_the_draft() {
  let (_backend, window, studio) = open_template();
  let bridge = window.global::<EditBridge>();
  bridge.invoke_value_edited("x".into(), 10);
  bridge.invoke_value_edited("w".into(), 50);
  assert_eq!(selected(&studio).x, 0.1);
  assert_eq!(selected(&studio).w, 0.5);
  assert_eq!(bridge.get_save_label(), "Save Template *");
  bridge.invoke_value_edited("rotation".into(), 5);
  assert_eq!(selected(&studio).rotation, Some(5.0));
  bridge.invoke_value_edited("rotation".into(), 0);
  assert_eq!(selected(&studio).rotation, None);
  bridge.invoke_value_edited("opacity".into(), 55);
  assert_eq!(selected(&studio).opacity, Some(0.55));
  bridge.invoke_value_edited("weight".into(), 3);
  bridge.invoke_value_edited("align".into(), 0);
  bridge.invoke_value_edited("font-size".into(), 52);
  bridge.invoke_value_edited("line-height".into(), 130);
  bridge.invoke_value_edited("uppercase".into(), 1);
  bridge.invoke_value_edited("auto-shrink".into(), 0);
  let style = selected(&studio).style;
  assert_eq!(
    serde_json::to_value(&style.font_weight).unwrap(),
    json!(700)
  );
  assert_eq!(
    (style.align, style.font_size, style.line_height),
    (Some(TextAlign::Left), Some(52.0), Some(1.3))
  );
  assert_eq!(
    (style.uppercase, style.auto_shrink, style.min_size),
    (Some(true), Some(false), Some(16.0))
  );
  assert_eq!(
    (
      bridge.get_weight_idx(),
      bridge.get_text_align(),
      bridge.get_pos_x_pct()
    ),
    (3, 0, 10)
  );
  // The second bundled font, which has a space in its name.
  bridge.invoke_value_edited("font".into(), 1);
  assert_eq!(
    selected(&studio).style.font_family.as_deref(),
    Some("\"Noto Sans\", sans-serif")
  );
  bridge.invoke_value_edited("font".into(), 0);
  assert_eq!(
    selected(&studio).style.font_family.as_deref(),
    Some("Inter, sans-serif")
  );
  // Text fields: a text layer keeps colours in its style; an empty stroke clears it.
  bridge.invoke_text_edited("color".into(), "#000000".into());
  bridge.invoke_text_edited("shadow".into(), "".into());
  bridge.invoke_text_edited("stroke".into(), "2px #111111".into());
  let style = selected(&studio).style;
  assert_eq!(
    (
      style.color.as_deref(),
      style.shadow.as_deref(),
      style.stroke.as_deref()
    ),
    (Some("#000000"), None, Some("2px #111111"))
  );
  assert_eq!(bridge.get_text_color_draft(), "#000000");
  // Transition (template only).
  bridge.invoke_value_edited("transition-type".into(), 1);
  bridge.invoke_value_edited("transition-ms".into(), 500);
  let transition = studio.state().template_draft.template.transition.clone();
  assert_eq!(
    (transition.transition_type, transition.duration_ms),
    (TransitionKind::None, 500.0)
  );
  assert_eq!(bridge.get_transition_type(), 1);
  // Undo goes through the state and the panel follows.
  studio.dispatch(|state, be| {
    state.undo(be);
  });
  assert_eq!(bridge.get_transition_ms(), 300);
}

#[test]
fn edit_inspector_align_and_locked_layer() {
  let (_backend, window, studio) = open_template();
  let bridge = window.global::<EditBridge>();
  bridge.invoke_align_clicked("left".into());
  assert_eq!(selected(&studio).x, 0.05);
  bridge.invoke_align_clicked("nonsense".into());
  studio.dispatch(|state, _| state.template_draft.template.elements[0].locked = Some(true));
  bridge.invoke_align_clicked("right".into());
  bridge.invoke_value_edited("x".into(), 30);
  assert_eq!(selected(&studio).x, 0.05);
  bridge.invoke_value_edited("font-size".into(), 40);
  assert_eq!(selected(&studio).style.font_size, Some(40.0));
}

#[test]
fn edit_inspector_shape_layer_and_empty_selection() {
  let (_backend, window, studio) = open_template();
  let bridge = window.global::<EditBridge>();
  studio.dispatch(|state, _| state.template_add_element(LayoutElementType::Shape));
  assert_eq!(bridge.get_kind_label(), "Shape");
  assert!(!bridge.get_typography_visible() && bridge.get_color_visible());
  assert_eq!(bridge.get_color_label(), "Fill Color");
  assert_eq!(bridge.get_stroke_label(), "Border Stroke");
  assert!(bridge.get_radius_visible());
  assert_eq!(bridge.get_radius_px(), 16);
  bridge.invoke_value_edited("radius".into(), 24);
  assert_eq!(selected(&studio).radius, Some(24.0));
  assert_eq!(bridge.get_radius_px(), 24);
  assert_eq!(bridge.get_shadow_label(), "Box Shadow");
  assert_eq!(bridge.get_text_color_draft(), "rgba(13, 11, 8, 0.65)");
  bridge.invoke_text_edited("color".into(), "#111111".into());
  bridge.invoke_text_edited("stroke".into(), "".into());
  bridge.invoke_text_edited("shadow".into(), "0 1px #000".into());
  let shape = selected(&studio);
  assert_eq!(
    (
      shape.fill.as_deref(),
      shape.stroke.as_deref(),
      shape.shadow.as_deref()
    ),
    (Some("#111111"), None, Some("0 1px #000"))
  );
  assert_eq!(shape.style.color, None);
  studio.dispatch(|state, _| state.template_draft.selected_id = None);
  assert!(!bridge.get_has_element());
  assert_eq!(bridge.get_kind_label(), "");
  bridge.invoke_value_edited("x".into(), 30);
  bridge.invoke_text_edited("color".into(), "x".into());
  assert_eq!(studio.state().history.past.len(), 5);
  bridge.invoke_value_edited("transition-ms".into(), 500); // needs no selected layer
  assert_eq!(bridge.get_transition_ms(), 500);
}

#[test]
fn edit_inspector_slide_lines_and_save() {
  let (backend, window, studio) = open_slide();
  let bridge = window.global::<EditBridge>();
  assert_eq!(bridge.get_edit_target(), 0);
  assert!(bridge.get_slide_lines_visible() && !bridge.get_text_field_visible());
  assert_eq!(bridge.get_slide_lines_draft(), "Hello");
  assert_eq!(bridge.get_save_label(), "Save Slide Override");
  assert_eq!(bridge.get_banner_text(), "");
  bridge.invoke_text_edited("text".into(), "A\nB".into());
  assert_eq!(studio.state().slide_draft.snapshot.lines, ["A", "B"]);
  assert_eq!(bridge.get_save_label(), "Save Slide Override *");
  bridge.invoke_value_edited("x".into(), 10);
  assert_eq!(studio.state().slide_draft.snapshot.elements[0].x, 0.1);
  backend.ok("savePresentation", pres_json());
  backend.ok(
    "listPresentations",
    json!({"presentations": [], "corruptCount": 0}),
  );
  bridge.invoke_save_clicked();
  let slide = backend.calls_to("savePresentation")[0][0]["sections"][0]["slides"][0].clone();
  assert_eq!(slide["lines"], json!(["A", "B"]));
  assert_eq!(slide["elements"][0]["x"], 0.1);
  assert_eq!(bridge.get_save_label(), "Save Slide Override");

  // A read-only library: Save is disabled and nothing is written or edited.
  studio.dispatch(|state, _| state.library_lock.read_only = true);
  assert!(bridge.get_save_disabled() && bridge.get_read_only());
  bridge.invoke_value_edited("x".into(), 60);
  bridge.invoke_text_edited("text".into(), "Z".into());
  bridge.invoke_save_clicked();
  assert_eq!(backend.calls_to("savePresentation").len(), 1);
  assert_eq!(studio.state().slide_draft.snapshot.elements[0].x, 0.1);
}

#[test]
fn edit_inspector_template_save_and_apply() {
  let (backend, window, studio) = open_template();
  let bridge = window.global::<EditBridge>();
  bridge.invoke_value_edited("x".into(), 10);
  let mut saved = serde_json::to_value(&studio.state().template_draft.template).unwrap();
  saved["name"] = json!("Saved");
  backend.ok("saveTemplate", saved.clone());
  bridge.invoke_save_clicked();
  assert_eq!(
    backend.calls_to("saveTemplate")[0][0]["elements"][0]["x"],
    0.1
  );
  assert_eq!(bridge.get_save_label(), "Save Template");
  // Apply to live: a clean draft goes live without saving.
  bridge.invoke_apply_live_clicked();
  assert_eq!(backend.calls_to("saveTemplate").len(), 1);
  assert_eq!(studio.state().output.output_state.template.name, "Saved");
}

fn slide_layer(studio: &Studio) -> presenting_core::types::LayoutElement {
  let state = studio.state();
  let id = state.slide_draft.selected_id.clone();
  let mut layers = state.slide_draft.snapshot.elements.iter();
  layers
    .find(|el| Some(&el.id) == id.as_ref())
    .cloned()
    .unwrap()
}

/// The visible control with this label.
fn control(window: &ControlWindow, label: &str) -> Option<ElementHandle> {
  ElementHandle::find_by_accessible_label(window, label).next()
}

#[test]
fn edit_inspector_locked_layer_can_be_unlocked() {
  let (_backend, window, studio) = open_slide();
  let bridge = window.global::<EditBridge>();
  assert!(!bridge.get_layer_locked() && control(&window, "Unlock Layer").is_none());
  bridge.invoke_layer_lock_clicked(0);
  assert!(bridge.get_layer_locked());
  let before = slide_layer(&studio);
  bridge.invoke_value_edited("x".into(), 30);
  assert_eq!(slide_layer(&studio).x, before.x, "a locked layer stays");
  assert_eq!(bridge.get_pos_x_pct(), 8);
  bridge.invoke_value_edited("opacity".into(), 50);
  assert_eq!(
    slide_layer(&studio).opacity,
    Some(0.5),
    "its look can change"
  );
  let unlock = control(&window, "Unlock Layer").expect("the button");
  let (at, size) = (unlock.absolute_position(), unlock.size());
  let position = LogicalPosition::new(at.x + size.width / 2.0, at.y + size.height / 2.0);
  let button = PointerEventButton::Left;
  let events = window.window();
  events.dispatch_event(WindowEvent::PointerMoved { position });
  events.dispatch_event(WindowEvent::PointerPressed { position, button });
  events.dispatch_event(WindowEvent::PointerReleased { position, button });
  assert!(!bridge.get_layer_locked());
  assert_eq!(slide_layer(&studio).locked, Some(false));
  studio.dispatch(|state, be| {
    state.undo(be);
  });
  assert!(bridge.get_layer_locked(), "one undo step");

  studio.dispatch(|state, _| {
    state.edit_mode_target = EditModeTarget::Template;
  });
  studio.dispatch(|state, _| state.template_draft.template.elements[0].locked = Some(true));
  assert!(bridge.get_layer_locked());
  bridge.invoke_unlock_clicked();
  assert_eq!(selected(&studio).locked, Some(false));
}

fn media(id: &str, kind: &str) -> presenting_core::media::MediaItem {
  serde_json::from_value(json!({
    "id": id, "name": id, "kind": kind, "filePath": id, "collections": [], "sizeBytes": 1,
    "codecStatus": "native", "addedAt": "2026-12-20T00:00:00.000Z",
    "mediaUrl": format!("media://local/{id}"), "isOutsideMediaFolder": false, "missingOnDisk": false
  }))
  .unwrap()
}

#[test]
fn edit_inspector_picture_layer_chooses_its_file() {
  let (_backend, window, studio) = open_slide();
  let bridge = window.global::<EditBridge>();
  assert_eq!(bridge.get_source_title(), "");
  bridge.invoke_add_element("image".into());
  assert_eq!(bridge.get_source_title(), "IMAGE SOURCE");
  assert_eq!(
    bridge.get_source_options().row_count(),
    0,
    "no pictures yet"
  );
  assert_eq!(bridge.get_source_url(), "");
  studio.dispatch(|state, _| {
    state.media_items = vec![
      media("sky", "image"),
      media("film", "video"),
      media("sea", "image"),
    ];
  });
  let options: Vec<_> = bridge.get_source_options().iter().collect();
  assert_eq!(options, ["Select from Media Bin…", "sky", "sea"]);
  assert_eq!(bridge.get_source_index(), 0);

  bridge.invoke_value_edited("source".into(), 2);
  assert_eq!(
    slide_layer(&studio).src.as_deref(),
    Some("media://local/sea")
  );
  assert_eq!(
    (bridge.get_source_index(), bridge.get_source_url()),
    (2, "media://local/sea".into())
  );
  bridge.invoke_value_edited("source".into(), 9);
  assert_eq!(bridge.get_source_index(), 2);
  bridge.invoke_text_edited("src".into(), " media://local/other ".into());
  assert_eq!(
    slide_layer(&studio).src.as_deref(),
    Some("media://local/other")
  );
  assert_eq!(bridge.get_source_index(), 0, "not in the library");
  bridge.invoke_value_edited("source".into(), 1);
  bridge.invoke_value_edited("source".into(), 0);
  assert_eq!(slide_layer(&studio).src, None);
  bridge.invoke_text_edited("src".into(), "  ".into());
  assert_eq!(slide_layer(&studio).src, None);

  // A background fills the slide and lies below everything else, also when the layer is locked (React).
  bridge.invoke_layer_lock_clicked(0);
  bridge.invoke_value_edited("background".into(), 1);
  let layer = slide_layer(&studio);
  assert_eq!(layer.is_background, Some(true));
  assert_eq!(
    (layer.x, layer.y, layer.w, layer.h, layer.z),
    (0.0, 0.0, 1.0, 1.0, 0.0)
  );
  assert!(bridge.get_is_background());
  bridge.invoke_value_edited("background".into(), 0);
  let layer = slide_layer(&studio);
  assert_eq!((layer.is_background, layer.w), (Some(false), 1.0));

  bridge.invoke_add_element("media".into());
  assert_eq!(bridge.get_source_title(), "VIDEO / MEDIA SOURCE");
  let options: Vec<_> = bridge.get_source_options().iter().collect();
  assert_eq!(options, ["Select from Media Bin…", "film"]);
}
