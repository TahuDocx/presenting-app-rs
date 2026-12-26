#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use presenting_core::content::{DeckItem, Presentation};
use presenting_core::service::ServicePlaylist;
use presenting_ui::state::control::{ControlState, DangerAction, DangerConfirmRequest};
use serde_json::{Value, json};
use support::FakeBackend;

const PRES: &str = r#"{"schemaVersion":1,"slug":"welcome","title":"Welcome","tags":["t"],"collections":["C"],"sections":[{"id":"sec-1","label":"Main","type":"other","slides":[{"id":"p1","lines":["Hello"]},{"id":"p2","lines":["World"]}]},{"id":"sec-2","label":"More","type":"other","slides":[{"id":"p3","lines":["Three"]}]}],"createdAt":"2026-12-20T00:00:00.000Z","updatedAt":"2026-12-20T00:00:00.000Z"}"#;
const LIST: &str = r#"{"presentations":[{"slug":"welcome","title":"welcome","tags":[],"collections":[],"slideCount":3,"updatedAt":"2026-12-20T00:00:00.000Z"}],"corruptCount":0}"#;

fn req(title: &str, always_prompt: bool, action: DangerAction) -> DangerConfirmRequest {
  DangerConfirmRequest {
    title: title.to_string(),
    description: "d".to_string(),
    detail: None,
    confirm_label: "c".to_string(),
    cancel_label: None,
    always_prompt,
    action,
  }
}

fn ctl() -> ControlState {
  let mut s = ControlState::new();
  let pres: Presentation = serde_json::from_str(PRES).unwrap();
  let pres_json: Value = serde_json::from_str(PRES).unwrap();
  let deck: DeckItem = serde_json::from_value(json!({
    "id": "pres-welcome",
    "kind": "presentation",
    "title": "Welcome",
    "sections": pres_json["sections"].clone()
  }))
  .unwrap();
  s.active_presentation = Some(pres);
  s.active_presentation_slug = Some("welcome".to_string());
  s.active_deck = Some(deck);
  s
}

fn pl() -> ServicePlaylist {
  serde_json::from_value(json!({
    "schemaVersion": 1,
    "id": "pl1",
    "name": "Sunday",
    "createdAt": "2026-12-01T00:00:00.000Z",
    "updatedAt": "2026-12-01T00:00:00.000Z",
    "items": []
  }))
  .unwrap()
}

fn r1() -> ServicePlaylist {
  let mut p = pl();
  p.name = "Evening".to_string();
  p.updated_at = "2026-12-20T10:00:00.000Z".to_string();
  p
}

#[test]
fn control_dispatch_danger_request() {
  let be = FakeBackend::new();
  be.fail("removeMedia", "IO_ERROR", "x");
  let a = DangerAction::RemoveMedia {
    media_id: "m1".into(),
  };
  let mut c = ControlState::new();
  c.request_danger_confirm_and_run(&be, req("t", false, a.clone()));
  assert_eq!(
    c.pending_confirm.as_ref().map(|p| p.title.as_str()),
    Some("t")
  );
  assert!(be.call_names().is_empty());
  c.cancel_danger_confirm();

  c.settings.library.confirm_on_delete = false;
  c.request_danger_confirm_and_run(&be, req("t", false, a.clone()));
  assert_eq!(c.pending_confirm, None);
  assert_eq!(be.calls_to("removeMedia"), vec![json!(["m1"])]);

  c.request_danger_confirm_and_run(&be, req("t2", true, a));
  assert_eq!(
    c.pending_confirm.as_ref().map(|p| p.title.as_str()),
    Some("t2")
  );
  assert_eq!(be.calls_to("removeMedia").len(), 1);
}

#[test]
fn control_dispatch_danger_confirm_none() {
  let be = FakeBackend::new();
  let mut c = ControlState::new();
  assert!(!c.confirm_pending_danger(&be));
  assert!(be.call_names().is_empty());
}

#[test]
fn control_dispatch_danger_variants() {
  let rows: Vec<(DangerAction, &str, Value)> = vec![
    (
      DangerAction::RestoreBackup {
        zip_path: "C:/B/a.zip".into(),
      },
      "restoreBackup",
      json!(["C:/B/a.zip"]),
    ),
    (
      DangerAction::RemoveMedia {
        media_id: "m1".into(),
      },
      "removeMedia",
      json!(["m1"]),
    ),
    (
      DangerAction::DeletePlaylist { id: "pl1".into() },
      "deletePlaylist",
      json!(["pl1"]),
    ),
    (
      DangerAction::ResetShortcuts,
      "resetShortcuts",
      json!(["leftRight"]),
    ),
    (
      DangerAction::OverrideLibraryLock,
      "overrideLibraryLock",
      json!([]),
    ),
    (
      DangerAction::DeleteStageLayout { id: "lay1".into() },
      "deleteStageLayout",
      json!(["lay1"]),
    ),
  ];
  for (action, method, args) in rows {
    let mut c = ControlState::new();
    let be = FakeBackend::new();
    be.fail(method, "IO_ERROR", "x");
    c.pending_confirm = Some(req("t", false, action));
    assert!(c.confirm_pending_danger(&be), "{method}");
    assert_eq!(c.pending_confirm, None, "{method}");
    assert_eq!(be.calls_to(method), vec![args], "{method}");
    assert_eq!(c.toasts.toasts.len(), 1, "{method}");
    assert_eq!(
      format!("{:?}", c.toasts.toasts[0].tone),
      "Error",
      "{method}"
    );
    assert_eq!(c.toasts.toasts[0].title, "x", "{method}");
  }
}

#[test]
fn control_dispatch_danger_delete_slide() {
  let be = FakeBackend::new();
  let mut c = ControlState::new();
  c.run_danger_action(
    &be,
    DangerAction::DeleteSlide {
      slide_id: "ag-b-1".into(),
    },
  );
  let got: Vec<(String, Vec<String>)> = c
    .active_deck
    .as_ref()
    .unwrap()
    .sections
    .iter()
    .map(|s| {
      (
        s.id.clone(),
        s.slides.iter().map(|sl| sl.id.clone()).collect(),
      )
    })
    .collect();
  let want: Vec<(String, Vec<String>)> = vec![
    ("sec-verse-1", vec!["ag-v1-1", "ag-v1-2"]),
    ("sec-chorus", vec!["ag-c-1"]),
    ("sec-verse-2", vec!["ag-v2-1", "ag-v2-2"]),
    ("sec-bridge", vec![]),
  ]
  .into_iter()
  .map(|(id, v)| (id.to_string(), v.into_iter().map(String::from).collect()))
  .collect();
  assert_eq!(got, want);
  assert_eq!(c.active_slide_index, None);
  assert!(be.call_names().is_empty());
}

#[test]
fn control_dispatch_danger_presentation_slides() {
  let be = FakeBackend::new();
  be.ok(
    "savePresentation",
    serde_json::from_str::<Value>(PRES).unwrap(),
  );
  be.ok(
    "listPresentations",
    serde_json::from_str::<Value>(LIST).unwrap(),
  );
  let mut c = ctl();
  c.run_danger_action(
    &be,
    DangerAction::ResetSlideToTemplate {
      slide_id: "p1".into(),
    },
  );
  assert_eq!(be.calls_to("savePresentation").len(), 1);
  c.run_danger_action(
    &be,
    DangerAction::DeletePresentationSlide {
      slide_id: "p2".into(),
    },
  );
  assert_eq!(be.calls_to("savePresentation").len(), 2);
  assert_eq!(c.editing_slide_id.as_deref(), Some("p3"));
}

#[test]
fn control_dispatch_danger_close() {
  let be = FakeBackend::new();
  be.ok("savePlaylist", serde_json::to_value(r1()).unwrap());
  be.ok("confirmWindowClose", Value::Null);
  let mut c = ControlState::new();
  let mut night = pl();
  night.name = "Night".to_string();
  c.playlist_runtime.pending_save = Some(night);
  c.playlist_runtime.timer_due_at_ms = Some(1_001_500);
  c.request_app_close_prompt();
  let pending = c.pending_confirm.clone().unwrap();
  assert_eq!(pending.title, "Close Presenting App?");
  assert!(pending.always_prompt);
  assert_eq!(pending.action, DangerAction::CloseApp);
  assert!(be.call_names().is_empty());
  assert!(c.confirm_pending_danger(&be));
  assert_eq!(be.call_names(), ["savePlaylist", "confirmWindowClose"]);
  assert_eq!(be.calls_to("savePlaylist")[0][0]["name"], "Night");
  assert_eq!(c.playlist_runtime.pending_save, None);
  assert_eq!(c.playlist_runtime.timer_due_at_ms, None);

  let be = FakeBackend::new();
  be.ok("confirmWindowClose", Value::Null);
  let mut c = ControlState::new();
  c.request_app_close_prompt();
  assert!(c.confirm_pending_danger(&be));
  assert_eq!(be.call_names(), ["confirmWindowClose"]);

  let be = FakeBackend::new();
  be.fail("confirmWindowClose", "IO_ERROR", "no close");
  let mut c = ControlState::new();
  c.request_app_close_prompt();
  assert!(c.confirm_pending_danger(&be));
  assert_eq!(be.call_names(), ["confirmWindowClose"]);
  assert!(c.toasts.toasts.is_empty());
}
