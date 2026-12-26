#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use presenting_core::types::{StageLayout, Template, default_stage_layout, default_template};
use presenting_ui::state::control::ControlState;
use serde_json::{Value, json};
use support::FakeBackend;

fn tpl(id: &str, name: &str) -> Value {
  serde_json::to_value(Template {
    id: id.to_string(),
    name: name.to_string(),
    ..default_template()
  })
  .unwrap()
}

fn lay(id: &str, name: &str) -> Value {
  serde_json::to_value(StageLayout {
    id: id.to_string(),
    name: name.to_string(),
    ..default_stage_layout()
  })
  .unwrap()
}

#[test]
fn control_stage_load_templates() {
  let mut ctl = ControlState::new();
  assert_eq!(ctl.templates, vec![default_template()]);
  assert_eq!(ctl.editing_template_id, "default-song");
  assert_eq!(ctl.status_message, "Ready");

  // 1. Loads templates, preserves matching editing_template_id, updates live output template.
  let be1 = FakeBackend::new();
  be1.ok(
    "listTemplates",
    json!({
      "templates": [tpl("default-song", "Song v2"), tpl("lower", "Lower")],
      "corrupt": []
    }),
  );
  ctl.load_templates(&be1);
  let ids: Vec<&str> = ctl.templates.iter().map(|t| t.id.as_str()).collect();
  assert_eq!(ids, vec!["default-song", "lower"]);
  assert_eq!(ctl.editing_template_id, "default-song");
  assert_eq!(ctl.templates[0].name, "Song v2");
  assert_eq!(ctl.output.output_state.template.name, "Song v2");
  assert!(ctl.toasts.toasts.is_empty());

  // 2. Falls back editing_template_id to first item, leaves non-matching live template unchanged, warns on corrupt files.
  ctl.editing_template_id = "gone".to_string();
  let be2 = FakeBackend::new();
  be2.ok(
    "listTemplates",
    json!({
      "templates": [tpl("a", "A"), tpl("b", "B")],
      "corrupt": [
        {"id": "x", "fileName": "x.json", "message": "bad"},
        {"id": "y", "fileName": "y.json", "message": "bad"}
      ]
    }),
  );
  ctl.load_templates(&be2);
  let ids: Vec<&str> = ctl.templates.iter().map(|t| t.id.as_str()).collect();
  assert_eq!(ids, vec!["a", "b"]);
  assert_eq!(ctl.editing_template_id, "a");
  assert_eq!(ctl.output.output_state.template.id, "default-song");
  assert_eq!(ctl.toasts.toasts.len(), 1);
  assert_eq!(format!("{:?}", ctl.toasts.toasts[0].tone), "Warning");
  assert_eq!(
    ctl.toasts.toasts[0].title,
    "2 corrupt template file(s) skipped"
  );
  assert_eq!(
    ctl.toasts.toasts[0].detail.as_deref(),
    Some("x.json, y.json")
  );

  // 3. Empty list falls back to default_template().
  let be3 = FakeBackend::new();
  be3.ok("listTemplates", json!({"templates": [], "corrupt": []}));
  ctl.load_templates(&be3);
  assert_eq!(ctl.templates, vec![default_template()]);
  assert_eq!(ctl.editing_template_id, "default-song");

  // 4. Error leaves templates unchanged and pushes Error toast.
  ctl.toasts.clear_toasts();
  let be4 = FakeBackend::new();
  be4.fail("listTemplates", "IO_ERROR", "x");
  ctl.load_templates(&be4);
  assert_eq!(ctl.templates, vec![default_template()]);
  assert_eq!(ctl.toasts.toasts.len(), 1);
  assert_eq!(format!("{:?}", ctl.toasts.toasts[0].tone), "Error");
  assert_eq!(ctl.toasts.toasts[0].title, "x");
}

#[test]
fn control_stage_load_layouts() {
  let mut ctl = ControlState::new();
  assert_eq!(ctl.stage_layouts, vec![default_stage_layout()]);
  assert_eq!(ctl.active_stage_layout_id, "default-stage");
  assert_eq!(ctl.status_message, "Ready");

  // 1. Loads stage layouts, preserves active id, updates live stage_layout.
  let be1 = FakeBackend::new();
  be1.ok(
    "listStageLayouts",
    json!({
      "layouts": [lay("default-stage", "Default Stage"), lay("alt", "Alt")],
      "corrupt": []
    }),
  );
  ctl.load_stage_layouts(&be1);
  let ids: Vec<&str> = ctl.stage_layouts.iter().map(|l| l.id.as_str()).collect();
  assert_eq!(ids, vec!["default-stage", "alt"]);
  assert_eq!(ctl.active_stage_layout_id, "default-stage");
  assert_eq!(
    ctl
      .output
      .output_state
      .stage_layout
      .as_ref()
      .map(|l| l.id.as_str()),
    Some("default-stage")
  );
  assert!(ctl.toasts.toasts.is_empty());

  // 2. Falls back active id to first item, updates output stage_layout, preserves status, warns on corrupt files.
  ctl.active_stage_layout_id = "gone".to_string();
  let be2 = FakeBackend::new();
  be2.ok(
    "listStageLayouts",
    json!({
      "layouts": [lay("alt", "Alt"), lay("b", "B")],
      "corrupt": [
        {"id": "x", "fileName": "s1.json", "message": "bad"},
        {"id": "y", "fileName": "s2.json", "message": "bad"}
      ]
    }),
  );
  ctl.load_stage_layouts(&be2);
  let ids: Vec<&str> = ctl.stage_layouts.iter().map(|l| l.id.as_str()).collect();
  assert_eq!(ids, vec!["alt", "b"]);
  assert_eq!(ctl.active_stage_layout_id, "alt");
  assert_eq!(
    ctl
      .output
      .output_state
      .stage_layout
      .as_ref()
      .map(|l| l.id.as_str()),
    Some("alt")
  );
  assert_eq!(ctl.status_message, "Ready");
  assert_eq!(ctl.toasts.toasts.len(), 1);
  assert_eq!(format!("{:?}", ctl.toasts.toasts[0].tone), "Warning");
  assert_eq!(
    ctl.toasts.toasts[0].title,
    "2 corrupt stage layout file(s) skipped"
  );
  assert_eq!(
    ctl.toasts.toasts[0].detail.as_deref(),
    Some("s1.json, s2.json")
  );

  // 3. Empty list falls back to default_stage_layout().
  ctl.active_stage_layout_id = "b".to_string();
  let be3 = FakeBackend::new();
  be3.ok("listStageLayouts", json!({"layouts": [], "corrupt": []}));
  ctl.load_stage_layouts(&be3);
  assert_eq!(ctl.stage_layouts, vec![default_stage_layout()]);
  assert_eq!(ctl.active_stage_layout_id, "default-stage");
  assert_eq!(
    ctl
      .output
      .output_state
      .stage_layout
      .as_ref()
      .map(|l| l.id.as_str()),
    Some("default-stage")
  );

  // 4. Error leaves layouts, active, and output unchanged, and pushes Error toast.
  ctl.toasts.clear_toasts();
  let be4 = FakeBackend::new();
  be4.fail("listStageLayouts", "IO_ERROR", "x");
  ctl.load_stage_layouts(&be4);
  assert_eq!(ctl.stage_layouts, vec![default_stage_layout()]);
  assert_eq!(ctl.active_stage_layout_id, "default-stage");
  assert_eq!(
    ctl
      .output
      .output_state
      .stage_layout
      .as_ref()
      .map(|l| l.id.as_str()),
    Some("default-stage")
  );
  assert_eq!(ctl.toasts.toasts.len(), 1);
  assert_eq!(format!("{:?}", ctl.toasts.toasts[0].tone), "Error");
  assert_eq!(ctl.toasts.toasts[0].title, "x");
}

#[test]
fn control_stage_select() {
  let mut ctl = ControlState::new();
  ctl.stage_layouts = vec![
    StageLayout {
      id: "a".to_string(),
      name: "A".to_string(),
      ..default_stage_layout()
    },
    StageLayout {
      id: "b".to_string(),
      name: "B".to_string(),
      ..default_stage_layout()
    },
  ];
  ctl.active_stage_layout_id = "a".to_string();
  ctl.status_message = "S".to_string();

  let be = FakeBackend::new();
  ctl.select_stage_layout(&be, "b");
  assert_eq!(ctl.active_stage_layout_id, "b");
  assert_eq!(ctl.status_message, "Stage layout: B");
  assert_eq!(
    ctl
      .output
      .output_state
      .stage_layout
      .as_ref()
      .map(|l| l.id.as_str()),
    Some("b")
  );

  let rev_before = ctl.output.output_state.rev;
  ctl.select_stage_layout(&be, "zz");
  assert_eq!(ctl.active_stage_layout_id, "b");
  assert_eq!(ctl.status_message, "Stage layout: B");
  assert_eq!(ctl.output.output_state.rev, rev_before);
}
