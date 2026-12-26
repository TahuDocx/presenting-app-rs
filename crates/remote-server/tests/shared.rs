//! Shared server state: status, broadcast, close, and the default query answers.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::path::Path;
use std::sync::Arc;

use presenting_core::remote_model::{RemoteCommand, RemoteConnectedClient};
use presenting_core::workspace::WindowsOpenPatch;
use presenting_remote_server::shared::{Client, Outgoing, RemoteHost, Shared};
use serde_json::{Value, json};
use support::{FakeHost, config};
use tokio::sync::mpsc;

fn shared() -> (Shared, Arc<FakeHost>) {
  let (config, host) = config(Path::new("unused"));
  let shared = Shared::new(config, Arc::<FakeHost>::clone(&host));
  (shared, host)
}

/// Adds a phone and returns its receiving end.
fn add_phone(shared: &Shared, id: &str) -> mpsc::UnboundedReceiver<Outgoing> {
  let (queue, outgoing) = mpsc::unbounded_channel();
  shared.inner().clients.push(Client {
    socket_id: 1,
    info: RemoteConnectedClient {
      id: id.to_string(),
      ip: "10.0.0.2".to_string(),
      label: "iPhone".to_string(),
      connected_at: "2026-12-22T00:00:00.000Z".to_string(),
    },
    queue,
  });
  outgoing
}

fn text(item: Outgoing) -> Value {
  match item {
    Outgoing::Text(text) => serde_json::from_str(&text).unwrap(),
    Outgoing::Close(reason) => panic!("closed: {reason}"),
  }
}

#[test]
fn remshared_status() {
  let (shared, host) = shared();
  shared.inner().configured_port = 7777;
  let status = shared.emit_status();
  assert!(!status.running && !status.enabled);
  assert_eq!(status.port, 7777);
  assert_eq!((status.pin.len(), status.pin_length), (6, 6));
  assert_eq!(
    (status.max_failed_attempts, status.lockout_seconds),
    (5, 60)
  );
  assert!(status.connected_clients.is_empty() && status.error.is_none());
  let best = status.interfaces[0].clone();
  assert_eq!(status.selected_address, Some(best.address));
  assert_eq!(status.url, Some(best.url));
  assert!(status.qr_svg.unwrap().starts_with("<svg "));
  assert_eq!(host.statuses.lock().unwrap().len(), 1);

  shared.inner().selected_address = Some("203.0.113.9".to_string());
  shared.inner().bound_port = Some(8080);
  let status = shared.build_status();
  assert_eq!(status.port, 8080);
  assert_eq!(
    status.selected_address,
    Some(status.interfaces[0].address.clone())
  );
}

#[test]
fn remshared_broadcast_and_close() {
  let (shared, _host) = shared();
  let mut phone = add_phone(&shared, "a");
  {
    let mut inner = shared.inner();
    inner.broadcast(&inner.state_message());
    inner.outputs_open = Some(WindowsOpenPatch {
      output: Some(true),
      ..WindowsOpenPatch::default()
    });
    inner.broadcast(&inner.state_message());
  }
  let first = text(phone.try_recv().unwrap());
  assert_eq!(first["type"], "state");
  assert_eq!(first["outputState"]["rev"], 0);
  assert_eq!(first.get("outputsOpen"), None);
  assert_eq!(
    text(phone.try_recv().unwrap())["outputsOpen"],
    json!({"output": true})
  );

  assert_eq!(shared.build_status().connected_clients[0].label, "iPhone");
  shared.close_all("Remote server stopped");
  assert_eq!(
    text(phone.try_recv().unwrap()),
    json!({"type": "revoked", "reason": "Remote server stopped"})
  );
  assert_eq!(
    phone.try_recv().unwrap(),
    Outgoing::Close("Remote server stopped".to_string())
  );
  assert!(shared.inner().clients.is_empty());
}

#[test]
fn remshared_default_host_has_no_queries() {
  struct Silent;
  impl RemoteHost for Silent {
    fn on_command(&self, _command: RemoteCommand) {}
  }
  for message in [
    Silent.search_songs("x").unwrap_err().message,
    Silent.list_translations().unwrap_err().message,
    Silent.lookup_passage("kjv", "John 3").unwrap_err().message,
  ] {
    assert_eq!(message, "Remote queries are not available");
  }
}
