//! Splitter sizes, bottom bin and bottom tab.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::rc::Rc;
use std::sync::Arc;

use presenting_core::settings::MachineSettings;
use presenting_ui::ControlWindow;
use presenting_ui::bind::Studio;
use serde_json::json;
use support::FakeBackend;

fn open() -> (Arc<FakeBackend>, ControlWindow, Rc<Studio>) {
  i_slint_backend_testing::init_no_event_loop();
  let backend = Arc::new(FakeBackend::new());
  let window = ControlWindow::new().unwrap();
  let studio = Studio::new(&window, backend.clone());
  (backend, window, studio)
}

/// Reply of `saveMachineSettings` with these layout values.
fn machine(patch: serde_json::Value) -> serde_json::Value {
  let mut value = serde_json::to_value(MachineSettings::default()).unwrap();
  for (key, entry) in patch.as_object().unwrap() {
    value["workspaceLayout"][key] = entry.clone();
  }
  value
}

#[test]
fn layout_saves_only_what_changed() {
  let (backend, window, studio) = open();
  assert_eq!(window.get_left_col_width(), 260.0);
  window.invoke_layout_changed();
  assert!(backend.calls_to("saveMachineSettings").is_empty());

  backend.ok(
    "saveMachineSettings",
    machine(json!({"leftColumnWidthPx": 300})),
  );
  window.set_left_col_width(300.4);
  window.invoke_layout_changed();
  let calls = backend.calls_to("saveMachineSettings");
  assert_eq!(calls.len(), 1);
  assert_eq!(calls[0][0]["workspaceLayout"]["leftColumnWidthPx"], 300);
  assert_eq!(window.get_left_col_width(), 300.0);

  window.set_layout_dragging(true);
  window.set_left_col_width(280.0);
  studio.dispatch(|_, _| {});
  assert_eq!(window.get_left_col_width(), 280.0);
}

#[test]
fn layout_tab_opens_the_bin() {
  let (backend, window, studio) = open();
  let layout = json!({"activeBottomTab": "media", "bottomBinCollapsed": false});
  backend.ok("saveMachineSettings", machine(layout));
  window.set_active_bottom_tab(2);
  window.invoke_layout_changed();
  let calls = backend.calls_to("saveMachineSettings");
  assert_eq!(calls.len(), 1);
  assert_eq!(calls[0][0]["workspaceLayout"]["activeBottomTab"], "media");
  assert_eq!(window.get_active_bottom_tab(), 2);
  let machine = studio.state().settings.machine.clone();
  assert!(!machine.workspace_layout.bottom_bin_collapsed);
}
