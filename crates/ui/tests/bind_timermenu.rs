//! Timers row menu and rename on `ControlState`: React's items and what they do.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::rc::Rc;
use std::sync::Arc;

use i_slint_backend_testing::ElementHandle;
use presenting_core::settings::MachineSettings;
use presenting_core::types::{TimerState, TimerStatus};
use presenting_ui::bind::Studio;
use presenting_ui::state::output::ClearLayerTarget;
use presenting_ui::{ControlWindow, TimersBridge};
use serde_json::json;
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, LogicalSize};
use support::FakeBackend;

/// A window on the Timers tab; `saveMachineSettings` keeps the tab chosen over redraws.
fn open() -> (ControlWindow, Rc<Studio>, Arc<FakeBackend>) {
  i_slint_backend_testing::init_no_event_loop();
  let window = ControlWindow::new().unwrap();
  let be = Arc::new(FakeBackend::new());
  let studio = Studio::new(&window, be.clone());
  let mut machine = serde_json::to_value(MachineSettings::default()).unwrap();
  machine["workspaceLayout"]["activeBottomTab"] = json!("timers");
  machine["workspaceLayout"]["bottomBinHeightPx"] = json!(320);
  be.ok("saveMachineSettings", machine);
  window.window().set_size(LogicalSize::new(1440.0, 900.0));
  window.set_active_bottom_tab(6);
  window.invoke_layout_changed();
  // The first query builds the tab; later ones see it.
  ElementHandle::find_by_accessible_label(&window, "Sermon").count();
  (window, studio, be)
}

fn timer(studio: &Studio, index: usize) -> TimerState {
  studio.state().timers[index].clone()
}

/// Right-click the row named `label` and return the menu's labels.
fn menu_of(window: &ControlWindow, label: &str) -> Vec<String> {
  let found = ElementHandle::find_by_accessible_label(window, label)
    .next()
    .expect(label);
  let (at, size) = (found.absolute_position(), found.size());
  let position = LogicalPosition::new(at.x + size.width / 2.0, at.y + size.height / 2.0);
  let button = PointerEventButton::Right;
  let events = window.window();
  events.dispatch_event(WindowEvent::KeyPressed {
    text: slint::platform::Key::Escape.into(), // close a menu that is still open
  });
  events.dispatch_event(WindowEvent::PointerMoved { position });
  events.dispatch_event(WindowEvent::PointerPressed { position, button });
  events.dispatch_event(WindowEvent::PointerReleased { position, button });
  assert_eq!(window.get_context_menu_kind(), "timer");
  let items = window.get_context_menu_items();
  slint::Model::iter(&items)
    .map(|item| item.label.into())
    .collect()
}

#[test]
fn bind_timermenu_lists_reacts_items_and_runs_them() {
  let (window, studio, _be) = open();
  assert_eq!(
    menu_of(&window, "System Clock"),
    [
      "Rename…",
      "",
      "Show on Output",
      "Hide on Stage",
      "Hide Everywhere"
    ]
  );
  assert_eq!(menu_of(&window, "Pre-Service")[2..4], ["Start", "Reset"]);
  window.invoke_menu_action("start-pause".into());
  assert_eq!(timer(&studio, 0).status, TimerStatus::Running);
  assert_eq!(menu_of(&window, "Pre-Service")[2], "Pause");
  window.invoke_menu_action("toggle-output".into());
  assert_eq!(menu_of(&window, "Pre-Service")[5], "Hide on Output");
  // After a clear the menu offers to show it again, and does.
  studio.dispatch(|state, be| state.output.clear_layer(be, ClearLayerTarget::All));
  assert_eq!(menu_of(&window, "Pre-Service")[5], "Show on Output");
  window.invoke_menu_action("toggle-output".into());
  assert!(!studio.state().output.output_state.cleared.overlay);
  assert!(timer(&studio, 0).show_on_output);
  menu_of(&window, "Pre-Service");
  window.invoke_menu_action("hide-everywhere".into());
  assert!(!timer(&studio, 0).show_on_output && !timer(&studio, 0).show_on_stage);
}

#[test]
fn bind_timermenu_rename_saves_the_name() {
  let (window, studio, be) = open();
  let bridge = window.global::<TimersBridge>();
  menu_of(&window, "Sermon");
  window.invoke_menu_action("rename-timer".into());
  assert_eq!(bridge.get_renaming_index(), 2);
  assert_eq!(bridge.get_rename_draft(), "Sermon");
  bridge.set_rename_draft("Message".into());
  bridge.invoke_rename_committed();
  bridge.invoke_rename_committed(); // the editor reports again when it loses the focus
  assert_eq!(bridge.get_renaming_index(), -1);
  assert_eq!(timer(&studio, 2).label.as_deref(), Some("Message"));
  assert_eq!(be.calls_to("saveLibrarySettings").len(), 1);
  bridge.invoke_rename_started(0);
  assert_eq!(bridge.get_renaming_index(), 0);
  assert_eq!(bridge.get_rename_draft(), "Pre-Service");
}
