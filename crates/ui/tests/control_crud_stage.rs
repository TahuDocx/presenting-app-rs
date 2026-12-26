#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use presenting_core::types::{StageLayout, default_stage_layout};
use presenting_ui::state::control::ControlState;
use serde_json::{Value, json};
use support::FakeBackend;

fn lay(id: &str, name: &str) -> StageLayout {
  StageLayout {
    id: id.to_string(),
    name: name.to_string(),
    ..default_stage_layout()
  }
}

fn jl(l: &StageLayout) -> Value {
  serde_json::to_value(l).unwrap()
}

fn ids(ctl: &ControlState) -> Vec<String> {
  ctl.stage_layouts.iter().map(|l| l.id.clone()).collect()
}

fn out_id(ctl: &ControlState) -> Option<String> {
  ctl
    .output
    .output_state
    .stage_layout
    .as_ref()
    .map(|l| l.id.clone())
}

fn assert_one_error_toast(ctl: &ControlState) {
  assert_eq!(ctl.toasts.toasts.len(), 1);
  assert_eq!(format!("{:?}", ctl.toasts.toasts[0].tone), "Error");
  assert_eq!(ctl.toasts.toasts[0].title, "x");
}

fn abc() -> ControlState {
  let mut ctl = ControlState::new();
  ctl.stage_layouts = vec![lay("a", "A"), lay("b", "B"), lay("c", "C")];
  ctl
}

#[test]
fn control_crud_stage_create() {
  let mut ctl = ControlState::new();
  ctl.now_ms = 1_766_400_000_000;
  let be = FakeBackend::new();
  be.ok(
    "saveStageLayout",
    jl(&lay("sunday-stage-abcd", "Sunday Stage")),
  );

  let created = ctl
    .create_stage_layout(&be, Some("  Sunday Stage  "))
    .unwrap();
  assert_eq!(created.id, "sunday-stage-abcd");
  let arg = be.calls_to("saveStageLayout")[0][0].clone();
  assert_eq!(arg["id"], "sunday-stage-yayo");
  assert_eq!(arg["name"], "Sunday Stage");
  assert_eq!(arg["schemaVersion"], 1);
  assert_eq!(arg["items"].as_array().unwrap().len(), 6);
  assert_eq!(ids(&ctl), vec!["default-stage", "sunday-stage-abcd"]);
  assert_eq!(ctl.active_stage_layout_id, "sunday-stage-abcd");
  assert_eq!(ctl.status_message, "Created stage layout: Sunday Stage");
  assert_eq!(out_id(&ctl).as_deref(), Some("sunday-stage-abcd"));

  ctl.create_stage_layout(&be, None).unwrap();
  ctl.create_stage_layout(&be, Some("   ")).unwrap();
  for i in [1, 2] {
    let arg = be.calls_to("saveStageLayout")[i][0].clone();
    assert_eq!(arg["id"], "custom-stage-yayo");
    assert_eq!(arg["name"], "Custom Stage");
  }

  let be_fail = FakeBackend::new();
  be_fail.fail("saveStageLayout", "IO_ERROR", "x");
  ctl.toasts.clear_toasts();
  let before = ids(&ctl);
  assert!(ctl.create_stage_layout(&be_fail, Some("X")).is_none());
  assert_eq!(ids(&ctl), before);
  assert_one_error_toast(&ctl);
}

#[test]
fn control_crud_stage_save() {
  let mut ctl = ControlState::new();
  ctl.stage_layouts = vec![lay("a", "A"), lay("b", "B")];
  ctl.active_stage_layout_id = "a".to_string();
  let be = FakeBackend::new();
  be.ok("saveStageLayout", jl(&lay("b", "B2")));

  let saved = ctl.save_stage_layout(&be, &lay("b", "B2")).unwrap();
  assert_eq!(saved.name, "B2");
  assert_eq!(ids(&ctl), vec!["a", "b"]);
  assert_eq!(ctl.stage_layouts[1].name, "B2");
  assert_eq!(ctl.active_stage_layout_id, "b");
  assert_eq!(ctl.status_message, "Saved stage layout: B2");
  assert_eq!(out_id(&ctl).as_deref(), Some("b"));

  let be_new = FakeBackend::new();
  be_new.ok("saveStageLayout", jl(&lay("c", "C")));
  ctl.save_stage_layout(&be_new, &lay("c", "C")).unwrap();
  assert_eq!(ids(&ctl), vec!["a", "b", "c"]);
  assert_eq!(ctl.active_stage_layout_id, "c");
  assert_eq!(ctl.status_message, "Saved stage layout: C");
  assert_eq!(out_id(&ctl).as_deref(), Some("c"));

  let be_fail = FakeBackend::new();
  be_fail.fail("saveStageLayout", "IO_ERROR", "x");
  ctl.toasts.clear_toasts();
  assert!(ctl.save_stage_layout(&be_fail, &lay("z", "Z")).is_none());
  assert_eq!(ids(&ctl), vec!["a", "b", "c"]);
  assert_eq!(ctl.active_stage_layout_id, "c");
  assert_eq!(ctl.status_message, "Saved stage layout: C");
  assert_one_error_toast(&ctl);
}

#[test]
fn control_crud_stage_duplicate() {
  let mut ctl = abc();
  let be = FakeBackend::new();
  be.ok("duplicateStageLayout", jl(&lay("c-copy", "C (Copy)")));

  let copy = ctl.duplicate_stage_layout(&be, "c").unwrap();
  assert_eq!(copy.id, "c-copy");
  assert_eq!(be.calls_to("duplicateStageLayout"), vec![json!(["c"])]);
  assert_eq!(ids(&ctl), vec!["a", "b", "c", "c-copy"]);
  assert_eq!(ctl.active_stage_layout_id, "c-copy");
  assert_eq!(ctl.status_message, "Duplicated stage layout: C (Copy)");
  assert_eq!(out_id(&ctl).as_deref(), Some("c-copy"));

  let be_fail = FakeBackend::new();
  be_fail.fail("duplicateStageLayout", "IO_ERROR", "x");
  ctl.toasts.clear_toasts();
  assert!(ctl.duplicate_stage_layout(&be_fail, "c").is_none());
  assert_eq!(ids(&ctl), vec!["a", "b", "c", "c-copy"]);
  assert_one_error_toast(&ctl);
}

#[test]
fn control_crud_stage_delete() {
  let mut ctl = abc();
  ctl.active_stage_layout_id = "b".to_string();
  let be = FakeBackend::new();
  be.ok("deleteStageLayout", Value::Null);

  assert!(ctl.delete_stage_layout(&be, "c"));
  assert_eq!(ids(&ctl), vec!["a", "b"]);
  assert_eq!(ctl.active_stage_layout_id, "b");
  assert_eq!(ctl.status_message, "Deleted stage layout");
  assert_eq!(out_id(&ctl).as_deref(), Some("b"));

  assert!(ctl.delete_stage_layout(&be, "b"));
  assert_eq!(ids(&ctl), vec!["a"]);
  assert_eq!(ctl.active_stage_layout_id, "a");
  assert_eq!(out_id(&ctl).as_deref(), Some("a"));

  assert!(ctl.delete_stage_layout(&be, "a"));
  assert_eq!(ctl.stage_layouts, vec![default_stage_layout()]);
  assert_eq!(ctl.active_stage_layout_id, "default-stage");
  assert_eq!(out_id(&ctl).as_deref(), Some("default-stage"));

  let mut ctl = ControlState::new();
  ctl.stage_layouts = vec![lay("a", "A")];
  let be_fail = FakeBackend::new();
  be_fail.fail("deleteStageLayout", "IO_ERROR", "x");
  assert!(!ctl.delete_stage_layout(&be_fail, "a"));
  assert_eq!(ids(&ctl), vec!["a"]);
  assert_one_error_toast(&ctl);
}
