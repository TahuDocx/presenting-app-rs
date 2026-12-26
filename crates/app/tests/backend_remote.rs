//! `AppBackend` phone remote: on, off, PIN and the setting on disk.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use presenting_app::backend::BackendEvent;
use presenting_core::ports::remote::RemotePort;
use support::Fixture;

/// Port that is free right now, saved as the remote port before the backend opens.
fn with_free_port() -> Fixture {
  let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
  let port = listener.local_addr().unwrap().port();
  let dir = tempfile::tempdir().unwrap();
  let machine =
    serde_json::json!({ "schemaVersion": 1, "remote": { "enabled": false, "port": port } });
  std::fs::write(
    dir.path().join("settings.machine.json"),
    machine.to_string(),
  )
  .unwrap();
  Fixture::over(dir)
}

#[test]
fn appremote_switches_on_and_off() {
  let fx = with_free_port();
  let be = &fx.backend;
  let status = be.get_remote_status().unwrap();
  assert!(!status.enabled && !status.running);
  assert_eq!(status.pin.len(), 4);

  let on = be.set_remote_enabled(true).unwrap();
  assert!(on.running, "{:?}", on.error);
  let saved = std::fs::read_to_string(fx.dir.path().join("settings.machine.json")).unwrap();
  let saved: serde_json::Value = serde_json::from_str(&saved).unwrap();
  assert_eq!(saved["remote"]["enabled"], true);
  assert_eq!(saved["remote"]["port"], on.port);
  std::net::TcpStream::connect(("127.0.0.1", on.port)).unwrap();

  be.regenerate_remote_pin().unwrap();
  be.revoke_remote_sessions().unwrap();
  be.select_remote_interface("10.0.0.1").unwrap();
  be.publish_remote_deck(None).unwrap();

  let off = be.set_remote_enabled(false).unwrap();
  assert!(!off.enabled && !off.running);
  let events = fx.take_events();
  assert!(
    events
      .iter()
      .all(|event| matches!(event, BackendEvent::RemoteStatus(_)))
  );
  assert_eq!(events.len(), 5);
}
