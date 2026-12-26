#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use presenting_core::remote_model::RemoteServerStatus;
use presenting_core::settings::RemoteSettings;
use presenting_ui::state::control::ControlState;
use presenting_ui::state::toasts::ToastTone;
use serde_json::{Value, json};
use support::FakeBackend;

fn st(overrides: Value) -> Value {
  let mut base = json!({
    "enabled": true,
    "running": true,
    "port": 4545,
    "pin": "123456",
    "pinLength": 6,
    "selectedAddress": null,
    "url": "http://192.168.1.5:4545",
    "qrSvg": null,
    "interfaces": [],
    "connectedClients": [],
    "maxFailedAttempts": 5,
    "lockoutSeconds": 60
  });
  if let (Some(base_obj), Some(over_obj)) = (base.as_object_mut(), overrides.as_object()) {
    for (k, v) in over_obj {
      base_obj.insert(k.clone(), v.clone());
    }
  }
  base
}

fn new_state() -> ControlState {
  let mut s = ControlState::new();
  s.status_message = "S0".to_string();
  s
}

#[test]
fn control_remote_load() {
  let mut s = new_state();
  assert_eq!(s.remote_status, None);
  assert!(!s.remote_popover_open);
  assert_eq!(
    s.settings.machine.remote,
    RemoteSettings {
      enabled: false,
      port: 7777,
    }
  );

  let be = FakeBackend::new();
  be.ok("getRemoteStatus", st(json!({"port": 5000})));
  s.load_remote_status(&be);
  assert_eq!(s.remote_status.as_ref().unwrap().port, 5000);
  assert_eq!(s.status_message, "S0");
  assert!(s.toasts.toasts.is_empty());

  let be_fail = FakeBackend::new();
  be_fail.fail("getRemoteStatus", "IO_ERROR", "x");
  let before = s.remote_status.clone();
  s.load_remote_status(&be_fail);
  assert_eq!(s.remote_status, before);
  assert!(s.toasts.toasts.is_empty());
  assert_eq!(be_fail.call_names(), vec!["getRemoteStatus"]);
}

#[test]
fn control_remote_enable() {
  let mut s = new_state();
  let be = FakeBackend::new();
  be.ok("setRemoteEnabled", st(json!({})));
  s.set_remote_enabled(&be, true);
  assert_eq!(
    s.remote_status.as_ref().unwrap().url.as_deref(),
    Some("http://192.168.1.5:4545")
  );
  assert_eq!(
    s.status_message,
    "Wireless Remote listening on http://192.168.1.5:4545"
  );
  assert_eq!(
    s.settings.machine.remote,
    RemoteSettings {
      enabled: true,
      port: 7777,
    }
  );
  assert_eq!(be.calls_to("setRemoteEnabled"), vec![json!([true])]);
  assert!(s.toasts.toasts.is_empty());

  let be_null = FakeBackend::new();
  be_null.ok("setRemoteEnabled", st(json!({"url": null})));
  s.set_remote_enabled(&be_null, true);
  assert_eq!(s.status_message, "Wireless Remote listening on port 4545");

  let be_empty = FakeBackend::new();
  be_empty.ok("setRemoteEnabled", st(json!({"url": ""})));
  s.set_remote_enabled(&be_empty, true);
  assert_eq!(s.status_message, "Wireless Remote listening on ");

  let be_stop = FakeBackend::new();
  be_stop.ok(
    "setRemoteEnabled",
    st(json!({"enabled": false, "running": false, "url": null})),
  );
  s.set_remote_enabled(&be_stop, false);
  assert_eq!(s.status_message, "Wireless Remote stopped");
  assert!(!s.settings.machine.remote.enabled);
  assert_eq!(be_stop.calls_to("setRemoteEnabled"), vec![json!([false])]);
}

#[test]
fn control_remote_enable_error() {
  let mut s = new_state();
  let be = FakeBackend::new();
  be.ok(
    "setRemoteEnabled",
    st(json!({"enabled": true, "running": false, "error": "Port 4545 in use"})),
  );
  s.set_remote_enabled(&be, true);
  assert_eq!(s.status_message, "S0");
  assert_eq!(
    s.remote_status.as_ref().unwrap().error.as_deref(),
    Some("Port 4545 in use")
  );
  assert!(s.settings.machine.remote.enabled);
  assert_eq!(s.toasts.toasts.len(), 1);
  assert_eq!(s.toasts.toasts[0].tone, ToastTone::Error);
  assert_eq!(s.toasts.toasts[0].title, "Wireless Remote failed to start");
  assert_eq!(
    s.toasts.toasts[0].detail.as_deref(),
    Some("Port 4545 in use")
  );

  let mut s2 = new_state();
  let be2 = FakeBackend::new();
  be2.ok(
    "setRemoteEnabled",
    st(json!({"enabled": false, "running": false, "error": ""})),
  );
  s2.set_remote_enabled(&be2, false);
  assert_eq!(s2.status_message, "Wireless Remote stopped");
  assert!(s2.toasts.toasts.is_empty());
}

#[test]
fn control_remote_enable_fail() {
  let mut s = new_state();
  let preset: RemoteServerStatus = serde_json::from_value(st(json!({}))).unwrap();
  s.remote_status = Some(preset.clone());

  let be = FakeBackend::new();
  be.fail("setRemoteEnabled", "IO_ERROR", "no net");
  be.ok("logError", json!(null));
  s.set_remote_enabled(&be, true);
  assert_eq!(s.remote_status, Some(preset));
  assert_eq!(s.status_message, "S0");
  assert_eq!(
    s.settings.machine.remote,
    RemoteSettings {
      enabled: false,
      port: 7777,
    }
  );
  assert_eq!(s.toasts.toasts.len(), 1);
  assert_eq!(s.toasts.toasts[0].tone, ToastTone::Error);
  assert_eq!(s.toasts.toasts[0].title, "no net");
  assert_eq!(s.toasts.toasts[0].detail.as_deref(), Some("[IO_ERROR]"));
  assert_eq!(be.call_names(), vec!["setRemoteEnabled", "logError"]);
}

#[test]
fn control_remote_pin() {
  let mut s = new_state();
  let be = FakeBackend::new();
  be.ok("regenerateRemotePin", st(json!({"pin": "999999"})));
  s.regenerate_remote_pin(&be);
  assert_eq!(s.remote_status.as_ref().unwrap().pin, "999999");
  assert_eq!(s.status_message, "Wireless Remote PIN regenerated");
  assert!(s.toasts.toasts.is_empty());

  s.status_message = "S0".to_string();
  let be_fail = FakeBackend::new();
  be_fail.fail("regenerateRemotePin", "IO_ERROR", "no pin");
  be_fail.ok("logError", json!(null));
  s.regenerate_remote_pin(&be_fail);
  assert_eq!(s.status_message, "S0");
  assert_eq!(s.remote_status.as_ref().unwrap().pin, "999999");
  assert_eq!(s.toasts.toasts.len(), 1);
  assert_eq!(s.toasts.toasts[0].title, "no pin");
  assert_eq!(s.toasts.toasts[0].detail.as_deref(), Some("[IO_ERROR]"));
}

#[test]
fn control_remote_revoke() {
  let mut s = new_state();
  let be = FakeBackend::new();
  be.ok("revokeRemoteSessions", st(json!({"pin": "111111"})));
  s.revoke_remote_sessions(&be);
  assert_eq!(s.remote_status.as_ref().unwrap().pin, "111111");
  assert_eq!(s.status_message, "Revoked all remote sessions");
  assert_eq!(s.toasts.toasts.len(), 1);
  assert_eq!(s.toasts.toasts[0].tone, ToastTone::Info);
  assert_eq!(s.toasts.toasts[0].title, "Revoked all remote sessions");
  assert_eq!(s.toasts.toasts[0].detail, None);

  let mut s2 = new_state();
  let be_fail = FakeBackend::new();
  be_fail.fail("revokeRemoteSessions", "IO_ERROR", "nope");
  be_fail.ok("logError", json!(null));
  s2.revoke_remote_sessions(&be_fail);
  assert_eq!(s2.status_message, "S0");
  assert_eq!(s2.toasts.toasts.len(), 1);
  assert_eq!(s2.toasts.toasts[0].tone, ToastTone::Error);
  assert_eq!(s2.toasts.toasts[0].title, "nope");
  assert_eq!(s2.toasts.toasts[0].detail.as_deref(), Some("[IO_ERROR]"));
  assert!(!s2.toasts.toasts.iter().any(|t| t.tone == ToastTone::Info));
}

#[test]
fn control_remote_interface() {
  let mut s = new_state();
  let be = FakeBackend::new();
  be.ok(
    "selectRemoteInterface",
    st(json!({"selectedAddress": "10.0.0.2"})),
  );
  s.select_remote_interface(&be, "10.0.0.2");
  assert_eq!(
    s.remote_status
      .as_ref()
      .unwrap()
      .selected_address
      .as_deref(),
    Some("10.0.0.2")
  );
  assert_eq!(s.status_message, "S0");
  assert!(s.toasts.toasts.is_empty());
  assert_eq!(
    be.calls_to("selectRemoteInterface"),
    vec![json!(["10.0.0.2"])]
  );

  let be_fail = FakeBackend::new();
  be_fail.fail("selectRemoteInterface", "IO_ERROR", "bad iface");
  be_fail.ok("logError", json!(null));
  s.select_remote_interface(&be_fail, "10.0.0.3");
  assert_eq!(
    s.remote_status
      .as_ref()
      .unwrap()
      .selected_address
      .as_deref(),
    Some("10.0.0.2")
  );
  assert_eq!(s.toasts.toasts.len(), 1);
  assert_eq!(s.toasts.toasts[0].title, "bad iface");
}

#[test]
fn control_remote_popover_handle() {
  let mut s = new_state();
  s.set_remote_popover_open(true);
  assert!(s.remote_popover_open);
  s.set_remote_popover_open(false);
  assert!(!s.remote_popover_open);

  let status: RemoteServerStatus = serde_json::from_value(st(json!({"port": 7000}))).unwrap();
  s.handle_remote_status(status);
  assert_eq!(s.remote_status.as_ref().unwrap().port, 7000);
  assert_eq!(s.status_message, "S0");
}
