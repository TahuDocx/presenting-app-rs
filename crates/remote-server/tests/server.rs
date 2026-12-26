//! `RemoteServer` over real sockets: start, stop, sync, pushes, revoke (server.test.ts).
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use presenting_core::error::AppErrorCode;
use presenting_core::remote_model::{RemoteCommand, RemoteDeckSnapshot, RemoteServiceSnapshot};
use presenting_core::types::{BackgroundPriority, create_initial_output_state};
use presenting_core::workspace::WindowsOpenPatch;
use presenting_remote_server::server::RemoteServer;
use serde_json::{Value, json};
use support::{FakeHost, config};
use tokio_tungstenite::tungstenite::stream::MaybeTlsStream;
use tokio_tungstenite::tungstenite::{self, Message, WebSocket};

fn server(static_dir: &Path) -> (RemoteServer, Arc<FakeHost>) {
  let (config, host) = config(static_dir);
  let server = RemoteServer::new(config, Arc::<FakeHost>::clone(&host)).unwrap();
  (server, host)
}

/// `(status, body)` of one HTTP/1.1 request.
fn http(port: u16, method: &str, path: &str, body: &str) -> (u16, String) {
  let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
  stream
    .set_read_timeout(Some(Duration::from_secs(5)))
    .unwrap();
  let request = format!(
    "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}",
    body.len()
  );
  stream.write_all(request.as_bytes()).unwrap();
  let mut text = String::new();
  stream.read_to_string(&mut text).unwrap();
  let (head, body) = text.split_once("\r\n\r\n").unwrap();
  let status = head.split(' ').nth(1).unwrap().parse().unwrap();
  (status, body.to_string())
}

/// WebSocket path with a session token for `pin`.
fn login(port: u16, pin: &str) -> String {
  let (status, body) = http(
    port,
    "POST",
    "/api/auth/pin",
    &json!({"pin": pin}).to_string(),
  );
  assert_eq!(status, 200, "{body}");
  let session: Value = serde_json::from_str(&body).unwrap();
  format!("/ws?token={}", session["token"].as_str().unwrap())
}

struct Phone(WebSocket<MaybeTlsStream<TcpStream>>);

impl Phone {
  /// Connect, or the HTTP status of the refused upgrade.
  fn connect(port: u16, path: &str) -> Result<Self, u16> {
    match tungstenite::connect(format!("ws://127.0.0.1:{port}{path}")) {
      Ok((socket, _)) => {
        if let MaybeTlsStream::Plain(stream) = socket.get_ref() {
          stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        }
        Ok(Self(socket))
      }
      Err(tungstenite::Error::Http(response)) => Err(response.status().as_u16()),
      Err(err) => panic!("{err}"),
    }
  }

  /// Next JSON message; fails after 5 s of silence.
  fn next(&mut self) -> Value {
    loop {
      if let Message::Text(text) = self.0.read().unwrap() {
        return serde_json::from_str(text.as_str()).unwrap();
      }
    }
  }

  /// Close code and reason, reading past other messages.
  fn closed(&mut self) -> (u16, String) {
    loop {
      if let Message::Close(Some(frame)) = self.0.read().unwrap() {
        return (frame.code.into(), frame.reason.to_string());
      }
    }
  }
}

fn wait_until(check: impl Fn() -> bool) {
  let start = Instant::now();
  while !check() {
    assert!(start.elapsed() < Duration::from_secs(5), "timed out");
    std::thread::sleep(Duration::from_millis(5));
  }
}

#[test]
fn remserver_start_stop_and_sync() {
  let dir = tempfile::tempdir().unwrap();
  std::fs::write(dir.path().join("index.html"), "Presenting Remote SPA").unwrap();
  let (mut first, _host) = server(dir.path());
  assert!(!first.status().running);
  let status = first.start(0, 6);
  let port = first.bound_port().unwrap();
  assert!(status.running && status.enabled && port > 0);
  assert_eq!((status.port, status.pin.len()), (port, 6));
  assert_eq!(
    http(port, "GET", "/", ""),
    (200, "Presenting Remote SPA".to_string())
  );

  let (mut second, host) = server(dir.path());
  let failed = second.sync_config(true, port, 6);
  assert!(!failed.running && failed.enabled && failed.error.is_some());
  let errors = host.errors.lock().unwrap().clone();
  assert_eq!(errors.len(), 1);
  assert_eq!(errors[0].code, AppErrorCode::PortInUse);
  assert_eq!(
    errors[0].message,
    format!("Could not start LAN Remote server on port {port}")
  );

  let stopped = first.stop();
  assert!(!stopped.running && !stopped.enabled);
  assert_eq!(first.bound_port(), None);

  let started = second.sync_config(true, port, 8);
  assert!(started.running && started.error.is_none());
  assert_eq!(started.pin.len(), 8);
  assert_eq!(second.sync_config(true, port, 8).pin, started.pin);
  assert_ne!(second.regenerate_pin().pin, started.pin);
  let off = second.sync_config(false, 7777, 8);
  assert!(!off.running && !off.enabled);
  assert_eq!(off.port, 7777);
  assert_eq!(host.statuses.lock().unwrap().len(), 5);
}

#[test]
fn remserver_socket_session() {
  let dir = tempfile::tempdir().unwrap();
  let (mut server, host) = server(dir.path());
  let pin = server.start(0, 6).pin;
  let port = server.bound_port().unwrap();
  assert_eq!(Phone::connect(port, "/ws").err(), Some(401));

  let path = login(port, &pin);
  let mut phone = Phone::connect(port, &path).unwrap();
  assert_eq!(phone.next()["type"], "state");
  wait_until(|| server.status().connected_clients.len() == 1);
  assert_eq!(server.status().connected_clients[0].ip, "127.0.0.1");

  let mut state = create_initial_output_state(BackgroundPriority::Slide, None, None, None, 0.0);
  state.content.lines = vec!["Amazing grace how sweet the sound".to_string()];
  server.broadcast_state(&state);
  assert_eq!(
    phone.next()["outputState"]["content"]["lines"],
    json!(["Amazing grace how sweet the sound"])
  );
  server.set_outputs_open(WindowsOpenPatch {
    output: Some(true),
    ..WindowsOpenPatch::default()
  });
  let reopened = phone.next();
  assert_eq!(reopened["outputsOpen"], json!({"output": true}));
  assert_eq!(
    reopened["outputState"]["content"]["lines"][0],
    "Amazing grace how sweet the sound"
  );

  phone
    .0
    .send(Message::text(
      r#"{"type":"command","command":{"type":"nextSlide"}}"#,
    ))
    .unwrap();
  wait_until(|| *host.commands.lock().unwrap() == vec![RemoteCommand::NextSlide]);

  assert!(server.revoke_all_sessions().connected_clients.is_empty());
  let reason = "Session revoked by operator";
  assert_eq!(phone.next(), json!({"type": "revoked", "reason": reason}));
  assert_eq!(phone.closed(), (4001, reason.to_string()));
  assert_eq!(Phone::connect(port, &path).err(), Some(401));
}

#[test]
fn remserver_snapshots() {
  let dir = tempfile::tempdir().unwrap();
  let (mut server, _host) = server(dir.path());
  let service_json = json!({
    "playlistName": "Sunday Service",
    "items": [{"id": "item-1", "kind": "song", "title": "Amazing Grace"}],
    "activeItemId": null,
    "insertIndex": 1
  });
  let deck_json = json!({
    "deckId": "way-maker", "title": "Way Maker", "kind": "song", "activeSlideIndex": 0,
    "groups": [{
      "groupIndex": 0, "sectionId": "s1", "sectionLabel": "Verse 1", "sectionType": "verse",
      "colorCss": "var(--section-verse)", "slides": [{"flatIndex": 0, "lines": ["You are here"]}]
    }]
  });
  let mut service: RemoteServiceSnapshot = serde_json::from_value(service_json.clone()).unwrap();
  let mut deck: RemoteDeckSnapshot = serde_json::from_value(deck_json.clone()).unwrap();
  server.set_service_snapshot(&service);
  server.set_deck_snapshot(Some(&deck));

  let pin = server.start(0, 6).pin;
  let port = server.bound_port().unwrap();
  let mut phone = Phone::connect(port, &login(port, &pin)).unwrap();
  assert_eq!(phone.next()["type"], "state");
  assert_eq!(
    phone.next(),
    json!({"type": "service", "service": service_json})
  );
  assert_eq!(phone.next(), json!({"type": "deck", "deck": deck_json}));

  service.active_item_id = Some("item-1".to_string());
  server.set_service_snapshot(&service);
  assert_eq!(phone.next()["service"]["activeItemId"], "item-1");
  deck.active_slide_index = Some(1);
  server.set_deck_snapshot(Some(&deck));
  assert_eq!(phone.next()["deck"]["activeSlideIndex"], 1);
  server.set_deck_snapshot(None);
  assert_eq!(phone.next(), json!({"type": "deck", "deck": null}));

  phone.0.close(None).unwrap();
  let _ = phone.0.flush();
  wait_until(|| server.status().connected_clients.is_empty());
}
