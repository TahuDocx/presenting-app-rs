#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use presenting_core::types::{ShowState, Template, default_template};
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

/// Library templates `title-card` and `lower-third`, both cloned from `default_template()`.
fn library_templates() -> Vec<Template> {
  vec![
    Template {
      id: "title-card".to_string(),
      ..default_template()
    },
    Template {
      id: "lower-third".to_string(),
      ..default_template()
    },
  ]
}

#[test]
fn control_quick_slide_present() {
  let be = FakeBackend::new();
  let mut ctl = ControlState::new();
  ctl.templates = library_templates();
  ctl.open_quick_slide_modal();

  ctl.present_quick_slide(&be, "Welcome", "Line A\nLine B", None);

  assert!(!ctl.quick_slide_open);
  assert_eq!(ctl.status_message, "Quick Slide live: Welcome");
  assert_eq!(ctl.output.output_state.rev, 1);
  assert_eq!(
    ctl.output.output_state.content.lines,
    vec!["Welcome", "Line A", "Line B"]
  );
  assert_eq!(
    ctl.output.output_state.content.title.as_deref(),
    Some("Welcome")
  );
  assert_eq!(ctl.output.output_state.template.id, "title-card");
  assert_eq!(ctl.output.output_state.show_state, ShowState::Program);

  // An explicit template id wins over the library default.
  ctl.present_quick_slide(&be, "Welcome", "Line A\nLine B", Some("lower-third"));
  assert_eq!(ctl.output.output_state.template.id, "lower-third");

  // An unknown template id gives no template option, so the current template stays.
  ctl.present_quick_slide(&be, "Welcome", "Line A\nLine B", Some("missing"));
  assert_eq!(ctl.output.output_state.template.id, "lower-third");

  // Empty title and blank body: no output change, the modal stays open.
  let rev = ctl.output.output_state.rev;
  let status = ctl.status_message.clone();
  ctl.open_quick_slide_modal();
  ctl.present_quick_slide(&be, "   ", "   ", None);
  assert_eq!(ctl.output.output_state.rev, rev);
  assert_eq!(ctl.status_message, status);
  assert!(ctl.quick_slide_open);

  // Body only: the first body line is shown and the status uses it.
  ctl.present_quick_slide(&be, "", "Body only", None);
  assert_eq!(ctl.status_message, "Quick Slide live: Body only");
  assert_eq!(ctl.output.output_state.content.lines, vec!["Body only"]);
}

#[test]
fn control_quick_slide_save() {
  let be = FakeBackend::new();
  be.ok("createPresentation", pres("quick", "Welcome"));
  be.ok(
    "listPresentations",
    json!({"presentations": [psum("quick")], "corruptCount": 0}),
  );
  be.ok("readPresentation", pres("quick", "Welcome"));
  let mut ctl = ControlState::new();
  ctl.open_quick_slide_modal();

  let saved = ctl
    .save_quick_slide_as_presentation(&be, " Welcome ", " Line A ", Some("lower-third"))
    .expect("saved");

  assert_eq!(saved.slug, "quick");
  assert!(!ctl.quick_slide_open);
  assert_eq!(
    be.calls_to("createPresentation"),
    vec![json!([{
      "title": "Welcome",
      "tags": ["Quick Slide"],
      "defaultTemplate": "lower-third",
      "slides": [{
        "sectionLabel": "Quick Slide",
        "title": "Welcome",
        "body": "Line A"
      }]
    }])]
  );

  // Empty title: the first body line becomes the presentation title; no default template;
  // no slide title; an empty template id is treated as none.
  let be_body = FakeBackend::new();
  be_body.ok("createPresentation", pres("body", "Body"));
  be_body.ok(
    "listPresentations",
    json!({"presentations": [psum("body")], "corruptCount": 0}),
  );
  be_body.ok("readPresentation", pres("body", "Body"));
  ctl.save_quick_slide_as_presentation(&be_body, "", "Body", Some(""));
  assert_eq!(
    be_body.calls_to("createPresentation"),
    vec![json!([{
      "title": "Body",
      "tags": ["Quick Slide"],
      "slides": [{
        "sectionLabel": "Quick Slide",
        "body": "Body"
      }]
    }])]
  );

  // Blank title and blank body: None, no backend call.
  let be_empty = FakeBackend::new();
  let result = ctl.save_quick_slide_as_presentation(&be_empty, "", " ", None);
  assert!(result.is_none());
  assert!(be_empty.call_names().is_empty());

  // Create fails: None, the modal stays open, an error toast is added.
  let failing = FakeBackend::new();
  failing.fail("createPresentation", "IO_ERROR", "Disk full");
  ctl.open_quick_slide_modal();
  let result = ctl.save_quick_slide_as_presentation(&failing, "Welcome", "Line A", None);
  assert!(result.is_none());
  assert!(ctl.quick_slide_open);
  assert_eq!(
    format!("{:?}", ctl.toasts.toasts.last().unwrap().tone),
    "Error"
  );
}
