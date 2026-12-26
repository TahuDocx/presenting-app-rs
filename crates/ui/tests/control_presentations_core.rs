#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use presenting_core::content::DeckItemKind;
use presenting_core::library_types::{CreatePresentationInput, SavePresentationInput};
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

/// `(section id, slide ids)` for every section of the active deck.
fn section_ids(ctl: &ControlState) -> Vec<(String, Vec<String>)> {
  ctl
    .active_deck
    .as_ref()
    .unwrap()
    .sections
    .iter()
    .map(|sec| {
      (
        sec.id.clone(),
        sec.slides.iter().map(|slide| slide.id.clone()).collect(),
      )
    })
    .collect()
}

#[test]
fn control_presentations_core_load() {
  let be = FakeBackend::new();
  be.ok(
    "listPresentations",
    json!({"presentations": [psum("welcome"), psum("notices")], "corruptCount": 1}),
  );
  let mut ctl = ControlState::new();

  ctl.load_presentations(&be);

  let slugs: Vec<&str> = ctl.presentations.iter().map(|p| p.slug.as_str()).collect();
  assert_eq!(slugs, vec!["welcome", "notices"]);
  assert_eq!(ctl.toasts.toasts.len(), 1);
  let toast = &ctl.toasts.toasts[0];
  assert_eq!(format!("{:?}", toast.tone), "Warning");
  assert_eq!(toast.title, "1 presentation file(s) flagged");
  assert_eq!(
    toast.detail.as_deref(),
    Some("Corrupt presentation entries were skipped without blocking the library.")
  );

  // Failure on a fresh backend: the list is kept and an error toast is added.
  let failing = FakeBackend::new();
  failing.fail("listPresentations", "IO_ERROR", "Disk gone");
  ctl.load_presentations(&failing);

  assert_eq!(ctl.presentations.len(), 2);
  assert_eq!(ctl.toasts.toasts.len(), 2);
  assert_eq!(format!("{:?}", ctl.toasts.toasts[1].tone), "Error");
}

#[test]
fn control_presentations_core_select() {
  let be = FakeBackend::new();
  let mut welcome = pres("welcome", "Welcome");
  welcome["defaultTemplate"] = json!("title-card");
  be.ok("readPresentation", welcome);
  let mut ctl = ControlState::new();
  ctl.active_song_slug = Some("grace".to_string());
  ctl.active_slide_index = Some(4);

  ctl.select_presentation(&be, "welcome", false);

  assert_eq!(ctl.active_song_slug, None);
  assert_eq!(ctl.active_presentation_slug.as_deref(), Some("welcome"));
  assert_eq!(
    ctl.active_template_override_id.as_deref(),
    Some("title-card")
  );
  assert_eq!(ctl.active_slide_index, None);
  assert_eq!(ctl.selected_slide_index, Some(0));
  assert_eq!(ctl.status_message, "Loaded: Welcome");
  let deck = ctl.active_deck.as_ref().unwrap();
  assert_eq!(deck.id, "presentation:welcome");
  assert!(matches!(deck.kind, DeckItemKind::Presentation));
  assert_eq!(
    section_ids(&ctl),
    vec![(
      "sec-1".to_string(),
      vec!["p1".to_string(), "p2".to_string()]
    )]
  );

  // Failure on a fresh backend: state unchanged, error toast added.
  let failing = FakeBackend::new();
  failing.fail("readPresentation", "NOT_FOUND", "nope");
  ctl.select_presentation(&failing, "missing", false);

  assert_eq!(ctl.active_song_slug, None);
  assert_eq!(ctl.active_presentation_slug.as_deref(), Some("welcome"));
  assert_eq!(ctl.status_message, "Loaded: Welcome");
  assert_eq!(ctl.toasts.toasts.len(), 1);
  assert_eq!(format!("{:?}", ctl.toasts.toasts[0].tone), "Error");
}

#[test]
fn control_presentations_core_create() {
  let be = FakeBackend::new();
  be.ok("createPresentation", pres("new-one", "New One"));
  be.ok(
    "listPresentations",
    json!({"presentations": [psum("new-one")], "corruptCount": 0}),
  );
  be.ok("readPresentation", pres("new-one", "New One"));
  let mut ctl = ControlState::new();
  ctl.new_presentation_modal_open = true;
  let input = CreatePresentationInput {
    title: "New One".to_string(),
    ..CreatePresentationInput::default()
  };

  let created = ctl.create_presentation(&be, &input).expect("created");

  assert_eq!(created.slug, "new-one");
  assert_eq!(ctl.active_presentation_slug.as_deref(), Some("new-one"));
  assert!(!ctl.new_presentation_modal_open);
  assert_eq!(ctl.status_message, "Created presentation: New One");
  assert_eq!(
    be.call_names(),
    [
      "createPresentation",
      "listPresentations",
      "readPresentation"
    ]
  );

  // Failure on a fresh backend: None returned and an error toast added.
  let failing = FakeBackend::new();
  failing.fail("createPresentation", "IO_ERROR", "Disk full");
  let result = ctl.create_presentation(&failing, &input);

  assert!(result.is_none());
  assert_eq!(ctl.toasts.toasts.len(), 1);
  assert_eq!(format!("{:?}", ctl.toasts.toasts[0].tone), "Error");
}

#[test]
fn control_presentations_core_save() {
  let be = FakeBackend::new();
  let mut saved = pres("new-one", "New One v2");
  saved["defaultTemplate"] = json!("lower-third");
  be.ok("savePresentation", saved);
  be.ok(
    "listPresentations",
    json!({"presentations": [psum("new-one")], "corruptCount": 0}),
  );
  let mut ctl = ControlState::new();
  ctl.active_presentation_slug = Some("new-one".to_string());
  ctl.active_presentation = Some(serde_json::from_value(pres("new-one", "New One")).unwrap());
  let input = SavePresentationInput {
    slug: "new-one".to_string(),
    title: "New One v2".to_string(),
    default_template: Some("lower-third".to_string()),
    ..SavePresentationInput::default()
  };

  let out = ctl.save_presentation(&be, &input).expect("saved");

  assert_eq!(out.title, "New One v2");
  assert_eq!(
    ctl.active_template_override_id.as_deref(),
    Some("lower-third")
  );
  assert_eq!(ctl.status_message, "Saved presentation: New One v2");
  assert_eq!(
    ctl.active_presentation.as_ref().unwrap().title,
    "New One v2"
  );
  assert_eq!(be.call_names(), ["savePresentation", "listPresentations"]);

  // Saving a different slug leaves status and the active presentation untouched.
  // Both replies are queued before the first call (the second call pops the first).
  let other_be = FakeBackend::new();
  other_be.ok("savePresentation", pres("new-one", "New One v3"));
  other_be.ok("savePresentation", pres("other", "Other"));
  other_be.ok(
    "listPresentations",
    json!({"presentations": [psum("other")], "corruptCount": 0}),
  );
  let other_input = SavePresentationInput {
    slug: "other".to_string(),
    title: "Other".to_string(),
    ..SavePresentationInput::default()
  };
  ctl.save_presentation(
    &other_be,
    &SavePresentationInput {
      slug: "new-one".to_string(),
      title: "New One v3".to_string(),
      ..SavePresentationInput::default()
    },
  );
  let status_before = ctl.status_message.clone();
  let out_other = ctl
    .save_presentation(&other_be, &other_input)
    .expect("saved");

  assert_eq!(out_other.slug, "other");
  assert_eq!(ctl.status_message, status_before);
  assert_eq!(
    ctl.active_presentation.as_ref().unwrap().title,
    "New One v3"
  );

  // Failure on a fresh backend: None returned and an error toast added.
  let failing = FakeBackend::new();
  failing.fail("savePresentation", "IO_ERROR", "Disk full");
  let result = ctl.save_presentation(&failing, &input);

  assert!(result.is_none());
  assert_eq!(
    format!("{:?}", ctl.toasts.toasts.last().unwrap().tone),
    "Error"
  );
}
