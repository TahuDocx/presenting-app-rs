#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use presenting_core::workspace::{EditModeTarget, StudioMode};
use presenting_ui::state::control::ControlState;
use serde_json::{Value, json};
use support::FakeBackend;

/// Shared `sections` array of the welcome deck and presentation (card 109 fixtures).
fn sections_json() -> Value {
  json!([
    {
      "id": "sec-1",
      "label": "Main",
      "type": "other",
      "slides": [
        { "id": "p1", "lines": ["Hello"] },
        { "id": "p2", "lines": ["World"] }
      ]
    },
    {
      "id": "sec-2",
      "label": "More",
      "type": "other",
      "slides": [
        { "id": "p3", "lines": ["Three"] }
      ]
    }
  ])
}

/// Presentation fixture `pres_json(slug, title)` (card 109 Tests).
fn pres_json(slug: &str, title: &str) -> Value {
  let mut value = json!({
    "schemaVersion": 1,
    "slug": slug,
    "title": title,
    "tags": ["t"],
    "collections": ["C"],
    "createdAt": "2026-12-20T00:00:00.000Z",
    "updatedAt": "2026-12-20T00:00:00.000Z"
  });
  value["sections"] = sections_json();
  value
}

/// Deck fixture `deck_json` (card 109 Tests).
fn deck_json() -> Value {
  json!({
    "id": "welcome",
    "kind": "presentation",
    "title": "Welcome",
    "sections": sections_json()
  })
}

/// Control state with the welcome presentation open (card 109 `pres_ctl()`).
fn pres_ctl() -> ControlState {
  let mut ctl = ControlState::new();
  ctl.active_deck = Some(serde_json::from_value(deck_json()).unwrap());
  ctl.active_presentation = Some(serde_json::from_value(pres_json("welcome", "Welcome")).unwrap());
  ctl.active_presentation_slug = Some("welcome".to_string());
  ctl
}

/// Puts the state in Show mode with the Template target, as each open case starts.
fn set_show(ctl: &mut ControlState) {
  ctl.mode = StudioMode::Show;
  ctl.edit_mode_target = EditModeTarget::Template;
}

#[test]
fn control_edit_mode_setters() {
  let mut ctl = ControlState::new();

  ctl.set_editing_template_id("lower");
  assert_eq!(ctl.editing_template_id, "lower");

  ctl.set_editing_slide_id(Some("zz"));
  assert_eq!(ctl.editing_slide_id.as_deref(), Some("zz"));
  ctl.set_editing_slide_id(None);
  assert_eq!(ctl.editing_slide_id, None);

  ctl.mode = StudioMode::Show;
  ctl.edit_mode_target = EditModeTarget::Slide;
  ctl.open_template_in_edit_mode("lower");
  assert_eq!(ctl.editing_template_id, "lower");
  assert_eq!(ctl.edit_mode_target, EditModeTarget::Template);
  assert_eq!(ctl.mode, StudioMode::Edit);
}

#[test]
fn control_edit_mode_target() {
  // Case 1: song deck, no flat slides.
  let mut ctl = ControlState::new();
  ctl.set_edit_mode_target(EditModeTarget::Slide);
  assert_eq!(ctl.edit_mode_target, EditModeTarget::Slide);
  assert_eq!(ctl.editing_slide_id, None);
  ctl.set_edit_mode_target(EditModeTarget::Template);
  assert_eq!(ctl.edit_mode_target, EditModeTarget::Template);
  assert_eq!(ctl.editing_slide_id, None);

  // Case 2: selected slide wins when nothing is being edited.
  let mut ctl = pres_ctl();
  ctl.selected_slide_index = Some(2);
  ctl.editing_slide_id = None;
  ctl.set_edit_mode_target(EditModeTarget::Slide);
  assert_eq!(ctl.editing_slide_id.as_deref(), Some("p3"));

  // Case 3: an existing editing slide that still exists is kept.
  let mut ctl = pres_ctl();
  ctl.selected_slide_index = Some(0);
  ctl.editing_slide_id = Some("p2".to_string());
  ctl.set_edit_mode_target(EditModeTarget::Slide);
  assert_eq!(ctl.editing_slide_id.as_deref(), Some("p2"));

  // Case 4: a missing editing slide falls back to the first slide when nothing is selected.
  let mut ctl = pres_ctl();
  ctl.selected_slide_index = None;
  ctl.editing_slide_id = Some("gone".to_string());
  ctl.set_edit_mode_target(EditModeTarget::Slide);
  assert_eq!(ctl.editing_slide_id.as_deref(), Some("p1"));
  ctl.selected_slide_index = Some(9);
  ctl.set_edit_mode_target(EditModeTarget::Slide);
  assert_eq!(ctl.editing_slide_id.as_deref(), Some("p1"));

  // Case 5: no sections left, so there is no slide to edit.
  let mut ctl = pres_ctl();
  ctl.active_deck.as_mut().unwrap().sections.clear();
  ctl.selected_slide_index = None;
  ctl.editing_slide_id = Some("x".to_string());
  ctl.set_edit_mode_target(EditModeTarget::Slide);
  assert_eq!(ctl.editing_slide_id, None);
}

#[test]
fn control_edit_mode_open_slide_editor() {
  // Case 1: slide already in the open presentation; no backend call.
  let be = FakeBackend::new();
  let mut ctl = pres_ctl();
  ctl.selected_slide_index = Some(2);
  ctl.editing_slide_id = None;
  set_show(&mut ctl);
  ctl.open_slide_editor(&be, None, Some("p2"));
  assert_eq!(ctl.editing_slide_id.as_deref(), Some("p2"));
  assert!(be.call_names().is_empty());
  assert_eq!(ctl.mode, StudioMode::Edit);
  assert_eq!(ctl.edit_mode_target, EditModeTarget::Slide);

  // Case 2: unknown slide id falls back to the selected slide.
  let be = FakeBackend::new();
  let mut ctl = pres_ctl();
  ctl.selected_slide_index = Some(2);
  set_show(&mut ctl);
  ctl.open_slide_editor(&be, None, Some("nope"));
  assert_eq!(ctl.editing_slide_id.as_deref(), Some("p3"));
  assert_eq!(ctl.mode, StudioMode::Edit);
  assert_eq!(ctl.edit_mode_target, EditModeTarget::Slide);

  // Case 3: no selection and no slide id falls back to the first slide.
  let be = FakeBackend::new();
  let mut ctl = pres_ctl();
  ctl.selected_slide_index = None;
  set_show(&mut ctl);
  ctl.open_slide_editor(&be, None, None);
  assert_eq!(ctl.editing_slide_id.as_deref(), Some("p1"));
  let mut ctl = pres_ctl();
  ctl.selected_slide_index = Some(9);
  set_show(&mut ctl);
  ctl.open_slide_editor(&be, None, None);
  assert_eq!(ctl.editing_slide_id.as_deref(), Some("p1"));

  // Case 4: same slug as the open presentation; no reload.
  let be = FakeBackend::new();
  let mut ctl = pres_ctl();
  ctl.selected_slide_index = Some(1);
  set_show(&mut ctl);
  ctl.open_slide_editor(&be, Some("welcome"), None);
  assert_eq!(ctl.editing_slide_id.as_deref(), Some("p2"));
  assert!(be.call_names().is_empty());
  assert_eq!(ctl.mode, StudioMode::Edit);
  assert_eq!(ctl.edit_mode_target, EditModeTarget::Slide);

  // Case 5: a different slug is loaded first.
  let be = FakeBackend::new();
  let mut notices = pres_json("notices", "Notices");
  notices["sections"] = json!([
    { "id": "n1", "label": "N", "type": "other", "slides": [{ "id": "q1", "lines": ["N"] }] }
  ]);
  be.ok("readPresentation", notices);
  let mut ctl = pres_ctl();
  ctl.selected_slide_index = Some(2);
  set_show(&mut ctl);
  ctl.open_slide_editor(&be, Some("notices"), Some("q1"));
  assert_eq!(be.call_names(), vec!["readPresentation"]);
  assert_eq!(ctl.active_presentation_slug.as_deref(), Some("notices"));
  assert_eq!(ctl.editing_slide_id.as_deref(), Some("q1"));
  assert_eq!(ctl.selected_slide_index, Some(0));

  // Case 6: song deck has no slides to edit.
  let be = FakeBackend::new();
  let mut ctl = ControlState::new();
  set_show(&mut ctl);
  ctl.open_slide_editor(&be, None, Some("ag-v1-1"));
  assert_eq!(ctl.editing_slide_id, None);

  // Case 7: the presentation fails to load; error toast, old presentation kept.
  let be = FakeBackend::new();
  be.fail("readPresentation", "NOT_FOUND", "nope");
  let mut ctl = pres_ctl();
  ctl.selected_slide_index = Some(2);
  set_show(&mut ctl);
  ctl.open_slide_editor(&be, Some("ghost"), Some("p2"));
  assert_eq!(ctl.toasts.toasts.len(), 1);
  let toast = &ctl.toasts.toasts[0];
  assert_eq!(format!("{:?}", toast.tone), "Error");
  assert_eq!(toast.title, "nope");
  assert_eq!(ctl.active_presentation_slug.as_deref(), Some("welcome"));
  assert_eq!(ctl.editing_slide_id.as_deref(), Some("p2"));
  assert_eq!(be.call_names(), vec!["readPresentation", "logError"]);

  // Case 7b: same failure with no slide id falls back to the selected slide.
  let be = FakeBackend::new();
  be.fail("readPresentation", "NOT_FOUND", "nope");
  let mut ctl = pres_ctl();
  ctl.selected_slide_index = Some(2);
  set_show(&mut ctl);
  ctl.open_slide_editor(&be, Some("ghost"), None);
  assert_eq!(ctl.editing_slide_id.as_deref(), Some("p3"));
}
