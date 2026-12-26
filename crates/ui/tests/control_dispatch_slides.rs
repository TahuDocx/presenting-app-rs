#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use presenting_core::content::{DeckItem, DeckItemKind, Presentation};
use presenting_ui::state::control::ControlState;
use serde_json::{Value, json};
use support::FakeBackend;

const PRES: &str = r#"{"schemaVersion":1,"slug":"welcome","title":"Welcome","tags":["t"],"collections":["C"],"sections":[{"id":"sec-1","label":"Main","type":"other","slides":[{"id":"p1","lines":["Hello"]},{"id":"p2","lines":["World"]}]},{"id":"sec-2","label":"More","type":"other","slides":[{"id":"p3","lines":["Three"]}]}],"createdAt":"2026-12-20T00:00:00.000Z","updatedAt":"2026-12-20T00:00:00.000Z"}"#;
const LIST: &str = r#"{"presentations":[{"slug":"welcome","title":"welcome","tags":[],"collections":[],"slideCount":3,"updatedAt":"2026-12-20T00:00:00.000Z"}],"corruptCount":0}"#;

fn deck_json() -> Value {
  let pres: Value = serde_json::from_str(PRES).unwrap();
  json!({
    "id": "pres-welcome",
    "kind": "presentation",
    "title": "Welcome",
    "sections": pres["sections"].clone()
  })
}

fn ctl() -> ControlState {
  let mut s = ControlState::new();
  let pres: Presentation = serde_json::from_str(PRES).unwrap();
  let deck: DeckItem = serde_json::from_value(deck_json()).unwrap();
  s.active_presentation = Some(pres);
  s.active_presentation_slug = Some("welcome".to_string());
  s.active_deck = Some(deck);
  s
}

fn be() -> FakeBackend {
  let be = FakeBackend::new();
  be.ok(
    "savePresentation",
    serde_json::from_str::<Value>(PRES).unwrap(),
  );
  be.ok(
    "listPresentations",
    serde_json::from_str::<Value>(LIST).unwrap(),
  );
  be
}

fn ids(call: &Value) -> Vec<(String, Vec<String>)> {
  call[0]["sections"]
    .as_array()
    .unwrap()
    .iter()
    .map(|sec| {
      (
        sec["id"].as_str().unwrap().to_string(),
        sec["slides"]
          .as_array()
          .unwrap()
          .iter()
          .map(|sl| sl["id"].as_str().unwrap().to_string())
          .collect(),
      )
    })
    .collect()
}

fn pair(sec: &str, slides: &[&str]) -> (String, Vec<String>) {
  (
    sec.to_string(),
    slides.iter().map(|s| s.to_string()).collect(),
  )
}

#[test]
fn control_dispatch_slides_reset() {
  let mut c = ctl();
  let be = be();
  c.reset_slide_to_template(&be, "p1");
  assert_eq!(be.call_names(), ["savePresentation", "listPresentations"]);
  assert_eq!(
    be.calls_to("savePresentation")[0][0]["sections"][0]["slides"][0],
    json!({"id":"p1","lines":["Hello"]})
  );
  assert_eq!(c.status_message, "Saved presentation: Welcome");

  let mut c = ctl();
  let be = be_fresh();
  c.library_lock.read_only = true;
  c.reset_slide_to_template(&be, "p1");
  assert!(be.call_names().is_empty());

  let mut c = ctl();
  let be = be_fresh();
  c.active_presentation = None;
  c.reset_slide_to_template(&be, "p1");
  assert!(be.call_names().is_empty());
}

fn be_fresh() -> FakeBackend {
  be()
}

#[test]
fn control_dispatch_slides_delete() {
  let mut c = ctl();
  let be1 = be();
  c.delete_presentation_slide(&be1, "p2");
  assert_eq!(be1.call_names(), ["savePresentation", "listPresentations"]);
  assert_eq!(
    ids(&be1.calls_to("savePresentation")[0]),
    vec![pair("sec-1", &["p1"]), pair("sec-2", &["p3"])]
  );
  assert_eq!(c.editing_slide_id.as_deref(), Some("p3"));

  let mut c = ctl();
  let be2 = be();
  c.delete_presentation_slide(&be2, "p3");
  assert_eq!(
    ids(&be2.calls_to("savePresentation")[0]),
    vec![pair("sec-1", &["p1", "p2"])]
  );
  assert_eq!(c.editing_slide_id.as_deref(), Some("p2"));

  let mut c = ctl();
  c.editing_slide_id = Some("keep".to_string());
  let be3 = FakeBackend::new();
  be3.fail("savePresentation", "IO_ERROR", "disk");
  c.delete_presentation_slide(&be3, "p2");
  assert_eq!(c.editing_slide_id.as_deref(), Some("keep"));
  assert_eq!(c.toasts.toasts.len(), 1);
  assert_eq!(format!("{:?}", c.toasts.toasts[0].tone), "Error");
  assert_eq!(c.toasts.toasts[0].title, "disk");

  let mut c = ctl();
  let be4 = be();
  c.library_lock.read_only = true;
  c.delete_presentation_slide(&be4, "p2");
  assert!(be4.call_names().is_empty());
  assert_eq!(c.editing_slide_id, None);

  let mut c = ctl();
  let be5 = be();
  c.active_deck.as_mut().unwrap().kind = DeckItemKind::Song;
  c.delete_presentation_slide(&be5, "p2");
  assert!(be5.call_names().is_empty());
  assert_eq!(c.editing_slide_id, None);

  let mut c = ctl();
  let be6 = be();
  let one: DeckItem = serde_json::from_value(json!({
    "id": "pres-welcome",
    "kind": "presentation",
    "title": "Welcome",
    "sections": [{"id":"sec-1","label":"Main","type":"other","slides":[{"id":"p1","lines":["Hello"]}]}]
  }))
  .unwrap();
  c.active_deck = Some(one);
  c.delete_presentation_slide(&be6, "p1");
  assert!(be6.call_names().is_empty());
  assert_eq!(c.editing_slide_id, None);

  let mut c = ctl();
  let be7 = be();
  c.active_deck = None;
  c.delete_presentation_slide(&be7, "p2");
  assert!(be7.call_names().is_empty());
  assert_eq!(c.editing_slide_id, None);
}
