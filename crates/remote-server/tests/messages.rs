//! JSON of the server messages.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use presenting_remote_server::messages::*;
use serde_json::json;

#[test]
fn wsmsg_json() {
  let json_of = |m: &RemoteWsServerMessage| serde_json::to_value(m).unwrap();
  assert_eq!(
    json_of(&RemoteWsServerMessage::Deck { deck: None }),
    json!({"type": "deck", "deck": null})
  );
  assert_eq!(
    json_of(&RemoteWsServerMessage::QueryResult {
      id: 4,
      ok: false,
      data: None,
      error: Some("Unsupported remote query".to_string())
    }),
    json!({"type": "queryResult", "id": 4, "ok": false, "error": "Unsupported remote query"})
  );
  assert_eq!(
    json_of(&RemoteWsServerMessage::QueryResult {
      id: 1,
      ok: true,
      data: Some(RemoteQueryData::SearchSongs { songs: vec![] }),
      error: None
    }),
    json!({"type": "queryResult", "id": 1, "ok": true, "data": {"kind": "searchSongs", "songs": []}})
  );
}
