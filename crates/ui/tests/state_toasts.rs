#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use presenting_ui::state::toasts::{ToastTone, ToastsState};
use serde_json::json;
use support::FakeBackend;

#[test]
fn state_toasts_cap_dismiss_clear() {
  let mut state = ToastsState::new();
  let mut ids = Vec::new();
  for idx in 1..=7 {
    ids.push(state.push_toast(ToastTone::Info, &format!("Toast {idx}"), None));
  }

  let titles: Vec<&str> = state.toasts.iter().map(|t| t.title.as_str()).collect();
  assert_eq!(state.toasts.len(), 5);
  assert_eq!(
    titles,
    vec!["Toast 3", "Toast 4", "Toast 5", "Toast 6", "Toast 7"]
  );

  state.dismiss_toast(&ids[3]);
  let titles_after_dismiss: Vec<&str> = state.toasts.iter().map(|t| t.title.as_str()).collect();
  assert_eq!(
    titles_after_dismiss,
    vec!["Toast 3", "Toast 5", "Toast 6", "Toast 7"]
  );

  state.clear_toasts();
  assert!(state.toasts.is_empty());
}

#[test]
fn state_toasts_report_error() {
  let fake = FakeBackend::new();
  fake.ok("logError", json!(null));
  let mut state = ToastsState::new();

  let toast_id = state.report_error(
    &fake,
    &json!({"code": "CORRUPT_DATA", "message": "Invalid JSON", "detail": "line 4"}),
    None,
    0,
  );

  assert_eq!(state.toasts.len(), 1);
  assert_eq!(state.toasts[0].id, toast_id);
  assert_eq!(state.toasts[0].tone, ToastTone::Error);
  assert_eq!(state.toasts[0].title, "Invalid JSON");
  assert_eq!(
    state.toasts[0].detail.as_deref(),
    Some("[CORRUPT_DATA] line 4")
  );

  assert_eq!(state.error_log.len(), 1);
  assert_eq!(state.error_log[0].title, "Invalid JSON");
  assert_eq!(
    state.error_log[0].detail.as_deref(),
    Some("[CORRUPT_DATA] line 4")
  );
  assert_eq!(state.error_log[0].timestamp, "1970-01-01T00:00:00.000Z");

  assert_eq!(
    fake.calls_to("logError"),
    vec![json!(["Invalid JSON", "[CORRUPT_DATA] line 4"])]
  );
}

#[test]
fn state_toasts_log_cap_and_swallow() {
  let fake = FakeBackend::new();
  fake.fail("logError", "INTERNAL", "IPC bridge broken");
  let mut state = ToastsState::new();

  for idx in 1..=105 {
    state.report_error(&fake, &json!(format!("Error {idx}")), None, 0);
  }

  assert_eq!(state.error_log.len(), 100);
  assert_eq!(state.error_log[0].title, "Error 6");
  assert_eq!(state.error_log[99].title, "Error 105");
  assert_eq!(state.toasts.len(), 5);
}

#[test]
fn state_toasts_ids_and_reset() {
  let fake = FakeBackend::new();
  let mut state = ToastsState::new();

  let id1 = state.report_error(&fake, &json!("Boom"), None, 0);
  assert_eq!(id1, "toast-1");
  assert_eq!(state.error_log[0].id, "err-2");

  let id3 = state.push_toast(ToastTone::Info, "Next", None);
  assert_eq!(id3, "toast-3");

  state.reset();
  assert!(state.toasts.is_empty());
  assert!(state.error_log.is_empty());

  let id4 = state.push_toast(ToastTone::Info, "After reset", None);
  assert_eq!(id4, "toast-4");
}
