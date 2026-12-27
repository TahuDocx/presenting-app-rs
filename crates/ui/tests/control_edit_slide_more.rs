//! Slide editor draft: layer menu actions, text, save, reset, slides of the presentation, prompts.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use presenting_core::content::Presentation;
use presenting_core::presentations::presentation_to_deck_item;
use presenting_core::types::LayoutElementType;
use presenting_ui::state::control::{ControlState, DangerAction};
use serde_json::{Value, json};
use support::FakeBackend;

fn pres_json() -> Value {
  json!({
    "schemaVersion": 1, "slug": "welcome", "title": "Welcome", "tags": [], "collections": [],
    "sections": [
      {"id": "sec-1", "label": "Main", "type": "other", "slides": [
        {"id": "p1", "lines": ["Hello"]},
        {"id": "p2", "lines": ["World"]}
      ]},
      {"id": "sec-2", "label": "More", "type": "other", "slides": [
        {"id": "p3", "lines": ["Three"], "elements": [
          {"id": "own-1", "type": "text", "x": 0.1, "y": 0.1, "w": 0.3, "h": 0.2, "z": 1,
           "text": "Own", "style": {}}
        ]}
      ]}
    ],
    "createdAt": "2026-12-20T00:00:00.000Z", "updatedAt": "2026-12-20T00:00:00.000Z"
  })
}

fn list_json() -> Value {
  json!({"presentations": [{"slug": "welcome", "title": "welcome", "tags": [], "collections": [],
    "slideCount": 3, "updatedAt": "2026-12-20T00:00:00.000Z"}], "corruptCount": 0})
}

fn open_editor(slide: &str) -> ControlState {
  let presentation: Presentation = serde_json::from_value(pres_json()).unwrap();
  let mut ctl = ControlState::new();
  ctl.active_deck = Some(presentation_to_deck_item(&presentation));
  ctl.active_presentation = Some(presentation);
  ctl.active_presentation_slug = Some("welcome".to_string());
  ctl.editing_slide_id = Some(slide.to_string());
  ctl.sync_slide_draft();
  ctl
}

fn saving() -> FakeBackend {
  let be = FakeBackend::new();
  be.ok("savePresentation", pres_json());
  be.ok("listPresentations", list_json());
  be
}

fn ids(ctl: &ControlState) -> Vec<String> {
  let elements = &ctl.slide_draft.snapshot.elements;
  elements.iter().map(|el| el.id.clone()).collect()
}

#[test]
fn control_edit_slidemore_layer_actions() {
  let mut ctl = open_editor("p1");
  ctl.slide_add_element(LayoutElementType::Text);
  ctl.slide_duplicate_layer("el-text-1");
  assert_eq!(ids(&ctl), ["el-content", "el-text-1", "el-text-1-copy-1"]);
  let copy = &ctl.slide_draft.snapshot.elements[2];
  assert_eq!((copy.z, copy.locked), (3.0, Some(false)));
  assert_eq!((copy.x, copy.y), (0.17, 0.12));
  assert_eq!(
    ctl.slide_draft.selected_id.as_deref(),
    Some("el-text-1-copy-1")
  );
  assert_eq!(ctl.history.undo_label(), Some("Duplicate layer"));
  ctl.slide_duplicate_layer("nope");
  assert_eq!(ctl.slide_draft.snapshot.elements.len(), 3);

  ctl.slide_toggle_lock("el-content");
  ctl.slide_toggle_visibility("el-content");
  let content = &ctl.slide_draft.snapshot.elements[0];
  assert_eq!((content.locked, content.hidden), (Some(true), Some(true)));
  assert_eq!(ctl.history.undo_label(), Some("Toggle layer visibility"));
  ctl.slide_toggle_lock("el-content");
  assert_eq!(ctl.slide_draft.snapshot.elements[0].locked, Some(false));

  // Deleting the selected layer selects the first remaining one; another layer keeps the selection.
  ctl.slide_delete_layer("el-text-1-copy-1");
  assert_eq!(ids(&ctl), ["el-content", "el-text-1"]);
  assert_eq!(ctl.slide_draft.selected_id.as_deref(), Some("el-content"));
  ctl.slide_delete_layer("el-text-1");
  assert_eq!(ctl.slide_draft.selected_id.as_deref(), Some("el-content"));
  assert_eq!(ctl.history.undo_label(), Some("Delete layer"));
  // The last layer stays.
  let before = ctl.history.past.len();
  ctl.slide_delete_layer("el-content");
  assert_eq!(ids(&ctl), ["el-content"]);
  assert_eq!(ctl.history.past.len(), before);

  let mut read_only = open_editor("p1");
  read_only.slide_add_element(LayoutElementType::Text);
  read_only.library_lock.read_only = true;
  let before = read_only.history.past.len();
  read_only.slide_duplicate_layer("el-text-1");
  read_only.slide_toggle_lock("el-text-1");
  read_only.slide_toggle_visibility("el-text-1");
  read_only.slide_delete_layer("el-text-1");
  read_only.slide_change_text("x");
  assert_eq!(read_only.history.past.len(), before);
  assert_eq!(ids(&read_only), ["el-content", "el-text-1"]);
}

#[test]
fn control_edit_slidemore_text_lines() {
  let mut ctl = open_editor("p1");
  ctl.slide_change_text("A\r\nB\n");
  assert_eq!(ctl.slide_draft.snapshot.lines, ["A", "B", ""]);
  assert!(!ctl.slide_draft.snapshot.has_override && ctl.slide_draft.is_dirty);
  assert_eq!(ctl.history.undo_label(), Some("Edit slide text"));
  ctl.slide_change_text("");
  assert_eq!(ctl.slide_draft.snapshot.lines, [""]);
}

#[test]
fn control_edit_slidemore_save() {
  let mut ctl = open_editor("p1");
  let be = saving();
  ctl.slide_change_text("New");
  ctl.slide_save_override(&be);
  let slide = be.calls_to("savePresentation")[0][0]["sections"][0]["slides"][0].clone();
  assert_eq!(slide, json!({"id": "p1", "lines": ["New"]}));
  assert!(!ctl.slide_draft.is_dirty);

  let be = saving();
  ctl.slide_add_element(LayoutElementType::Shape);
  ctl.slide_save_override(&be);
  let slide = be.calls_to("savePresentation")[0][0]["sections"][0]["slides"][0].clone();
  assert_eq!(slide["lines"], json!(["New"]));
  assert_eq!(slide["elements"].as_array().unwrap().len(), 2);
  assert_eq!(slide["elements"][1]["id"], "el-shape-1");

  // A failed save keeps the draft dirty; a read-only library never writes.
  let failing = FakeBackend::new();
  failing.fail("savePresentation", "IO_ERROR", "disk");
  ctl.slide_change_text("Again");
  ctl.slide_save_override(&failing);
  assert!(ctl.slide_draft.is_dirty);
  assert_eq!(ctl.toasts.toasts.len(), 1);
  ctl.library_lock.read_only = true;
  let untouched = FakeBackend::new();
  ctl.slide_save_override(&untouched);
  assert!(untouched.call_names().is_empty());
}

#[test]
fn control_edit_slidemore_reset_draft() {
  let be = FakeBackend::new();
  let mut ctl = open_editor("p3");
  assert_eq!(ids(&ctl), ["own-1"]);
  ctl.slide_add_element(LayoutElementType::Text);
  ctl.slide_draft.is_dirty = false;
  ctl.reset_slide_draft("p1");
  assert_eq!(ids(&ctl), ["own-1", "el-text-1"]);
  ctl.reset_slide_draft("p3");
  assert_eq!(ids(&ctl), ["el-content"]);
  assert!(!ctl.slide_draft.snapshot.has_override && !ctl.slide_draft.is_dirty);
  assert_eq!(ctl.slide_draft.snapshot.lines, ["Three"]);
  assert_eq!(ctl.slide_draft.selected_id.as_deref(), Some("el-content"));
  assert_eq!(ctl.history.undo_label(), Some("Reset slide to template"));
  assert!(ctl.undo(&be));
  assert_eq!(ids(&ctl), ["own-1", "el-text-1"]);
  assert!(ctl.slide_draft.snapshot.has_override && ctl.slide_draft.is_dirty);
}

#[test]
fn control_edit_slidemore_presentation_slides() {
  let mut ctl = open_editor("p1");
  let be = saving();
  ctl.slide_add_presentation_slide(&be);
  let sections = be.calls_to("savePresentation")[0][0]["sections"].clone();
  assert_eq!(
    sections[0]["slides"][1],
    json!({"id": "slide-1", "lines": ["Slide 4"]})
  );
  assert_eq!(sections[0]["slides"][0]["id"], "p1");
  assert_eq!(ctl.editing_slide_id.as_deref(), Some("slide-1"));

  let mut ctl = open_editor("p1");
  let be = saving();
  ctl.slide_duplicate_presentation_slide(&be, "p2");
  let sections = be.calls_to("savePresentation")[0][0]["sections"].clone();
  assert_eq!(sections[0]["slides"][2]["id"], "p2-copy-1");
  assert_eq!(ctl.editing_slide_id.as_deref(), Some("p2-copy-1"));
  let none = FakeBackend::new();
  ctl.slide_duplicate_presentation_slide(&none, "nope");
  assert!(none.call_names().is_empty());

  let mut failing = open_editor("p1");
  let be = FakeBackend::new();
  be.fail("savePresentation", "IO_ERROR", "disk");
  failing.slide_add_presentation_slide(&be);
  assert_eq!(failing.editing_slide_id.as_deref(), Some("p1"));

  let mut read_only = open_editor("p1");
  read_only.library_lock.read_only = true;
  let none = FakeBackend::new();
  read_only.slide_add_presentation_slide(&none);
  read_only.slide_duplicate_presentation_slide(&none, "p2");
  assert!(none.call_names().is_empty());
}

#[test]
fn control_edit_slidemore_prompts() {
  let be = FakeBackend::new();
  let mut ctl = open_editor("p1");
  ctl.request_reset_slide_to_template(&be, "p2");
  let request = ctl.pending_confirm.take().unwrap();
  assert_eq!(request.title, "Reset Slide to Template");
  assert_eq!(
    request.description,
    "Do you really want to reset Slide 2 back to \"Default Center\"?"
  );
  assert_eq!(
    request.detail.as_deref(),
    Some(
      "All custom layers, shapes, images, and geometry overrides on this slide will be cleared."
    )
  );
  assert_eq!(request.confirm_label, "Reset Slide");
  assert_eq!(
    request.action,
    DangerAction::ResetSlideToTemplate {
      slide_id: "p2".to_string()
    }
  );
  // An unknown slide id names the open slide.
  ctl.request_reset_slide_to_template(&be, "nope");
  assert!(
    ctl
      .pending_confirm
      .take()
      .unwrap()
      .description
      .contains("Slide 1 ")
  );

  ctl.request_delete_presentation_slide(&be, "p3");
  let request = ctl.pending_confirm.take().unwrap();
  assert_eq!(request.title, "Delete Slide");
  assert_eq!(
    request.description,
    "Do you really want to permanently delete Slide 3 from \"Welcome\"?"
  );
  assert_eq!(
    request.detail.as_deref(),
    Some(
      "This saves the updated presentation to disk and removes any custom layout on this slide."
    )
  );
  assert_eq!(request.confirm_label, "Delete Slide");
  assert_eq!(
    request.action,
    DangerAction::DeletePresentationSlide {
      slide_id: "p3".to_string()
    }
  );

  // The last slide stays; a read-only library asks nothing.
  let mut single = open_editor("p1");
  single.active_deck.as_mut().unwrap().sections.truncate(1);
  single.active_deck.as_mut().unwrap().sections[0]
    .slides
    .truncate(1);
  single.request_delete_presentation_slide(&be, "p1");
  assert!(single.pending_confirm.is_none());
  ctl.library_lock.read_only = true;
  ctl.request_reset_slide_to_template(&be, "p2");
  ctl.request_delete_presentation_slide(&be, "p2");
  assert!(ctl.pending_confirm.is_none());
  assert!(be.call_names().is_empty());
}

#[test]
fn control_edit_slidemore_reset_runs_the_draft_half() {
  let mut ctl = open_editor("p3");
  let be = saving();
  ctl.slide_add_element(LayoutElementType::Text);
  ctl.reset_slide_to_template(&be, "p3");
  assert_eq!(ids(&ctl), ["el-content"]);
  assert!(!ctl.slide_draft.snapshot.has_override);
  assert_eq!(be.call_names(), ["savePresentation", "listPresentations"]);
  let saved = &be.calls_to("savePresentation")[0][0]["sections"][1]["slides"][0];
  assert_eq!(saved, &json!({"id": "p3", "lines": ["Three"]}));
}
