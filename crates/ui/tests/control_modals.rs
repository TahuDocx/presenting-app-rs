#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use presenting_core::lock::LockState;
use presenting_core::remote_model::RemoteServerStatus;
use presenting_ui::state::control::{
  ControlState, DangerAction, DangerConfirmRequest, SettingsTabId,
};
use serde_json::json;
use support::FakeBackend;

fn remote_status(running: bool) -> RemoteServerStatus {
  serde_json::from_value(json!({
    "enabled": true,
    "running": running,
    "port": 7777,
    "pin": "1234",
    "pinLength": 4,
    "selectedAddress": "192.168.1.5",
    "url": "http://192.168.1.5:7777",
    "qrSvg": "<svg/>",
    "interfaces": [],
    "connectedClients": [],
    "maxFailedAttempts": 5,
    "lockoutSeconds": 60
  }))
  .unwrap()
}

#[test]
fn control_modals_settings() {
  let be = FakeBackend::new();
  be.ok(
    "listDisplays",
    json!([{
      "id": "d1",
      "label": "Main",
      "bounds": { "x": 0, "y": 0, "width": 1920, "height": 1080 },
      "workArea": { "x": 0, "y": 0, "width": 1920, "height": 1040 },
      "scaleFactor": 1,
      "isPrimary": true,
      "internal": false
    }]),
  );
  be.fail("getLibraryLockStatus", "LIBRARY_LOCKED", "Locked by PC-2");
  be.ok("logError", json!(null));

  let mut s = ControlState::new();
  s.open_settings_modal(&be, Some(SettingsTabId::Remote));
  assert!(s.settings_modal_open);
  assert_eq!(s.settings_active_tab, SettingsTabId::Remote);
  assert_eq!(s.displays.len(), 1);
  assert_eq!(s.displays[0].id, "d1");
  assert_eq!(s.library_lock.state, LockState::Acquired);
  assert_eq!(s.toasts.toasts.len(), 1);
  assert_eq!(s.toasts.toasts[0].title, "Locked by PC-2");
  assert_eq!(
    s.toasts.toasts[0].detail.as_deref(),
    Some("[LIBRARY_LOCKED]")
  );
  assert_eq!(
    be.call_names(),
    vec![
      "listDisplays",
      "getLibraryLockStatus",
      "logError",
      "getRemoteStatus"
    ]
  );

  s.set_settings_active_tab(SettingsTabId::Bible);
  assert_eq!(s.settings_active_tab, SettingsTabId::Bible);

  s.open_settings_modal(&be, None);
  assert_eq!(s.settings_active_tab, SettingsTabId::General);

  s.clicker_detect_active = true;
  s.close_settings_modal();
  assert!(!s.settings_modal_open);
  assert!(!s.clicker_detect_active);
}

#[test]
fn control_modals_danger() {
  let mut s = ControlState::new();
  let req = || DangerConfirmRequest {
    title: "Remove Media".to_string(),
    description: "Remove this media?".to_string(),
    detail: None,
    confirm_label: "Remove".to_string(),
    cancel_label: Some("Cancel".to_string()),
    always_prompt: false,
    action: DangerAction::RemoveMedia {
      media_id: "m1".to_string(),
    },
  };

  assert_eq!(s.request_danger_confirm(req()), None);
  assert!(s.pending_confirm.is_some());
  assert_eq!(
    s.accept_danger_confirm(),
    Some(DangerAction::RemoveMedia {
      media_id: "m1".to_string(),
    })
  );
  assert!(s.pending_confirm.is_none());
  assert_eq!(s.accept_danger_confirm(), None);

  s.settings.library.confirm_on_delete = false;
  assert_eq!(
    s.request_danger_confirm(req()),
    Some(DangerAction::RemoveMedia {
      media_id: "m1".to_string(),
    })
  );
  assert!(s.pending_confirm.is_none());

  let mut forced = req();
  forced.always_prompt = true;
  assert_eq!(s.request_danger_confirm(forced), None);
  assert!(s.pending_confirm.is_some());

  s.cancel_danger_confirm();
  assert!(s.pending_confirm.is_none());
}

#[test]
fn control_modals_close_prompt() {
  let mut s = ControlState::new();
  s.request_app_close_prompt();
  let pending = s.pending_confirm.as_ref().unwrap();
  assert_eq!(pending.title, "Close Presenting App?");
  assert_eq!(
    pending.description,
    "Are you sure you want to close Presenting App?"
  );
  assert_eq!(
    pending.detail.as_deref(),
    Some("Confirming saves your service plan, creates an automatic backup, and exits cleanly.")
  );
  assert_eq!(pending.confirm_label, "Close App");
  assert_eq!(pending.cancel_label.as_deref(), Some("Stay Open"));
  assert!(pending.always_prompt);
  assert_eq!(pending.action, DangerAction::CloseApp);

  s.outputs_open.output = true;
  s.request_app_close_prompt();
  assert_eq!(
    s.pending_confirm.as_ref().unwrap().description,
    "Audience Output is currently active. Closing will end the live session."
  );

  s.outputs_open.stage = true;
  s.outputs_open.confidence = true;
  s.remote_status = Some(remote_status(true));
  s.request_app_close_prompt();
  assert_eq!(
    s.pending_confirm.as_ref().unwrap().description,
    "Audience Output, Stage Display, Confidence Display, Wireless Remote are currently active. Closing will end the live session."
  );

  s.outputs_open.output = false;
  s.outputs_open.stage = false;
  s.outputs_open.confidence = false;
  s.request_app_close_prompt();
  assert_eq!(
    s.pending_confirm.as_ref().unwrap().description,
    "Wireless Remote is currently active. Closing will end the live session."
  );

  s.remote_status = Some(remote_status(false));
  s.request_app_close_prompt();
  assert_eq!(
    s.pending_confirm.as_ref().unwrap().description,
    "Are you sure you want to close Presenting App?"
  );
}
