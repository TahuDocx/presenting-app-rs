//! Settings > Remote: server switch, address, PIN, connected phones and the QR code.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use i_slint_backend_testing::ElementHandle;
use presenting_core::settings::RemoteSettings;
use presenting_ui::bind::Studio;
use presenting_ui::state::control::SettingsTabId;
use presenting_ui::{ControlWindow, RemoteBridge, SettingsBridge};
use serde_json::{Value, json};
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, LogicalSize, Model, SharedString};
use support::FakeBackend;

const QR: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 25 25\">\
                  <path fill=\"#0d0b08\" d=\"M2 2h1v1h-1z\"/></svg>";

struct Bench {
  backend: Arc<FakeBackend>,
  window: ControlWindow,
  studio: Rc<Studio>,
}

/// A running server with one interface and no phones, with `changes` in it.
fn status(changes: &Value) -> Value {
  let mut status = json!({
    "enabled": true,
    "running": true,
    "port": 7777,
    "pin": "482913",
    "pinLength": 6,
    "selectedAddress": "192.168.1.5",
    "url": "http://192.168.1.5:7777",
    "qrSvg": QR,
    "interfaces": [{"name": "Wi-Fi", "address": "192.168.1.5", "url": "http://192.168.1.5:7777"}],
    "connectedClients": [],
    "maxFailedAttempts": 5,
    "lockoutSeconds": 60
  });
  for (key, value) in changes.as_object().unwrap() {
    status[key] = value.clone();
  }
  status
}

fn stopped() -> Value {
  status(&json!({
    "enabled": false, "running": false, "url": null, "qrSvg": null, "selectedAddress": null
  }))
}

/// The dialog on its Remote tab; without `loaded` the status cannot be read.
fn open(loaded: Option<Value>) -> Bench {
  i_slint_backend_testing::init_no_event_loop();
  let backend = Arc::new(FakeBackend::new());
  backend.ok("listDisplays", json!([]));
  backend.ok(
    "getLibraryLockStatus",
    json!({"state": "acquired", "readOnly": false, "stale": false}),
  );
  match loaded {
    Some(status) => backend.ok("getRemoteStatus", status),
    None => backend.fail("getRemoteStatus", "INTERNAL", "no server"),
  };
  let window = ControlWindow::new().unwrap();
  window.window().set_size(LogicalSize::new(1440.0, 900.0));
  let studio = Studio::new(&window, backend.clone());
  let events = window.window();
  events.dispatch_event(WindowEvent::WindowActiveChanged(true));
  studio.dispatch(|state, be| state.open_settings_modal(be, Some(SettingsTabId::Remote)));
  settle();
  Bench {
    backend,
    window,
    studio,
  }
}

fn settle() {
  i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(20));
}

impl Bench {
  fn remote(&self) -> RemoteBridge<'_> {
    self.window.global::<RemoteBridge>()
  }

  fn has_changes(&self) -> bool {
    self.window.global::<SettingsBridge>().get_has_changes()
  }

  fn shows(&self, label: &str) -> bool {
    ElementHandle::find_by_accessible_label(&self.window, label).count() > 0
  }

  fn click(&self, label: &str) {
    let found = ElementHandle::find_by_accessible_label(&self.window, label).last();
    let element = found.expect(label);
    let (at, size) = (element.absolute_position(), element.size());
    let position = LogicalPosition::new(at.x + size.width / 2.0, at.y + size.height / 2.0);
    let button = PointerEventButton::Left;
    let events = self.window.window();
    events.dispatch_event(WindowEvent::PointerMoved { position });
    events.dispatch_event(WindowEvent::PointerPressed { position, button });
    events.dispatch_event(WindowEvent::PointerReleased { position, button });
    settle();
  }

  fn tap(&self, key: impl Into<SharedString>) {
    let text = key.into();
    let events = self.window.window();
    events.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
    events.dispatch_event(WindowEvent::KeyReleased { text });
    settle();
  }
}

#[test]
fn remote_shows_the_stored_port_without_a_server() {
  let bench = open(None);
  let remote = bench.remote();
  assert_eq!(bench.backend.calls_to("getRemoteStatus").len(), 1);
  assert!(remote.get_open());
  assert!(!remote.get_enabled() && !remote.get_has_url() && !remote.get_has_qr());
  assert_eq!(remote.get_url(), "http://127.0.0.1:7777");
  assert_eq!(remote.get_host(), "127.0.0.1:7777");
  assert_eq!(remote.get_pin(), "------");
  assert_eq!(remote.get_pin_title(), "4-DIGIT ACCESS PIN");
  assert_eq!(remote.get_rate_limit(), "5 tries / 60s");
  assert_eq!(remote.get_phones(), "0 connected");
  assert!(bench.shows("Enable server to generate QR"));
  assert!(bench.studio.state().toasts.toasts.is_empty());

  // Without an address there is nothing to copy.
  bench.click("Copy");
  assert!(bench.shows("Copy") && !bench.shows("Copied"));
}

#[test]
fn remote_is_loaded_when_its_tab_is_chosen() {
  let bench = open(Some(status(&json!({}))));
  bench.click("General");
  assert!(!bench.remote().get_open());
  bench.click("Remote");
  assert!(bench.remote().get_open());
  assert_eq!(bench.backend.calls_to("getRemoteStatus").len(), 2);
}

#[test]
fn remote_shows_the_running_server_and_its_phones() {
  let phone = |id: &str, label: &str| json!({"id": id, "ip": "192.168.1.9", "label": label, "connectedAt": "2026-12-28T10:00:00Z"});
  let bench = open(Some(status(
    &json!({"connectedClients": [phone("a", "iPhone"), phone("b", "Android")]}),
  )));
  let remote = bench.remote();
  assert_eq!(remote.get_url(), "http://192.168.1.5:7777");
  assert_eq!(remote.get_host(), "192.168.1.5:7777");
  assert_eq!(remote.get_pin(), "482913");
  assert_eq!(remote.get_phones(), "2 connected (iPhone, Android)");
  assert!(remote.get_has_qr() && remote.get_qr().size().width > 0);
  assert!(!bench.shows("Enable server to generate QR"));
  // One interface leaves nothing to choose.
  assert_eq!(remote.get_interfaces().row_count(), 0);

  // A phone that leaves is gone at once.
  let gone = serde_json::from_value(status(&json!({}))).unwrap();
  bench
    .studio
    .dispatch(move |state, _| state.handle_remote_status(gone));
  assert_eq!(remote.get_phones(), "0 connected");
  assert!(remote.get_has_qr());

  // A stopped server has no code, also when its status still carries one.
  let ended = serde_json::from_value(status(&json!({"running": false}))).unwrap();
  bench
    .studio
    .dispatch(move |state, _| state.handle_remote_status(ended));
  settle();
  assert!(!remote.get_has_qr());
  assert!(bench.shows("Enable server to generate QR"));
}

#[test]
fn remote_switch_acts_at_once_and_shows_why_it_failed() {
  let bench = open(Some(stopped()));
  let error = "Port 7777 is already in use";
  bench.backend.ok(
    "setRemoteEnabled",
    status(&json!({"running": false, "url": null, "qrSvg": null, "error": error})),
  );
  bench.click("Enable LAN Remote Server");
  assert_eq!(bench.backend.calls_to("setRemoteEnabled"), [json!([true])]);
  let remote = bench.remote();
  assert!(remote.get_enabled() && !remote.get_has_qr());
  assert_eq!(remote.get_error(), error);
  assert!(bench.shows(error));
  // Already saved by the switch.
  assert!(!bench.has_changes());
}

#[test]
fn remote_port_and_pin_length_wait_for_apply() {
  let bench = open(Some(stopped()));
  bench.click("7777");
  for digit in ["8", "0", "8", "0"] {
    bench.tap(digit);
  }
  assert_eq!(bench.remote().get_port(), 8080);
  assert_eq!(bench.remote().get_url(), "http://127.0.0.1:8080");
  bench.remote().invoke_pin_length_edited(6);
  settle();
  assert_eq!(bench.remote().get_pin_length(), 6);
  assert!(bench.has_changes());
  assert!(bench.backend.calls_to("saveMachineSettings").is_empty());

  let mut saved = serde_json::to_value(&bench.studio.state().settings.machine).unwrap();
  let patch = json!({"remote": {"enabled": false, "port": 8080}, "pinLength": 6});
  for (key, value) in patch.as_object().unwrap() {
    saved[key] = value.clone();
  }
  bench.backend.ok("saveMachineSettings", saved);
  bench.click("Apply");
  assert_eq!(
    bench.backend.calls_to("saveMachineSettings"),
    [json!([patch])]
  );
  assert!(!bench.has_changes());
  assert_eq!(
    bench.studio.state().settings.machine.remote,
    RemoteSettings {
      enabled: false,
      port: 8080
    }
  );
}

#[test]
fn remote_buttons_and_interfaces_reach_the_server() {
  let interfaces = json!([
    {"name": "Wi-Fi", "address": "192.168.1.5", "url": "http://192.168.1.5:7777"},
    {"name": "Ethernet", "address": "10.0.0.2", "url": "http://10.0.0.2:7777"}
  ]);
  let bench = open(Some(status(&json!({"interfaces": interfaces}))));
  let remote = bench.remote();
  let names: Vec<_> = remote.get_interfaces().iter().collect();
  assert_eq!(names, ["Wi-Fi (192.168.1.5)", "Ethernet (10.0.0.2)"]);
  assert_eq!(remote.get_interface_index(), 0);

  let other = json!({
    "interfaces": interfaces, "selectedAddress": "10.0.0.2", "url": "http://10.0.0.2:7777"
  });
  bench.backend.ok("selectRemoteInterface", status(&other));
  remote.invoke_interface_chosen(1);
  settle();
  assert_eq!(
    bench.backend.calls_to("selectRemoteInterface"),
    [json!(["10.0.0.2"])]
  );
  assert_eq!(remote.get_interface_index(), 1);
  assert_eq!(remote.get_host(), "10.0.0.2:7777");

  bench
    .backend
    .ok("regenerateRemotePin", status(&json!({"pin": "111222"})));
  bench.click("Regenerate PIN");
  assert_eq!(remote.get_pin(), "111222");

  bench.backend.ok("revokeRemoteSessions", status(&json!({})));
  bench.click("Revoke all remote sessions");
  assert_eq!(bench.backend.calls_to("revokeRemoteSessions").len(), 1);
}

#[test]
fn remote_copy_says_so_for_a_moment() {
  let bench = open(Some(status(&json!({}))));
  bench.click("Copy");
  assert!(bench.shows("Copied"));
  i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(1600));
  assert!(bench.shows("Copy") && !bench.shows("Copied"));

  // The address is on the clipboard (a fake one in tests): paste it into the song search.
  bench
    .studio
    .dispatch(|state, _| state.close_settings_modal());
  settle();
  let control: SharedString = Key::Control.into();
  bench.click("Search songs, lyrics, author, CCLI...");
  let events = bench.window.window();
  events.dispatch_event(WindowEvent::KeyPressed {
    text: control.clone(),
  });
  bench.tap("v");
  events.dispatch_event(WindowEvent::KeyReleased { text: control });
  settle();
  assert_eq!(
    bench.studio.state().library_search,
    "http://192.168.1.5:7777"
  );
}
