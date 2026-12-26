#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use presenting_core::types::{Template, default_template};
use presenting_core::workspace::{EditModeTarget, StudioMode};
use presenting_ui::state::control::ControlState;
use serde_json::{Value, json};
use support::FakeBackend;

fn tpl(id: &str, name: &str) -> Template {
  Template {
    id: id.to_string(),
    name: name.to_string(),
    ..default_template()
  }
}

fn jt(t: &Template) -> Value {
  serde_json::to_value(t).unwrap()
}

fn ids(ctl: &ControlState) -> Vec<String> {
  ctl.templates.iter().map(|t| t.id.clone()).collect()
}

#[test]
fn control_templates_create() {
  let mut ctl = ControlState::new();
  let be = FakeBackend::new();
  be.ok("saveTemplate", jt(&tpl("new-1", "My Tpl")));

  ctl.mode = StudioMode::Show;
  ctl.edit_mode_target = EditModeTarget::Slide;
  let created = ctl.create_template(&be, Some("  My Tpl  ")).unwrap();
  assert_eq!(created.name, "My Tpl");
  let arg = be.calls_to("saveTemplate")[0][0].clone();
  assert_eq!(arg["id"], "");
  assert_eq!(arg["name"], "My Tpl");
  assert_eq!(arg["schemaVersion"], 1);
  assert_eq!(arg["transition"]["type"], "fade");
  assert_eq!(arg["transition"]["durationMs"].as_f64(), Some(300.0));
  assert_eq!(
    arg["elements"],
    serde_json::to_value(default_template().elements).unwrap()
  );
  assert_eq!(ids(&ctl), vec!["default-song", "new-1"]);
  assert_eq!(ctl.editing_template_id, "new-1");
  assert_eq!(ctl.edit_mode_target, EditModeTarget::Template);
  assert_eq!(ctl.mode, StudioMode::Edit);
  assert_eq!(ctl.status_message, "Created template: My Tpl");
  assert_eq!(ctl.output.output_state.template.id, "default-song");

  ctl.create_template(&be, None).unwrap();
  ctl.create_template(&be, Some("   ")).unwrap();
  assert_eq!(be.calls_to("saveTemplate")[1][0]["name"], "New Template");
  assert_eq!(be.calls_to("saveTemplate")[2][0]["name"], "New Template");

  // Fail case: nothing changes, one Error toast.
  let be_fail = FakeBackend::new();
  be_fail.fail("saveTemplate", "IO_ERROR", "x");
  ctl.mode = StudioMode::Show;
  ctl.edit_mode_target = EditModeTarget::Slide;
  ctl.status_message = "S".to_string();
  ctl.toasts.clear_toasts();
  let before = ids(&ctl);
  assert!(ctl.create_template(&be_fail, Some("X")).is_none());
  assert_eq!(ids(&ctl), before);
  assert_eq!(ctl.mode, StudioMode::Show);
  assert_eq!(ctl.edit_mode_target, EditModeTarget::Slide);
  assert_eq!(ctl.status_message, "S");
  assert_eq!(ctl.toasts.toasts.len(), 1);
  assert_eq!(format!("{:?}", ctl.toasts.toasts[0].tone), "Error");
  assert_eq!(ctl.toasts.toasts[0].title, "x");
}

#[test]
fn control_templates_save() {
  let mut ctl = ControlState::new();
  ctl.templates = vec![tpl("default-song", "Song"), tpl("lower", "Lower")];
  ctl.editing_template_id = "default-song".to_string();
  ctl.status_message = "S".to_string();
  let be = FakeBackend::new();
  ctl.output.set_template(&be, tpl("default-song", "Song"));
  assert_eq!(ctl.mode, StudioMode::Show);
  assert_eq!(ctl.edit_mode_target, EditModeTarget::Template);

  be.ok("saveTemplate", jt(&tpl("lower", "Lower2")));
  let saved = ctl.save_template(&be, &tpl("lower", "Lower2")).unwrap();
  assert_eq!(saved.name, "Lower2");
  assert_eq!(ids(&ctl), vec!["default-song", "lower"]);
  assert_eq!(ctl.templates[1].name, "Lower2");
  assert_eq!(ctl.editing_template_id, "lower");
  assert_eq!(ctl.status_message, "Saved template: Lower2");
  assert_eq!(ctl.output.output_state.template.name, "Song");
  assert_eq!(ctl.mode, StudioMode::Show);
  assert_eq!(ctl.edit_mode_target, EditModeTarget::Template);

  // Fresh fakes per save: a FakeBackend reply repeats until a later one is queued.
  let be = FakeBackend::new();
  be.ok("saveTemplate", jt(&tpl("default-song", "Song2")));
  ctl
    .save_template(&be, &tpl("default-song", "Song2"))
    .unwrap();
  assert_eq!(ctl.templates[0].name, "Song2");
  assert_eq!(ctl.editing_template_id, "default-song");
  assert_eq!(ctl.status_message, "Saved template: Song2");
  assert_eq!(ctl.output.output_state.template.name, "Song2");

  let be = FakeBackend::new();
  be.ok("saveTemplate", jt(&tpl("fresh", "Fresh")));
  ctl.save_template(&be, &tpl("fresh", "Fresh")).unwrap();
  assert_eq!(ids(&ctl), vec!["default-song", "lower", "fresh"]);
  assert_eq!(ctl.editing_template_id, "fresh");
  assert_eq!(ctl.status_message, "Saved template: Fresh");

  // Fail case: nothing changes, one Error toast.
  let be_fail = FakeBackend::new();
  be_fail.fail("saveTemplate", "IO_ERROR", "x");
  ctl.toasts.clear_toasts();
  let ids_before = ids(&ctl);
  let editing_before = ctl.editing_template_id.clone();
  let status_before = ctl.status_message.clone();
  assert!(
    ctl
      .save_template(&be_fail, &tpl("lower", "Broken"))
      .is_none()
  );
  assert_eq!(ids(&ctl), ids_before);
  assert_eq!(ctl.editing_template_id, editing_before);
  assert_eq!(ctl.status_message, status_before);
  assert_eq!(ctl.toasts.toasts.len(), 1);
  assert_eq!(format!("{:?}", ctl.toasts.toasts[0].tone), "Error");
  assert_eq!(ctl.toasts.toasts[0].title, "x");
}

#[test]
fn control_templates_duplicate() {
  let mut ctl = ControlState::new();
  ctl.templates = vec![tpl("lower", "Lower")];
  let be = FakeBackend::new();
  be.ok("duplicateTemplate", jt(&tpl("lower-copy", "Lower (Copy)")));

  let copy = ctl.duplicate_template(&be, "lower").unwrap();
  assert_eq!(copy.id, "lower-copy");
  assert_eq!(be.calls_to("duplicateTemplate"), vec![json!(["lower"])]);
  assert_eq!(ids(&ctl), vec!["lower", "lower-copy"]);
  assert_eq!(ctl.editing_template_id, "lower-copy");
  assert_eq!(ctl.status_message, "Duplicated template: Lower (Copy)");

  // Fail case: None and one Error toast.
  let be_fail = FakeBackend::new();
  be_fail.fail("duplicateTemplate", "IO_ERROR", "x");
  ctl.toasts.clear_toasts();
  assert!(ctl.duplicate_template(&be_fail, "lower").is_none());
  assert_eq!(ctl.toasts.toasts.len(), 1);
  assert_eq!(format!("{:?}", ctl.toasts.toasts[0].tone), "Error");
  assert_eq!(ctl.toasts.toasts[0].title, "x");
}

#[test]
fn control_templates_delete() {
  let mut ctl = ControlState::new();
  ctl.templates = vec![tpl("a", "A"), tpl("b", "B"), tpl("c", "C")];
  ctl.editing_template_id = "b".to_string();
  ctl.active_template_override_id = Some("c".to_string());
  let be = FakeBackend::new();
  be.ok("deleteTemplate", Value::Null);

  assert!(ctl.delete_template(&be, "a"));
  assert_eq!(ids(&ctl), vec!["b", "c"]);
  assert_eq!(ctl.editing_template_id, "b");
  assert_eq!(ctl.active_template_override_id, Some("c".to_string()));
  assert_eq!(ctl.status_message, "Deleted template");

  assert!(ctl.delete_template(&be, "c"));
  assert_eq!(ids(&ctl), vec!["b"]);
  assert_eq!(ctl.active_template_override_id, None);

  assert!(ctl.delete_template(&be, "b"));
  assert_eq!(ctl.templates, vec![default_template()]);
  assert_eq!(ctl.editing_template_id, "default-song");
  assert_eq!(ctl.output.output_state.template.id, "default-song");

  ctl.templates = vec![tpl("a", "A"), tpl("b", "B")];
  ctl.editing_template_id = "b".to_string();
  ctl.active_template_override_id = Some("b".to_string());
  assert!(ctl.delete_template(&be, "b"));
  assert_eq!(ids(&ctl), vec!["a"]);
  assert_eq!(ctl.editing_template_id, "a");
  assert_eq!(ctl.active_template_override_id, None);

  // Fail case: false, list unchanged, one Error toast.
  let be_fail = FakeBackend::new();
  be_fail.fail("deleteTemplate", "IO_ERROR", "x");
  ctl.templates = vec![tpl("a", "A")];
  ctl.toasts.clear_toasts();
  assert!(!ctl.delete_template(&be_fail, "a"));
  assert_eq!(ids(&ctl), vec!["a"]);
  assert_eq!(ctl.toasts.toasts.len(), 1);
  assert_eq!(format!("{:?}", ctl.toasts.toasts[0].tone), "Error");
  assert_eq!(ctl.toasts.toasts[0].title, "x");
}

#[test]
fn control_templates_apply() {
  let mut ctl = ControlState::new();
  ctl.templates = vec![tpl("a", "A"), tpl("b", "B")];
  ctl.active_template_override_id = None;
  ctl.status_message = "S".to_string();
  let be = FakeBackend::new();
  let rev0 = ctl.output.output_state.rev;

  ctl.apply_template_to_live(&be, "b");
  assert_eq!(ctl.active_template_override_id, Some("b".to_string()));
  assert_eq!(ctl.status_message, "Applied template: B");
  assert_eq!(ctl.output.output_state.template.id, "b");
  assert_eq!(ctl.output.output_state.rev, rev0 + 1);

  let rev1 = ctl.output.output_state.rev;
  ctl.apply_template_to_live(&be, "zz");
  assert_eq!(ctl.active_template_override_id, Some("b".to_string()));
  assert_eq!(ctl.status_message, "Applied template: B");
  assert_eq!(ctl.output.output_state.template.id, "b");
  assert_eq!(ctl.output.output_state.rev, rev1);
}
