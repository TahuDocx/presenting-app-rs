//! Remote button of the title bar and its panel (React `RemotePopover.tsx`).
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use i_slint_backend_testing::ElementHandle;
use presenting_core::types::ShowState;
use presenting_core::workspace::StudioMode;
use presenting_ui::bind::Studio;
use presenting_ui::state::control::SettingsTabId;
use presenting_ui::{ControlWindow, RemoteBridge};
use serde_json::{Value, json};
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, LogicalSize, Model, SharedString};
use support::FakeBackend;

const QR: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 25 25\">\
                  <path fill=\"#0d0b08\" d=\"M2 2h1v1h-1z\"/></svg>";
const OPEN_SETTINGS: &str = "Open Remote Settings\u{2026}";

struct Bench {
  backend: Arc<FakeBackend>,
  window: ControlWindow,
  studio: Rc<Studio>,
}

/// A running server with two phones, with `changes` in it.
fn status(changes: &Value) -> Value {
  let phone = |id: &str| json!({"id": id, "ip": "192.168.1.9", "label": "iPhone", "connectedAt": "2026-12-28T10:00:00Z"});
  let mut status = json!({
    "enabled": true,
    "running": true,
    "port": 7777,
    "pin": "4829",
    "pinLength": 4,
    "selectedAddress": "192.168.1.5",
    "url": "http://192.168.1.5:7777",
    "qrSvg": QR,
    "interfaces": [{"name": "Wi-Fi", "address": "192.168.1.5", "url": "http://192.168.1.5:7777"}],
    "connectedClients": [phone("a"), phone("b")],
    "maxFailedAttempts": 5,
    "lockoutSeconds": 60
  });
  for (key, value) in changes.as_object().unwrap() {
    status[key] = value.clone();
  }
  status
}

fn stopped() -> Value {
  status(&json!({"enabled": false, "running": false, "connectedClients": []}))
}

/// The window with the panel closed; the server answers with `loaded`.
fn start(loaded: Value) -> Bench {
  i_slint_backend_testing::init_no_event_loop();
  let backend = Arc::new(FakeBackend::new());
  backend.ok("getRemoteStatus", loaded);
  let window = ControlWindow::new().unwrap();
  window.window().set_size(LogicalSize::new(1440.0, 900.0));
  let studio = Studio::new(&window, backend.clone());
  let events = window.window();
  events.dispatch_event(WindowEvent::WindowActiveChanged(true));
  window.invoke_focus_keys();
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

  fn is_open(&self) -> bool {
    self.remote().get_popover_open()
  }

  fn shows(&self, label: &str) -> bool {
    ElementHandle::find_by_accessible_label(&self.window, label).count() > 0
  }

  fn place(&self, label: &str) -> LogicalPosition {
    let found = ElementHandle::find_by_accessible_label(&self.window, label).last();
    let element = found.expect(label);
    let (at, size) = (element.absolute_position(), element.size());
    LogicalPosition::new(at.x + size.width / 2.0, at.y + size.height / 2.0)
  }

  fn drag(&self, from: LogicalPosition, to: LogicalPosition) {
    let button = PointerEventButton::Left;
    let events = self.window.window();
    events.dispatch_event(WindowEvent::PointerMoved { position: from });
    events.dispatch_event(WindowEvent::PointerPressed {
      position: from,
      button,
    });
    events.dispatch_event(WindowEvent::PointerMoved { position: to });
    events.dispatch_event(WindowEvent::PointerReleased {
      position: to,
      button,
    });
    settle();
    settle(); // a click outside goes on to the window one turn later
  }

  fn click(&self, label: &str) {
    let at = self.place(label);
    self.drag(at, at);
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
fn remote_button_opens_and_closes_the_panel() {
  let bench = start(stopped());
  let loaded = bench.backend.calls_to("getRemoteStatus").len();
  bench.click("Remote");
  assert!(bench.is_open());
  assert!(bench.shows("Wireless Phone Remote"));
  assert_eq!(bench.backend.calls_to("getRemoteStatus").len(), loaded + 1);
  assert!(!bench.window.get_remote_running(), "the dot is the server");
  bench.click("Remote");
  assert!(!bench.is_open());
  assert!(!bench.shows("Wireless Phone Remote"));

  bench
    .window
    .invoke_menubar_command("win-wireless-remote".into());
  settle();
  assert!(bench.is_open());
  assert_eq!(
    bench.backend.calls_to("getRemoteStatus").len(),
    loaded + 2,
    "closing loads nothing"
  );
  bench.click("Close Remote Popover");
  assert!(!bench.is_open());
}

#[test]
fn remote_panel_of_a_stopped_server_leads_to_the_settings() {
  let bench = start(stopped());
  bench.click("Remote");
  assert!(!bench.remote().get_running());
  assert!(!bench.shows("Regenerate") && !bench.shows("LAN REMOTE URL"));
  bench.click(OPEN_SETTINGS);
  assert!(!bench.is_open());
  let state = bench.studio.state();
  assert!(state.settings_modal_open);
  assert_eq!(state.settings_active_tab, SettingsTabId::Remote);
}

#[test]
fn remote_panel_shows_the_running_server() {
  let bench = start(status(&json!({})));
  bench.click("Remote");
  let remote = bench.remote();
  assert!(remote.get_running() && remote.get_has_qr());
  assert_eq!(remote.get_phone_count(), 2);
  for text in [
    "http://192.168.1.5:7777",
    "4-DIGIT ACCESS PIN",
    "4829",
    "PIN required",
    "2 connected \u{b7} 5 tries / 60s",
  ] {
    assert!(bench.shows(text), "{text}");
  }
  assert!(!bench.shows(OPEN_SETTINGS));
  assert_eq!(remote.get_interfaces().row_count(), 0);

  bench
    .backend
    .ok("regenerateRemotePin", status(&json!({"pin": "1112"})));
  bench.click("Regenerate");
  assert!(bench.shows("1112"));
  bench.backend.ok(
    "revokeRemoteSessions",
    status(&json!({"connectedClients": []})),
  );
  bench.click("Revoke all");
  assert_eq!(remote.get_phone_count(), 0);
  assert!(bench.is_open());
  bench.click("Settings");
  assert!(!bench.is_open());
  assert!(bench.studio.state().settings_modal_open);
}

#[test]
fn remote_panel_switches_the_server() {
  let bench = start(stopped());
  bench.click("Remote");
  assert!(!bench.remote().get_server_enabled());
  bench.backend.ok("setRemoteEnabled", status(&json!({})));
  bench.click("Toggle Wireless Remote Server");
  assert_eq!(bench.backend.calls_to("setRemoteEnabled"), [json!([true])]);
  assert!(bench.remote().get_server_enabled() && bench.window.get_remote_running());
  assert!(bench.shows("Regenerate"));

  let error = "Port 7777 is already in use";
  let failed = serde_json::from_value(status(&json!({"running": false, "error": error}))).unwrap();
  bench
    .studio
    .dispatch(move |state, _| state.handle_remote_status(failed));
  settle();
  assert!(bench.shows(error) && bench.shows(OPEN_SETTINGS));
}

#[test]
fn remote_panel_leaves_the_keys_to_the_show() {
  let bench = start(status(&json!({})));
  bench.click("Remote");
  let control: SharedString = Key::Control.into();
  let events = bench.window.window();
  events.dispatch_event(WindowEvent::KeyPressed {
    text: control.clone(),
  });
  bench.tap("b");
  events.dispatch_event(WindowEvent::KeyReleased { text: control });
  assert_eq!(
    bench.studio.state().output.output_state.show_state,
    ShowState::Black
  );
  assert!(bench.is_open());
  bench.tap(Key::Escape);
  assert!(!bench.is_open());
}

#[test]
fn remote_panel_closes_at_a_click_outside_that_still_counts() {
  let bench = start(status(&json!({})));
  bench.click("Remote");
  // Inside, next to the controls.
  bench.click("Wireless Phone Remote");
  assert!(bench.is_open());

  bench.click("Edit");
  assert!(!bench.is_open());
  assert_eq!(bench.studio.state().mode, StudioMode::Edit);

  // The end of a drag is no click.
  bench.click("Remote");
  let (from, to) = (LogicalPosition::new(300.0, 500.0), bench.place("Show"));
  bench.drag(from, to);
  assert!(!bench.is_open());
  assert_eq!(bench.studio.state().mode, StudioMode::Edit);
}
