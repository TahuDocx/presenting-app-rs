//! remote_server::messages -- WebSocket message types between the server and phones.
//! Layer: remote-server  Rank: 0 (core types and serde only)
//! Invariant: JSON is the same as React's `RemoteWsServerMessage`; the phone bundle is unchanged.

use presenting_core::bible::{BibleLookupResult, BibleTranslationInfo};
use presenting_core::remote_model::{RemoteDeckSnapshot, RemoteServiceSnapshot};
use presenting_core::search::RemoteSongHit;
use presenting_core::types::OutputState;
use presenting_core::workspace::WindowsOpenPatch;
use serde::Serialize;

/// Read-only question from a phone (`RemoteQuery`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RemoteQuery {
  /// Songs matching a text; empty lists the library.
  SearchSongs {
    /// Search text.
    text: String,
  },
  /// Installed Bible translations.
  ListTranslations,
  /// Verses of a typed reference.
  LookupPassage {
    /// Translation id.
    translation_id: String,
    /// Reference text.
    reference: String,
  },
}

/// Answer to a `RemoteQuery` (`RemoteQueryData`).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(
  tag = "kind",
  rename_all = "camelCase",
  rename_all_fields = "camelCase"
)]
pub enum RemoteQueryData {
  /// Song hits.
  SearchSongs {
    /// Hits in rank order.
    songs: Vec<RemoteSongHit>,
  },
  /// Translations.
  ListTranslations {
    /// Installed translations.
    translations: Vec<BibleTranslationInfo>,
  },
  /// Passage.
  LookupPassage {
    /// Lookup result.
    result: BibleLookupResult,
  },
}

/// Message the server sends to phones (`RemoteWsServerMessage`).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(
  tag = "type",
  rename_all = "camelCase",
  rename_all_fields = "camelCase"
)]
pub enum RemoteWsServerMessage {
  /// Output mirror.
  State {
    /// Current output state.
    output_state: Box<OutputState>,
    /// Open output windows, when known.
    #[serde(skip_serializing_if = "Option::is_none")]
    outputs_open: Option<WindowsOpenPatch>,
  },
  /// Service plan.
  Service {
    /// Snapshot.
    service: RemoteServiceSnapshot,
  },
  /// Active deck; `null` when there is none.
  Deck {
    /// Snapshot.
    deck: Option<RemoteDeckSnapshot>,
  },
  /// Query answer: `data` when `ok`, else `error`.
  QueryResult {
    /// Id the phone sent, or -1.
    id: i64,
    /// Success flag.
    ok: bool,
    /// Answer.
    #[serde(skip_serializing_if = "Option::is_none")]
    data: Option<RemoteQueryData>,
    /// Error text.
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
  },
  /// Session ended by the operator.
  Revoked {
    /// Reason text.
    reason: String,
  },
  /// Bad input from this phone.
  Error {
    /// Error text.
    message: String,
  },
}
