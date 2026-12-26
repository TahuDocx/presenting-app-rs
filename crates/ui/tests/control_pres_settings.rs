#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use presenting_core::content::{Section, Slide};
use presenting_core::settings::MachineSettings;
use presenting_core::slide_elements::{ElementsPatch, SlideOverridePatch};
use presenting_core::types::default_template;
use presenting_core::workspace::TemplateContentType;
use presenting_ui::state::control::ControlState;
use serde_json::{Value, json};
use support::FakeBackend;

fn pres_json(slug: &str, title: &str) -> Value {
  json!({
    "schemaVersion": 1,
    "slug": slug,
    "title": title,
    "tags": ["t"],
    "collections": ["C"],
    "sections": [
      {"id": "sec-1", "label": "Main", "type": "other", "slides": [
        {"id": "p1", "lines": ["Hello"]},
        {"id": "p2", "lines": ["World"]}
      ]},
      {"id": "sec-2", "label": "More", "type": "other", "slides": [
        {"id": "p3", "lines": ["Three"]}
      ]}
    ],
    "createdAt": "2026-12-20T00:00:00.000Z",
    "updatedAt": "2026-12-20T00:00:00.000Z"
  })
}

fn list_json() -> Value {
  json!({
    "presentations": [{
      "slug": "welcome", "title": "welcome", "tags": [], "collections": [],
      "slideCount": 3, "updatedAt": "2026-12-20T00:00:00.000Z"
    }],
    "corruptCount": 0
  })
}

fn active_ctl(slug: &str) -> ControlState {
  let mut ctl = ControlState::new();
  ctl.active_presentation = Some(serde_json::from_value(pres_json(slug, "Welcome")).unwrap());
  ctl.active_presentation_slug = Some(slug.to_string());
  ctl
}

fn lines_patch(lines: &[&str]) -> SlideOverridePatch {
  SlideOverridePatch {
    lines: Some(lines.iter().map(|s| (*s).to_string()).collect()),
    ..SlideOverridePatch::default()
  }
}

fn save_arg(be: &FakeBackend, i: usize) -> Value {
  be.calls_to("savePresentation")[i][0].clone()
}

fn only_error_toast(ctl: &ControlState, title: &str) {
  assert_eq!(ctl.toasts.toasts.len(), 1);
  assert_eq!(format!("{:?}", ctl.toasts.toasts[0].tone), "Error");
  assert_eq!(ctl.toasts.toasts[0].title, title);
}

fn other_be() -> FakeBackend {
  let be = FakeBackend::new();
  let mut read = pres_json("welcome", "Welcome");
  read["defaultTemplate"] = json!("lower-third");
  be.ok("readPresentation", read);
  be.ok("savePresentation", pres_json("welcome", "Welcome"));
  be.ok("listPresentations", list_json());
  be
}

#[test]
fn control_pres_settings_override() {
  let mut ctl = active_ctl("welcome");
  ctl.status_message = "S".to_string();
  let be = FakeBackend::new();
  be.ok("savePresentation", pres_json("welcome", "Welcome"));
  be.ok("listPresentations", list_json());

  let saved =
    ctl.save_presentation_slide_override(&be, "welcome", "p2", &lines_patch(&["Changed"]));
  assert_eq!(saved.unwrap().slug, "welcome");
  assert_eq!(
    save_arg(&be, 0),
    json!({
      "slug": "welcome", "title": "Welcome", "tags": ["t"], "collections": ["C"],
      "sections": [
        {"id": "sec-1", "label": "Main", "type": "other", "slides": [
          {"id": "p1", "lines": ["Hello"]},
          {"id": "p2", "lines": ["Changed"]}
        ]},
        {"id": "sec-2", "label": "More", "type": "other", "slides": [
          {"id": "p3", "lines": ["Three"]}
        ]}
      ]
    })
  );
  assert_eq!(
    be.call_names(),
    vec!["savePresentation", "listPresentations"]
  );
  assert_eq!(ctl.status_message, "Saved presentation: Welcome");

  let reset = SlideOverridePatch {
    elements: ElementsPatch::Reset,
    lines: None,
  };
  ctl.save_presentation_slide_override(&be, "welcome", "p1", &reset);
  assert_eq!(
    save_arg(&be, 1)["sections"][0]["slides"][0],
    json!({"id": "p1", "lines": ["Hello"]})
  );

  let set = SlideOverridePatch {
    elements: ElementsPatch::Set(vec![default_template().elements[0].clone()]),
    lines: None,
  };
  ctl.save_presentation_slide_override(&be, "welcome", "p1", &set);
  let slide = save_arg(&be, 2)["sections"][0]["slides"][0].clone();
  assert_eq!(slide["elements"].as_array().unwrap().len(), 1);
  assert_eq!(slide["lines"], json!(["Hello"]));

  ctl.save_presentation_slide_override(&be, "welcome", "none", &lines_patch(&["x"]));
  let slides = save_arg(&be, 3)["sections"][0]["slides"].clone();
  assert_eq!(slides[0]["lines"], json!(["Hello"]));
  assert_eq!(slides[1]["lines"], json!(["World"]));

  // Not the active presentation: read first.
  let mut ctl = active_ctl("other");
  let be = other_be();
  let saved = ctl.save_presentation_slide_override(&be, "welcome", "p1", &lines_patch(&["x"]));
  assert!(saved.is_some());
  assert_eq!(
    be.call_names(),
    vec!["readPresentation", "savePresentation", "listPresentations"]
  );
  let arg = save_arg(&be, 0);
  assert_eq!(arg["defaultTemplate"], "lower-third");
  assert_eq!(arg["tags"], json!(["t"]));
  assert_eq!(arg["collections"], json!(["C"]));
  assert_eq!(arg["title"], "Welcome");

  // Read fails.
  let mut ctl = active_ctl("other");
  let be = FakeBackend::new();
  be.fail("readPresentation", "IO_ERROR", "x");
  let saved = ctl.save_presentation_slide_override(&be, "welcome", "p1", &lines_patch(&["x"]));
  assert!(saved.is_none());
  only_error_toast(&ctl, "Presentation \"welcome\" not found.");
  assert_eq!(be.call_names(), vec!["readPresentation", "logError"]);

  // Save fails.
  let mut ctl = active_ctl("welcome");
  let be = FakeBackend::new();
  be.fail("savePresentation", "IO_ERROR", "disk");
  let saved = ctl.save_presentation_slide_override(&be, "welcome", "p1", &lines_patch(&["x"]));
  assert!(saved.is_none());
  only_error_toast(&ctl, "disk");
}

#[test]
fn control_pres_settings_sections() {
  let secs = vec![Section {
    id: "s9".into(),
    label: "Nine".into(),
    section_type: "other".into(),
    slides: vec![Slide {
      id: "n9".into(),
      lines: vec!["9".into()],
      ..Slide::default()
    }],
  }];

  let mut ctl = active_ctl("welcome");
  let be = FakeBackend::new();
  be.ok("savePresentation", pres_json("welcome", "Welcome"));
  be.ok("listPresentations", list_json());
  let saved = ctl.save_presentation_sections(&be, "welcome", secs.clone());
  assert_eq!(saved.unwrap().slug, "welcome");
  assert_eq!(
    save_arg(&be, 0),
    json!({
      "slug": "welcome", "title": "Welcome", "tags": ["t"], "collections": ["C"],
      "sections": [
        {"id": "s9", "label": "Nine", "type": "other", "slides": [{"id": "n9", "lines": ["9"]}]}
      ]
    })
  );

  let mut ctl = active_ctl("other");
  let be = other_be();
  ctl.save_presentation_sections(&be, "welcome", secs.clone());
  assert_eq!(
    be.call_names(),
    vec!["readPresentation", "savePresentation", "listPresentations"]
  );
  let arg = save_arg(&be, 0);
  assert_eq!(arg["defaultTemplate"], "lower-third");
  assert_eq!(arg["sections"].as_array().unwrap().len(), 1);

  let mut ctl = active_ctl("other");
  let be = FakeBackend::new();
  be.fail("readPresentation", "IO_ERROR", "x");
  assert!(
    ctl
      .save_presentation_sections(&be, "welcome", secs)
      .is_none()
  );
  only_error_toast(&ctl, "Presentation \"welcome\" not found.");
  assert_eq!(be.call_names(), vec!["readPresentation", "logError"]);
}

#[test]
fn control_pres_settings_default_template() {
  let mut ctl = ControlState::new();
  assert_eq!(ctl.settings.library.default_templates.song, "default-song");
  assert_eq!(
    ctl.settings.library.default_templates.scripture,
    "default-scripture"
  );
  assert_eq!(
    ctl.settings.library.default_templates.presentation,
    "title-card"
  );
  assert_eq!(
    ctl.settings.library.default_templates.media_text,
    "lower-third"
  );
  let be = FakeBackend::new();
  be.ok(
    "saveLibrarySettings",
    serde_json::to_value(&ctl.settings.library).unwrap(),
  );

  ctl.set_default_template(&be, TemplateContentType::Scripture, "b");
  assert_eq!(
    be.calls_to("saveLibrarySettings"),
    vec![json!([{"defaultTemplates": {
      "song": "default-song", "scripture": "b",
      "presentation": "title-card", "mediaText": "lower-third"
    }}])]
  );
  assert_eq!(ctl.settings.library.default_templates.scripture, "b");
  assert_eq!(ctl.status_message, "Set default scripture template");

  ctl.set_default_template(&be, TemplateContentType::MediaText, "a");
  let last = be.calls_to("saveLibrarySettings").last().unwrap().clone();
  assert_eq!(last[0]["defaultTemplates"]["mediaText"], "a");
  assert_eq!(last[0]["defaultTemplates"]["scripture"], "b");
  assert_eq!(ctl.status_message, "Set default mediaText template");

  let be = FakeBackend::new();
  be.fail("saveLibrarySettings", "IO_ERROR", "x");
  ctl.status_message = "S".to_string();
  ctl.toasts.clear_toasts();
  ctl.set_default_template(&be, TemplateContentType::Song, "zz");
  only_error_toast(&ctl, "x");
  assert_eq!(ctl.status_message, "S");
  assert_eq!(ctl.settings.library.default_templates.song, "zz");
}

#[test]
fn control_pres_settings_safe_area() {
  let mut ctl = ControlState::new();
  let be = FakeBackend::new();
  be.ok(
    "saveMachineSettings",
    serde_json::to_value(MachineSettings::default()).unwrap(),
  );
  let rev = ctl.output.output_state.rev;
  ctl.set_safe_area_pct(&be, 7.5);
  assert_eq!(
    be.calls_to("saveMachineSettings")[0],
    json!([{"safeAreaPct": 7.5}])
  );
  assert_eq!(ctl.output.output_state.safe_area_pct, Some(7.5));
  assert_eq!(ctl.settings.machine.safe_area_pct, 7.5);
  assert_eq!(ctl.output.output_state.rev, rev + 1);

  ctl.set_safe_area_pct(&be, 40.0);
  assert_eq!(
    be.calls_to("saveMachineSettings").last().unwrap().clone(),
    json!([{"safeAreaPct": 15.0}])
  );
  assert_eq!(ctl.output.output_state.safe_area_pct, Some(15.0));

  ctl.set_safe_area_pct(&be, -3.0);
  assert_eq!(
    be.calls_to("saveMachineSettings").last().unwrap().clone(),
    json!([{"safeAreaPct": 0.0}])
  );
  assert_eq!(ctl.output.output_state.safe_area_pct, Some(0.0));

  ctl.set_safe_area_pct(&be, f64::NAN);
  assert_eq!(
    be.calls_to("saveMachineSettings").last().unwrap().clone(),
    json!([{"safeAreaPct": 0.0}])
  );
  assert_eq!(ctl.output.output_state.safe_area_pct, Some(0.0));

  let mut ctl = ControlState::new();
  let be = FakeBackend::new();
  be.fail("saveMachineSettings", "IO_ERROR", "x");
  let rev = ctl.output.output_state.rev;
  ctl.set_safe_area_pct(&be, 9.0);
  only_error_toast(&ctl, "x");
  assert_eq!(ctl.output.output_state.safe_area_pct, Some(0.0));
  assert_eq!(ctl.output.output_state.rev, rev);
  assert_eq!(ctl.settings.machine.safe_area_pct, 9.0);
}
