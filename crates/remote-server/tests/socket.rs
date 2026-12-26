//! Frames from a phone, first pushes, and the client list.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::path::Path;
use std::sync::Arc;

use presenting_core::remote_model::{RemoteCommand, RemoteServiceSnapshot};
use presenting_remote_server::sessions::SessionIdentity;
use presenting_remote_server::shared::{Outgoing, Shared};
use presenting_remote_server::socket::{add_client, handle_frame, remove_client};
use serde_json::{Value, json};
use support::{FakeHost, config};
use tokio::sync::mpsc;

fn shared() -> (Arc<Shared>, Arc<FakeHost>) {
  let (config, host) = config(Path::new("unused"));
  let shared = Shared::new(config, Arc::<FakeHost>::clone(&host));
  (Arc::new(shared), host)
}

fn text(item: Option<Outgoing>) -> Value {
  match item {
    Some(Outgoing::Text(text)) => serde_json::from_str(&text).unwrap(),
    other => panic!("expected text, got {other:?}"),
  }
}

fn identity(client_id: &str) -> SessionIdentity {
  SessionIdentity {
    client_id: client_id.to_string(),
    ip: "10.0.0.2".to_string(),
    label: "iPhone".to_string(),
  }
}

#[test]
fn remsock_commands() {
  let (shared, host) = shared();
  let (queue, mut replies) = mpsc::unbounded_channel();
  handle_frame(
    &shared,
    &queue,
    br#"{"type":"command","command":{"type":"nextSlide"}}"#,
  );
  assert_eq!(
    *host.commands.lock().unwrap(),
    vec![RemoteCommand::NextSlide]
  );
  for ignored in [&br#"{"type":"ping"}"#[..], b"{}", b"[]", b"null"] {
    handle_frame(&shared, &queue, ignored);
  }
  assert!(replies.try_recv().is_err());

  handle_frame(
    &shared,
    &queue,
    br#"{"type":"command","command":{"type":"dropDatabase"}}"#,
  );
  assert_eq!(
    text(replies.try_recv().ok()),
    json!({"type": "error", "message": "Unsupported remote command"})
  );
  handle_frame(&shared, &queue, br#"{"type":"command"}"#);
  assert_eq!(
    text(replies.try_recv().ok())["message"],
    "Unsupported remote command"
  );
  handle_frame(&shared, &queue, b"{oops");
  assert_eq!(
    text(replies.try_recv().ok()),
    json!({"type": "error", "message": "Malformed JSON payload"})
  );
  assert_eq!(host.commands.lock().unwrap().len(), 1);
}

#[test]
fn remsock_queries() {
  let runtime = tokio::runtime::Runtime::new().unwrap();
  runtime.block_on(async {
    let (shared, _host) = shared();
    let (queue, mut replies) = mpsc::unbounded_channel();
    for (frame, expected) in [
      (
        json!({"type": "query", "id": 1, "query": {"kind": "searchSongs", "text": "grace"}}),
        json!({"type": "queryResult", "id": 1, "ok": true, "data": {
          "kind": "searchSongs", "songs": [{"slug": "amazing-grace", "title": "Amazing Grace"}]
        }}),
      ),
      (
        json!({"type": "query", "id": 2, "query": {"kind": "listTranslations"}}),
        json!({"type": "queryResult", "id": 2, "ok": true, "data": {
          "kind": "listTranslations", "translations": [{
            "id": "kjv", "name": "King James Version", "abbreviation": "KJV", "language": "en",
            "bookCount": 66
          }]
        }}),
      ),
      (
        json!({"type": "query", "id": 3, "query": {
          "kind": "lookupPassage", "translationId": "kjv", "reference": "Nope 99:99"
        }}),
        json!({"type": "queryResult", "id": 3, "ok": false,
          "error": "Bible reference not recognized: \"Nope 99:99\"."}),
      ),
      (
        json!({"type": "query", "id": 4, "query": {"kind": "dropTables"}}),
        json!({"type": "queryResult", "id": 4, "ok": false, "error": "Unsupported remote query"}),
      ),
      (
        json!({"type": "query", "id": "x"}),
        json!({"type": "queryResult", "id": -1, "ok": false, "error": "Unsupported remote query"}),
      ),
    ] {
      handle_frame(&shared, &queue, frame.to_string().as_bytes());
      assert_eq!(text(replies.recv().await), expected);
    }
  });
}

#[test]
fn remsock_client_list() {
  let (shared, _host) = shared();
  let service: RemoteServiceSnapshot = serde_json::from_value(json!({
    "playlistName": "Sunday Service", "items": [], "activeItemId": null, "insertIndex": 0
  }))
  .unwrap();
  let (queue, mut pushed) = mpsc::unbounded_channel();
  let first = add_client(&shared, identity("a"), &queue);
  assert_eq!(text(pushed.try_recv().ok())["type"], "state");
  assert!(pushed.try_recv().is_err());

  shared.inner().service = Some(service);
  let second = add_client(&shared, identity("a"), &queue);
  assert_eq!(text(pushed.try_recv().ok())["type"], "state");
  assert_eq!(
    text(pushed.try_recv().ok())["service"]["playlistName"],
    "Sunday Service"
  );
  add_client(&shared, identity("b"), &queue);
  let ids: Vec<String> = shared
    .inner()
    .clients
    .iter()
    .map(|c| c.info.id.clone())
    .collect();
  assert_eq!(ids, ["a", "b"]);
  assert!(!remove_client(&shared, first));
  assert!(remove_client(&shared, second));
  assert_eq!(shared.inner().clients.len(), 1);
}
