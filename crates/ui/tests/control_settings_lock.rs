#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use presenting_core::lock::{LibraryLockStatus, LockState};
use presenting_ui::state::control::ControlState;
use presenting_ui::state::toasts::ToastTone;
use serde_json::json;
use support::FakeBackend;

fn new_ctl() -> ControlState {
  let mut ctl = ControlState::new();
  ctl.status_message = "S0".to_string();
  ctl
}

fn locked() -> LibraryLockStatus {
  serde_json::from_value(json!({
    "state": "locked",
    "readOnly": true,
    "stale": false,
    "holder": {
      "pid": 99,
      "host": "pc",
      "user": "op",
      "startedAt": "2026-12-20T10:00:00.000Z",
      "heartbeatAt": "2026-12-20T10:00:05.000Z"
    }
  }))
  .unwrap()
}

#[test]
fn control_settings_lock_changed() {
  let mut ctl = new_ctl();
  let status = locked();
  ctl.handle_library_lock_changed(status.clone());
  assert_eq!(ctl.library_lock, status);
  assert_eq!(ctl.status_message, "S0");
}

#[test]
fn control_settings_lock_override() {
  let mut ctl = new_ctl();
  let be = FakeBackend::new();
  be.ok(
    "overrideLibraryLock",
    json!({"state": "overridden", "readOnly": false, "stale": false}),
  );
  assert!(ctl.override_library_lock(&be));
  assert_eq!(ctl.library_lock.state, LockState::Overridden);
  assert!(!ctl.library_lock.read_only);
  assert_eq!(
    ctl.status_message,
    "Library lock overridden \u{2014} editing enabled"
  );
  assert_eq!(be.call_names(), vec!["overrideLibraryLock".to_string()]);

  let mut ctl = new_ctl();
  let status = locked();
  ctl.library_lock = status.clone();
  let be = FakeBackend::new();
  be.fail("overrideLibraryLock", "IO_ERROR", "busy");
  assert!(!ctl.override_library_lock(&be));
  assert_eq!(ctl.library_lock, status);
  assert_eq!(ctl.status_message, "S0");
  assert_eq!(ctl.toasts.toasts.len(), 1);
  assert_eq!(ctl.toasts.toasts[0].tone, ToastTone::Error);
  assert_eq!(ctl.toasts.toasts[0].title, "busy");
  assert_eq!(ctl.toasts.toasts[0].detail.as_deref(), Some("[IO_ERROR]"));
}

#[test]
fn control_settings_lock_fonts() {
  let mut ctl = new_ctl();
  let be = FakeBackend::new();
  be.ok(
    "listFonts",
    json!({"bundled": ["Inter"], "system": ["Arial", "Calibri"]}),
  );
  ctl.load_font_catalog(&be);
  assert_eq!(ctl.font_catalog.bundled, vec!["Inter".to_string()]);
  assert_eq!(
    ctl.font_catalog.system,
    vec!["Arial".to_string(), "Calibri".to_string()]
  );
  assert!(ctl.toasts.toasts.is_empty());

  let mut ctl = new_ctl();
  ctl.font_catalog.bundled = vec!["B".to_string()];
  let before = ctl.font_catalog.clone();
  let be = FakeBackend::new();
  be.fail("listFonts", "IO_ERROR", "x");
  ctl.load_font_catalog(&be);
  assert_eq!(ctl.font_catalog, before);
  assert!(ctl.toasts.toasts.is_empty());
}

#[test]
fn control_settings_lock_clicker() {
  let mut ctl = new_ctl();
  assert!(!ctl.clicker_ignored_visible);
  assert_eq!(ctl.clicker_ignored_count, 0);
  assert!(!ctl.clicker_detect_active);
  ctl.flash_clicker_ignored(1000);
  ctl.flash_clicker_ignored(2000);
  assert!(ctl.clicker_ignored_visible);
  assert_eq!(ctl.clicker_ignored_count, 2);
  assert_eq!(ctl.clicker_flash_until_ms, Some(3800));
  ctl.tick_clicker_flash(3799);
  assert!(ctl.clicker_ignored_visible);
  assert_eq!(ctl.clicker_flash_until_ms, Some(3800));
  ctl.tick_clicker_flash(3800);
  assert!(!ctl.clicker_ignored_visible);
  assert_eq!(ctl.clicker_flash_until_ms, None);
  assert_eq!(ctl.clicker_ignored_count, 2);

  ctl.clicker_ignored_visible = true;
  ctl.tick_clicker_flash(99999);
  assert!(ctl.clicker_ignored_visible);

  ctl.set_clicker_detect_active(true);
  assert!(ctl.clicker_detect_active);
  ctl.set_clicker_detect_active(false);
  assert!(!ctl.clicker_detect_active);
}
