//! Live Preview on `ControlState`: live text, layers, screens and the transport.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::rc::Rc;
use std::sync::Arc;

use presenting_ui::bind::Studio;
use presenting_ui::{ControlWindow, PreviewBridge};
use slint::ComponentHandle;
use support::FakeBackend;

/// The window on the built-in demo deck (6 slides), nothing presented yet.
fn open() -> (ControlWindow, Rc<Studio>) {
  i_slint_backend_testing::init_no_event_loop();
  let window = ControlWindow::new().unwrap();
  let studio = Studio::new(&window, Arc::new(FakeBackend::new()));
  studio.dispatch(|_, _| {});
  (window, studio)
}

#[test]
fn preview_transport_steps_the_live_slide() {
  let (window, _studio) = open();
  assert!(window.global::<PreviewBridge>().get_has_slides());
  window.invoke_step_slide(1);
  assert_eq!(window.get_active_slide_index(), 0);
  assert_eq!(
    window.get_live_line_1(),
    "Amazing grace how sweet the sound"
  );
  assert!(window.get_layer_content());
  window.invoke_next_group_clicked();
  assert_eq!(window.get_active_slide_index(), 2);
  window.invoke_step_slide(-1);
  assert_eq!(window.get_active_slide_index(), 1);
}

#[test]
fn preview_tiles_change_the_output() {
  let (window, _studio) = open();
  let bridge = window.global::<PreviewBridge>();
  window.invoke_step_slide(1);
  bridge.invoke_screen_toggled("black".into());
  assert_eq!(bridge.get_show_state(), "black");
  bridge.invoke_screen_toggled("black".into());
  assert_eq!(bridge.get_show_state(), "program");
  bridge.invoke_clear_toggled();
  assert!(bridge.get_clear_active());
  bridge.invoke_clear_toggled();
  assert!(!bridge.get_clear_active());
  bridge.invoke_layer_clicked("content".into());
  assert!(!window.get_layer_content());
  window.invoke_step_slide(1);
  bridge.invoke_screen_toggled("logo".into());
  bridge.invoke_clear_all();
  assert_eq!(bridge.get_show_state(), "program");
  assert!(!window.get_layer_content());
}

#[test]
fn preview_lock_holds_the_slide() {
  let (window, _studio) = open();
  window.invoke_step_slide(1);
  window.global::<PreviewBridge>().invoke_lock_toggled();
  assert!(window.get_output_locked());
  window.invoke_step_slide(1);
  assert_eq!(window.get_active_slide_index(), 0);
}
