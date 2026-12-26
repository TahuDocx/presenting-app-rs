//! Toasts on screen, error count, Error Log, lock banner and crash recovery banner.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::rc::Rc;
use std::sync::Arc;

use i_slint_backend_testing::ElementHandle;
use presenting_core::lock::LibraryLockStatus;
use presenting_core::recovery::RecoverySessionSnapshot;
use presenting_ui::bind::Studio;
use presenting_ui::{ControlWindow, NoticesBridge};
use serde_json::{from_value, json, to_value};
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, LogicalSize, Model};
use support::FakeBackend;

fn open() -> (Arc<FakeBackend>, ControlWindow, Rc<Studio>) {
  i_slint_backend_testing::init_no_event_loop();
  let backend = Arc::new(FakeBackend::new());
  let window = ControlWindow::new().unwrap();
  window.window().set_size(LogicalSize::new(1440.0, 900.0));
  let studio = Studio::new(&window, backend.clone());
  (backend, window, studio)
}

fn left(window: &ControlWindow, x: f32, y: f32) {
  let position = LogicalPosition::new(x, y);
  let button = PointerEventButton::Left;
  let window = window.window();
  window.dispatch_event(WindowEvent::PointerMoved { position });
  window.dispatch_event(WindowEvent::PointerPressed { position, button });
  window.dispatch_event(WindowEvent::PointerReleased { position, button });
}

/// Click the element with this accessible label.
fn click(window: &ControlWindow, label: &str) {
  let found = ElementHandle::find_by_accessible_label(window, label).last();
  let element = found.expect(label);
  let (at, size) = (element.absolute_position(), element.size());
  left(window, at.x + size.width / 2.0, at.y + size.height / 2.0);
}

fn shown(window: &ControlWindow, label: &str) -> bool {
  ElementHandle::find_by_accessible_label(window, label)
    .next()
    .is_some()
}

#[test]
fn toasts_are_inside_the_window() {
  let (_backend, window, _studio) = open();
  window.invoke_menubar_command("help-force-ipc-error".into());
  window.invoke_menubar_command("help-force-ipc-error".into());
  let host = ElementHandle::find_by_element_type_name(&window, "UiToastHost")
    .next()
    .unwrap();
  let (at, size) = (host.absolute_position(), host.size());
  assert_eq!(at.x + size.width, 1440.0 - 16.0);
  assert_eq!(at.y + size.height, 900.0 - 16.0);
  assert!(size.height > 60.0 && size.height < 200.0, "{size:?}");
}

#[test]
fn error_log_counts_and_lists_the_errors() {
  let (_backend, window, _studio) = open();
  assert!(!shown(&window, "Error Log (0)"));
  window.invoke_menubar_command("help-force-ipc-error".into());
  let bridge = window.global::<NoticesBridge>();
  let row = bridge.get_errors().row_data(0).unwrap();
  assert_eq!(row.title, "Port not wired: forceTestError");
  assert_eq!(row.detail, "[INTERNAL]");
  click(&window, "Error Log (1)");
  assert!(bridge.get_error_log_open());
  assert!(shown(&window, row.time.as_str()));
  click(&window, "Close");
  assert!(!bridge.get_error_log_open());
}

#[test]
fn help_menu_opens_the_error_log() {
  let (_backend, window, _studio) = open();
  let help = ElementHandle::find_by_element_type_name(&window, "MenubarTrigger")
    .nth(5)
    .unwrap();
  let at = help.absolute_position();
  left(&window, at.x + 10.0, at.y + 10.0);
  left(&window, at.x + 40.0, at.y + help.size().height + 9.0 + 14.0);
  assert!(window.global::<NoticesBridge>().get_error_log_open());
  assert!(shown(&window, "No errors recorded"));
}

#[test]
fn lock_banner_overrides_the_lock() {
  let (backend, window, studio) = open();
  let bridge = window.global::<NoticesBridge>();
  assert_eq!(bridge.get_lock_text(), "");
  let locked: LibraryLockStatus = from_value(json!({
    "state": "locked", "readOnly": true, "stale": true,
    "holder": {"pid": 5456, "host": "booth", "user": "ana",
      "startedAt": "2026-12-22T12:40:52.199Z", "heartbeatAt": "2026-12-22T14:34:59.590Z"},
  }))
  .unwrap();
  studio.dispatch(move |state, _| state.library_lock = locked);
  assert_eq!(
    bridge.get_lock_text(),
    "Library opened read-only — stale library.lock found (ana@booth, PID 5456)"
  );
  backend.ok(
    "overrideLibraryLock",
    json!({"state": "overridden", "readOnly": false, "stale": false}),
  );
  click(&window, "Override Lock");
  assert_eq!(backend.calls_to("overrideLibraryLock").len(), 1);
  assert_eq!(bridge.get_lock_text(), "");
  assert!(!shown(&window, "Override Lock"));
}

#[test]
fn recovery_banner_resumes_or_dismisses() {
  let (backend, window, studio) = open();
  let mut output = to_value(&studio.state().output.output_state).unwrap();
  output["content"]["title"] = json!("Grace");
  let snapshot: RecoverySessionSnapshot = from_value(json!({
    "schemaVersion": 1, "savedAt": "2026-12-20T10:00:00.000Z", "outputState": output,
    "activePlaylistId": null, "activeServiceItemId": null, "activeDeckKind": null,
    "activeDeckSlug": null, "activeSlideIndex": null,
  }))
  .unwrap();
  let again = snapshot.clone();
  let bridge = window.global::<NoticesBridge>();
  studio.dispatch(move |state, _| state.recovery_snapshot = Some(snapshot));
  assert_eq!(
    bridge.get_recovery_text(),
    "Previous session ended unexpectedly — last live: \"Grace\""
  );
  click(&window, "Dismiss");
  assert_eq!(bridge.get_recovery_text(), "");
  assert_eq!(backend.calls_to("clearRecoverySession").len(), 1);

  studio.dispatch(move |state, _| state.recovery_snapshot = Some(again));
  click(&window, "Resume Last Output");
  let state = studio.state();
  assert!(state.recovery_snapshot.is_none());
  assert_eq!(state.status_message, "Recovered previous live session");
}
