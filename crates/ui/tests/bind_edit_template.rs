//! The Template editor on `ControlState`: template fields, layers, canvas and the guards.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::rc::Rc;
use std::sync::Arc;

use presenting_core::types::{Template, default_template};
use presenting_core::workspace::{EditModeTarget, StudioMode};
use presenting_ui::bind::Studio;
use presenting_ui::{ControlWindow, EditBridge};
use serde_json::{Value, json};
use slint::{ComponentHandle, LogicalSize, Model};
use support::FakeBackend;

fn tpl(id: &str, name: &str) -> Value {
  let template = Template {
    id: id.to_string(),
    name: name.to_string(),
    ..default_template()
  };
  serde_json::to_value(template).unwrap()
}

/// The window with the Template editor open on the default template.
fn open() -> (Arc<FakeBackend>, ControlWindow, Rc<Studio>) {
  i_slint_backend_testing::init_no_event_loop();
  let backend = Arc::new(FakeBackend::new());
  let window = ControlWindow::new().unwrap();
  window.window().set_size(LogicalSize::new(1440.0, 900.0));
  let studio = Studio::new(&window, backend.clone());
  studio.dispatch(|state, _| {
    state.mode = StudioMode::Edit;
    state.edit_mode_target = EditModeTarget::Template;
  });
  (backend, window, studio)
}

fn rows(bridge: &EditBridge<'_>) -> Vec<String> {
  let layers = bridge.get_template_layers();
  layers
    .iter()
    .map(|row| format!("{}|{}|{}", row.title, row.kind, row.z))
    .collect()
}

#[test]
fn editui_template_shows_the_draft() {
  let (_backend, window, _studio) = open();
  let bridge = window.global::<EditBridge>();
  assert_eq!(bridge.get_edit_target(), 1);
  let options: Vec<String> = bridge
    .get_template_options()
    .iter()
    .map(|o| o.to_string())
    .collect();
  assert_eq!(options, ["Default Center"]);
  assert_eq!(bridge.get_selected_template(), 0);
  assert_eq!(bridge.get_template_name(), "Default Center");
  assert_eq!(bridge.get_default_for_idx(), 1);
  assert_eq!(rows(&bridge), ["Lyric Content|content|1"]);
  assert_eq!(bridge.get_selected_layer(), 0);
  // The box sits inside the 5 % title-safe inset: 0.05 + 0.08 * 0.9 and so on.
  let boxes = bridge.get_canvas_boxes();
  assert_eq!(boxes.row_count(), 1);
  let content = boxes.row_data(0).unwrap();
  let near = |a: f32, b: f32| (a - b).abs() < 1e-4;
  assert!(
    near(content.x, 0.122)
      && near(content.y, 0.176)
      && near(content.w, 0.756)
      && near(content.h, 0.648)
  );
  assert!(content.selected && content.handles);
  assert_eq!(
    content.text,
    "I once was lost, but now am found\nWas blind, but now I see"
  );
}

#[test]
fn editui_template_buttons_and_fields() {
  let (backend, window, studio) = open();
  let bridge = window.global::<EditBridge>();
  backend.ok("saveTemplate", tpl("new-1", "New Template"));
  bridge.invoke_new_template_clicked();
  assert_eq!(
    backend.calls_to("saveTemplate")[0][0]["name"],
    "New Template"
  );
  assert_eq!(studio.state().editing_template_id, "new-1");
  assert_eq!(bridge.get_template_options().row_count(), 2);
  assert_eq!(bridge.get_selected_template(), 1);
  assert_eq!(bridge.get_template_name(), "New Template");
  backend.ok(
    "duplicateTemplate",
    tpl("new-1-copy", "New Template (Copy)"),
  );
  bridge.invoke_copy_template_clicked();
  assert_eq!(backend.calls_to("duplicateTemplate"), [json!(["new-1"])]);
  assert_eq!(bridge.get_template_options().row_count(), 3);
  bridge.invoke_template_picked(0);
  assert_eq!(studio.state().editing_template_id, "default-song");
  assert_eq!(bridge.get_template_name(), "Default Center");
  bridge.invoke_template_picked(9);
  assert_eq!(studio.state().editing_template_id, "default-song");
  bridge.invoke_template_renamed("Mine".into());
  assert_eq!(studio.state().template_draft.template.name, "Mine");
  assert_eq!(bridge.get_save_label(), "Save Template *");
  // Default For: "None" does nothing, another type saves the library settings.
  let settings = serde_json::to_value(&studio.state().settings.library).unwrap();
  backend.ok("saveLibrarySettings", settings);
  bridge.invoke_default_for_picked(0);
  assert!(backend.calls_to("saveLibrarySettings").is_empty());
  bridge.invoke_default_for_picked(2);
  assert_eq!(
    backend.calls_to("saveLibrarySettings")[0][0]["defaultTemplates"]["scripture"],
    "default-song"
  );
  assert_eq!(bridge.get_default_for_idx(), 1);
}

#[test]
fn editui_template_layers() {
  let (_backend, window, studio) = open();
  let bridge = window.global::<EditBridge>();
  bridge.invoke_add_element("copyright".into());
  bridge.invoke_add_element("timer".into());
  assert_eq!(
    rows(&bridge),
    [
      "Timer|timer|3",
      "Copyright Footer|copyright|2",
      "Lyric Content|content|1"
    ]
  );
  assert_eq!(bridge.get_selected_layer(), 0);
  assert_eq!(bridge.get_canvas_boxes().row_count(), 3);
  bridge.invoke_layer_clicked(2);
  assert_eq!(
    studio.state().template_draft.selected_id.as_deref(),
    Some("el-content")
  );
  bridge.invoke_bring_up();
  assert_eq!(rows(&bridge)[1], "Lyric Content|content|2");
  bridge.invoke_send_down();
  assert_eq!(rows(&bridge)[2], "Lyric Content|content|1");
  // The slide-only buttons do nothing on a template.
  bridge.invoke_layer_lock_clicked(0);
  bridge.invoke_duplicate_layer();
  assert_eq!(studio.state().template_draft.template.elements.len(), 3);
  assert!(!rows(&bridge).iter().any(|row| row.contains("-copy-")));
}

#[test]
fn editui_template_read_only_library_creates_nothing() {
  let (backend, window, studio) = open();
  let bridge = window.global::<EditBridge>();
  studio.dispatch(|state, _| state.library_lock.read_only = true);
  bridge.invoke_new_template_clicked();
  bridge.invoke_copy_template_clicked();
  bridge.invoke_default_for_picked(3);
  bridge.invoke_save_clicked();
  assert!(backend.call_names().is_empty());
  assert!(bridge.get_read_only());
}
