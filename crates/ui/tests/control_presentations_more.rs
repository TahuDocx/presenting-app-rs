#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use presenting_core::content::{Presentation, PresentationSummary};
use presenting_core::settings::MachineSettings;
use presenting_ui::state::control::ControlState;
use serde_json::{Value, json};
use support::FakeBackend;

/// React `pres(slug, title)` fixture (card 094 Tests).
fn pres(slug: &str, title: &str) -> Value {
  json!({
    "schemaVersion": 1,
    "slug": slug,
    "title": title,
    "tags": [],
    "collections": [],
    "sections": [{
      "id": "sec-1",
      "label": "Main",
      "type": "other",
      "slides": [
        { "id": "p1", "lines": ["Hello"] },
        { "id": "p2", "lines": ["World"] }
      ]
    }],
    "createdAt": "2026-12-20T00:00:00.000Z",
    "updatedAt": "2026-12-20T00:00:00.000Z"
  })
}

/// React `psum(slug)` summary fixture (card 094 Tests).
fn psum(slug: &str) -> Value {
  json!({
    "slug": slug,
    "title": slug,
    "tags": [],
    "collections": [],
    "slideCount": 2,
    "updatedAt": "2026-12-20T00:00:00.000Z"
  })
}

/// Summary parsed from the `psum` fixture.
fn summary(slug: &str) -> PresentationSummary {
  serde_json::from_value(psum(slug)).unwrap()
}

/// Presentation parsed from the `pres` fixture.
fn presentation(slug: &str, title: &str) -> Presentation {
  serde_json::from_value(pres(slug, title)).unwrap()
}

/// A state with `welcome` read, selected and active (deck set, status `Loaded: Welcome`).
fn state_with_active_welcome() -> ControlState {
  let setup = FakeBackend::new();
  setup.ok("readPresentation", pres("welcome", "Welcome"));
  let mut ctl = ControlState::new();
  ctl.select_presentation(&setup, "welcome", false);
  ctl
}

#[test]
fn control_presentations_more_duplicate() {
  let be = FakeBackend::new();
  be.ok(
    "duplicatePresentation",
    pres("new-one-copy", "New One (Copy)"),
  );
  be.ok(
    "listPresentations",
    json!({"presentations": [psum("new-one-copy")], "corruptCount": 0}),
  );
  let mut ctl = ControlState::new();

  ctl.duplicate_presentation(&be, "new-one");

  assert_eq!(ctl.status_message, "Duplicated: New One (Copy)");
  assert_eq!(
    be.call_names(),
    ["duplicatePresentation", "listPresentations"]
  );

  // Failure on a fresh backend: status unchanged and an error toast added.
  let failing = FakeBackend::new();
  failing.fail("duplicatePresentation", "IO_ERROR", "Disk full");
  let before = ctl.status_message.clone();
  ctl.duplicate_presentation(&failing, "new-one");

  assert_eq!(ctl.status_message, before);
  assert_eq!(ctl.toasts.toasts.len(), 1);
  assert_eq!(format!("{:?}", ctl.toasts.toasts[0].tone), "Error");
}

#[test]
fn control_presentations_more_delete() {
  // Deleting the active presentation clears slug, presentation, deck and indexes.
  let mut ctl = state_with_active_welcome();
  let be = FakeBackend::new();
  be.ok("deletePresentation", Value::Null);
  be.ok(
    "listPresentations",
    json!({"presentations": [], "corruptCount": 0}),
  );

  ctl.delete_presentation(&be, "welcome");

  assert_eq!(ctl.active_presentation_slug, None);
  assert!(ctl.active_presentation.is_none());
  assert!(ctl.active_deck.is_none());
  assert_eq!(ctl.active_slide_index, None);
  assert_eq!(ctl.selected_slide_index, None);
  assert_eq!(ctl.status_message, "Deleted presentation");
  assert_eq!(be.call_names(), ["deletePresentation", "listPresentations"]);

  // Deleting another presentation keeps the active slug and deck.
  let mut ctl = state_with_active_welcome();
  let be = FakeBackend::new();
  be.ok("deletePresentation", Value::Null);
  be.ok(
    "listPresentations",
    json!({"presentations": [psum("welcome")], "corruptCount": 0}),
  );

  ctl.delete_presentation(&be, "notices");

  assert_eq!(ctl.active_presentation_slug.as_deref(), Some("welcome"));
  assert!(ctl.active_deck.is_some());
  assert_eq!(ctl.status_message, "Deleted presentation");

  // Failure on a fresh backend: status unchanged and an error toast added.
  let failing = FakeBackend::new();
  failing.fail("deletePresentation", "IO_ERROR", "Disk full");
  let before = ctl.status_message.clone();
  ctl.delete_presentation(&failing, "welcome");

  assert_eq!(ctl.status_message, before);
  assert_eq!(ctl.toasts.toasts.len(), 1);
  assert_eq!(format!("{:?}", ctl.toasts.toasts[0].tone), "Error");
}

#[test]
fn control_presentations_more_collections() {
  let mut ctl = ControlState::new();
  ctl.presentations = vec![summary("keep"), summary("welcome")];
  ctl.active_presentation_slug = Some("keep".to_string());
  ctl.active_presentation = Some(presentation("keep", "Keep"));
  let be = FakeBackend::new();
  let mut saved = pres("keep", "Keep");
  saved["collections"] = json!(["Youth"]);
  be.ok("setPresentationCollections", saved);

  ctl.set_presentation_collections(&be, "keep", &["Youth".to_string()]);

  let keep = ctl.presentations.iter().find(|p| p.slug == "keep").unwrap();
  let welcome = ctl
    .presentations
    .iter()
    .find(|p| p.slug == "welcome")
    .unwrap();
  assert_eq!(keep.collections, vec!["Youth".to_string()]);
  assert!(welcome.collections.is_empty());
  assert_eq!(
    ctl.active_presentation.as_ref().unwrap().collections,
    vec!["Youth".to_string()]
  );

  // Failure on a fresh backend: collections unchanged and an error toast added.
  let failing = FakeBackend::new();
  failing.fail("setPresentationCollections", "IO_ERROR", "Disk full");
  ctl.set_presentation_collections(&failing, "keep", &["Other".to_string()]);

  let keep = ctl.presentations.iter().find(|p| p.slug == "keep").unwrap();
  assert_eq!(keep.collections, vec!["Youth".to_string()]);
  assert_eq!(ctl.toasts.toasts.len(), 1);
  assert_eq!(format!("{:?}", ctl.toasts.toasts[0].tone), "Error");
}

#[test]
fn control_presentations_more_reveal_convert() {
  // Reveal failure adds an error toast.
  let mut ctl = ControlState::new();
  let failing = FakeBackend::new();
  failing.fail("revealPresentation", "IO_ERROR", "no shell");
  ctl.reveal_presentation(&failing, "welcome");

  assert_eq!(ctl.toasts.toasts.len(), 1);
  assert_eq!(format!("{:?}", ctl.toasts.toasts[0].tone), "Error");

  // Convert success opens the new presentation on the presentations tab.
  let be = FakeBackend::new();
  be.ok("convertSongToPresentation", pres("grace-slides", "Grace"));
  be.ok(
    "listPresentations",
    json!({"presentations": [psum("grace-slides")], "corruptCount": 0}),
  );
  be.ok("readPresentation", pres("grace-slides", "Grace"));
  let mut machine = serde_json::to_value(MachineSettings::default()).unwrap();
  machine["workspaceLayout"]["activeBottomTab"] = json!("presentations");
  be.ok("saveMachineSettings", machine);
  let mut ctl = ControlState::new();

  let converted = ctl.convert_song_to_presentation(&be, "grace");

  let converted = converted.expect("converted");
  assert_eq!(converted.slug, "grace-slides");
  assert_eq!(
    ctl.active_presentation_slug.as_deref(),
    Some("grace-slides")
  );
  assert_eq!(ctl.status_message, "Converted to presentation: Grace");
  assert_eq!(
    ctl.settings.machine.workspace_layout.active_bottom_tab,
    "presentations"
  );
  assert_eq!(
    be.call_names(),
    [
      "convertSongToPresentation",
      "listPresentations",
      "readPresentation",
      "saveMachineSettings"
    ]
  );

  // Convert failure returns None and adds an error toast.
  let failing = FakeBackend::new();
  failing.fail("convertSongToPresentation", "IO_ERROR", "Disk full");
  let result = ctl.convert_song_to_presentation(&failing, "grace");

  assert!(result.is_none());
  assert_eq!(
    format!("{:?}", ctl.toasts.toasts.last().unwrap().tone),
    "Error"
  );
}

#[test]
fn control_presentations_more_modals() {
  let mut ctl = ControlState::new();

  ctl.open_new_presentation_modal();
  assert!(ctl.new_presentation_modal_open);
  ctl.close_new_presentation_modal();
  assert!(!ctl.new_presentation_modal_open);

  ctl.open_quick_slide_modal();
  assert!(ctl.quick_slide_open);
  ctl.close_quick_slide_modal();
  assert!(!ctl.quick_slide_open);
}
