//! remote_server::socket -- One phone's WebSocket: first pushes, commands, and queries.
//! Layer: remote-server  Rank: 3 (protocol, messages, shared)
//! Invariant: a phone gets the cached state before any later broadcast.

use std::sync::Arc;

use axum::extract::ws::{CloseFrame, Message, WebSocket};
use presenting_core::error::AppResult;
use presenting_core::remote_model::RemoteConnectedClient;
use presenting_core::time::format_iso_timestamp;
use serde_json::Value;
use tokio::sync::mpsc;

use crate::messages::{RemoteQuery, RemoteQueryData, RemoteWsServerMessage};
use crate::protocol::{parse_remote_command, parse_remote_query, read_safe_integer};
use crate::sessions::SessionIdentity;
use crate::shared::{Client, Outgoing, RemoteHost, Shared, now_ms, to_json};

/// Close code phones read as "session ended".
pub const CLOSE_CODE: u16 = 4001;

fn run_query(host: &dyn RemoteHost, query: &RemoteQuery) -> AppResult<RemoteQueryData> {
  Ok(match query {
    RemoteQuery::SearchSongs { text } => RemoteQueryData::SearchSongs {
      songs: host.search_songs(text)?,
    },
    RemoteQuery::ListTranslations => RemoteQueryData::ListTranslations {
      translations: host.list_translations()?,
    },
    RemoteQuery::LookupPassage {
      translation_id,
      reference,
    } => RemoteQueryData::LookupPassage {
      result: host.lookup_passage(translation_id, reference)?,
    },
  })
}

fn query_error(id: i64, error: String) -> RemoteWsServerMessage {
  RemoteWsServerMessage::QueryResult {
    id,
    ok: false,
    data: None,
    error: Some(error),
  }
}

/// Act on one frame from a phone; replies go to `queue`. Frames of an unknown type are ignored.
/// Call it inside the tokio runtime: queries run on a blocking thread.
pub fn handle_frame(shared: &Arc<Shared>, queue: &mpsc::UnboundedSender<Outgoing>, bytes: &[u8]) {
  let reply = |message: &RemoteWsServerMessage| {
    let _ = queue.send(Outgoing::Text(to_json(message)));
  };
  let Ok(frame) = serde_json::from_slice::<Value>(bytes) else {
    reply(&RemoteWsServerMessage::Error {
      message: "Malformed JSON payload".to_string(),
    });
    return;
  };
  match frame.get("type").and_then(Value::as_str) {
    Some("command") => match parse_remote_command(frame.get("command").unwrap_or(&Value::Null)) {
      Some(command) => shared.host.on_command(command),
      None => reply(&RemoteWsServerMessage::Error {
        message: "Unsupported remote command".to_string(),
      }),
    },
    Some("query") => {
      let id = read_safe_integer(frame.get("id")).unwrap_or(-1);
      let Some(query) = parse_remote_query(frame.get("query").unwrap_or(&Value::Null)) else {
        reply(&query_error(id, "Unsupported remote query".to_string()));
        return;
      };
      let (shared, queue) = (Arc::clone(shared), queue.clone());
      tokio::task::spawn_blocking(move || {
        let message = match run_query(shared.host.as_ref(), &query) {
          Ok(data) => RemoteWsServerMessage::QueryResult {
            id,
            ok: true,
            data: Some(data),
            error: None,
          },
          Err(err) => query_error(id, err.message),
        };
        let _ = queue.send(Outgoing::Text(to_json(&message)));
      });
    }
    _ => {}
  }
}

/// Queue the cached messages for a new phone and add it to the client list. Returns the socket id.
/// A second socket with the same session replaces the first in the list.
pub fn add_client(
  shared: &Shared,
  identity: SessionIdentity,
  queue: &mpsc::UnboundedSender<Outgoing>,
) -> u64 {
  let mut inner = shared.inner();
  let mut first = vec![inner.state_message()];
  if let Some(service) = inner.service.clone() {
    first.push(RemoteWsServerMessage::Service { service });
  }
  if let Some(deck) = inner.deck.clone() {
    first.push(RemoteWsServerMessage::Deck { deck: Some(deck) });
  }
  for message in &first {
    let _ = queue.send(Outgoing::Text(to_json(message)));
  }
  inner.next_socket_id += 1;
  let socket_id = inner.next_socket_id;
  inner.clients.retain(|c| c.info.id != identity.client_id);
  inner.clients.push(Client {
    socket_id,
    info: RemoteConnectedClient {
      id: identity.client_id,
      ip: identity.ip,
      label: identity.label,
      connected_at: format_iso_timestamp(now_ms()),
    },
    queue: queue.clone(),
  });
  socket_id
}

/// Take a closed socket off the client list; false when it was already gone or replaced.
pub fn remove_client(shared: &Shared, socket_id: u64) -> bool {
  let mut inner = shared.inner();
  let before = inner.clients.len();
  inner.clients.retain(|c| c.socket_id != socket_id);
  inner.clients.len() != before
}

/// Serve one authenticated phone until either side closes.
pub async fn run_socket(shared: Arc<Shared>, mut socket: WebSocket, identity: SessionIdentity) {
  let (queue, mut outgoing) = mpsc::unbounded_channel();
  let socket_id = add_client(&shared, identity, &queue);
  shared.emit_status();

  loop {
    tokio::select! {
      item = outgoing.recv() => match item {
        Some(Outgoing::Text(text)) => {
          if socket.send(Message::Text(text.into())).await.is_err() {
            break;
          }
        }
        Some(Outgoing::Close(reason)) => {
          let frame = CloseFrame { code: CLOSE_CODE, reason: reason.into() };
          let _ = socket.send(Message::Close(Some(frame))).await;
          break;
        }
        None => break,
      },
      frame = socket.recv() => match frame {
        Some(Ok(Message::Text(text))) => handle_frame(&shared, &queue, text.as_bytes()),
        Some(Ok(Message::Binary(bytes))) => handle_frame(&shared, &queue, &bytes),
        Some(Ok(Message::Close(_)) | Err(_)) | None => break,
        Some(Ok(_)) => {}
      },
    }
  }

  if remove_client(&shared, socket_id) {
    shared.emit_status();
  }
}
