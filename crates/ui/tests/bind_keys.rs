//! Shortcuts of the whole window, clicker rejection and search focus.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::rc::Rc;
use std::sync::Arc;

use i_slint_backend_testing::ElementHandle;
use presenting_core::settings::MachineSettings;
use presenting_core::types::ShowState;
use presenting_core::workspace::StudioMode;
use presenting_ui::bind::Studio;
use presenting_ui::{ControlWindow, SearchFocus, SongsBridge};
use serde_json::json;
use slint::platform::{Key, WindowEvent};
use slint::{ComponentHandle, SharedString};
use support::FakeBackend;

fn open() -> (Arc<FakeBackend>, ControlWindow, Rc<Studio>) {
  i_slint_backend_testing::init_no_event_loop();
  let backend = Arc::new(FakeBackend::new());
  let window = ControlWindow::new().unwrap();
  let studio = Studio::new(&window, backend.clone());
  window
    .window()
    .dispatch_event(WindowEvent::WindowActiveChanged(true));
  (backend, window, studio)
}

fn tap(window: &ControlWindow, text: impl Into<SharedString>) {
  let text = text.into();
  let window = window.window();
  window.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
  window.dispatch_event(WindowEvent::KeyReleased { text });
}

fn tap_ctrl(window: &ControlWindow, text: &str) {
  let ctrl: SharedString = Key::Control.into();
  window
    .window()
    .dispatch_event(WindowEvent::KeyPressed { text: ctrl.clone() });
  tap(window, text);
  window
    .window()
    .dispatch_event(WindowEvent::KeyReleased { text: ctrl });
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
fn keys_run_actions() {
  let (_backend, window, studio) = open();
  tap_ctrl(&window, "b");
  let show = |studio: &Studio| studio.state().output.output_state.show_state;
  assert_eq!(show(&studio), ShowState::Black);
  tap_ctrl(&window, ",");
  assert!(studio.state().settings_modal_open);
  studio.dispatch(|state, _| state.request_app_close_prompt());
  tap_ctrl(&window, "b"); // the dialog swallows it
  assert_eq!(show(&studio), ShowState::Black);
  tap(&window, Key::Escape);
  assert!(!window.get_danger_open());
  let ctrl: SharedString = Key::Control.into();
  let press = |text| {
    window
      .window()
      .dispatch_event(WindowEvent::KeyPressRepeated { text });
  };
  window
    .window()
    .dispatch_event(WindowEvent::KeyPressed { text: ctrl });
  press("b".into()); // a held key does nothing
  assert_eq!(show(&studio), ShowState::Black);
  assert_eq!(studio.state().mode, StudioMode::Show);
}

#[test]
fn keys_search_opens_the_songs_tab() {
  let (backend, window, _studio) = open();
  backend.ok(
    "saveMachineSettings",
    machine(json!({"activeBottomTab": "songs"})),
  );
  window.set_active_bottom_tab(3);
  let layout = json!({"activeBottomTab": "bible"});
  backend.ok("saveMachineSettings", machine(layout));
  tap(&window, "/");
  settle(&window);
  assert!(!window.global::<SearchFocus>().get_wanted()); // the Songs field took it
  assert_eq!(window.get_active_bottom_tab(), 0);
  tap(&window, "b");
  assert_eq!(window.global::<SongsBridge>().get_query(), "b");
}

/// Build the open tab and run pending `changed` handlers, as a drawn frame would.
fn settle(window: &ControlWindow) {
  let _ = ElementHandle::find_by_accessible_label(window, "-").count();
  slint::platform::update_timers_and_animations();
}

#[test]
fn keys_search_types_into_the_field_of_the_open_tab() {
  let (_backend, window, _studio) = open();
  settle(&window);
  tap(&window, "/");
  settle(&window);
  assert!(!window.global::<SearchFocus>().get_wanted());
  tap(&window, "a");
  assert_eq!(window.global::<SongsBridge>().get_query(), "a");
}

#[test]
fn keys_reject_the_clicker() {
  let (_backend, window, studio) = open();
  studio.dispatch(|state, _| {
    let clicker = &mut state.settings.library.clicker_rejection;
    clicker.enabled = true;
    clicker.keys = vec!["Mod+B".to_string()];
  });
  tap_ctrl(&window, "b");
  assert_eq!(studio.state().clicker_ignored_count, 1);
  let show = studio.state().output.output_state.show_state;
  assert_eq!(show, ShowState::Program);
}
