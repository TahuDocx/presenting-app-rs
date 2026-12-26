//! Danger dialog and toasts.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::rc::Rc;
use std::sync::Arc;

use presenting_ui::ControlWindow;
use presenting_ui::bind::Studio;
use slint::Model;
use support::FakeBackend;

fn open() -> (Arc<FakeBackend>, ControlWindow, Rc<Studio>) {
  i_slint_backend_testing::init_no_event_loop();
  let backend = Arc::new(FakeBackend::new());
  let window = ControlWindow::new().unwrap();
  let studio = Studio::new(&window, backend.clone());
  (backend, window, studio)
}

#[test]
fn overlays_danger_dialog() {
  let (backend, window, studio) = open();
  studio.dispatch(|state, _| state.request_app_close_prompt());
  assert!(window.get_danger_open());
  assert_eq!(window.get_danger_title(), "Close Presenting App?");
  assert_eq!(
    window.get_danger_description(),
    "Are you sure you want to close Presenting App?\n\nConfirming saves your service plan, creates an automatic backup, and exits cleanly."
  );
  assert_eq!(window.get_danger_confirm_label(), "Close App");
  assert_eq!(window.get_danger_cancel_label(), "Stay Open");
  window.invoke_danger_cancelled();
  assert!(!window.get_danger_open());
  assert!(backend.calls_to("confirmWindowClose").is_empty());

  studio.dispatch(|state, _| state.request_app_close_prompt());
  window.invoke_danger_confirmed();
  assert!(!window.get_danger_open());
  assert_eq!(backend.calls_to("confirmWindowClose").len(), 1);
}

#[test]
fn overlays_toasts() {
  let (_backend, window, studio) = open();
  studio.dispatch(|state, be| {
    be.force_test_error().map_or_else(
      |err| {
        state.toasts.report_app_error(be, &err, None, state.now_ms);
      },
      |_| (),
    );
  });
  let toast = window.get_toasts().row_data(0).unwrap();
  assert_eq!(toast.tone, "error");
  assert_eq!(toast.title, "Port not wired: forceTestError");
  window.invoke_dismiss_toast(toast.id);
  assert_eq!(window.get_toasts().row_count(), 0);
}
