//! core::recovery -- Crash-recovery session snapshot type and builder.
//! Layer: core  Rank: 1 (imports core::types)
//! Invariant: JSON keys are camelCase exactly as `shared/types.ts`; nullable fields always serialize (`null`).

use serde::{Deserialize, Serialize};

use crate::types::OutputState;

/// Current on-disk schema version of the recovery session file.
pub const CURRENT_RECOVERY_VERSION: u32 = 1;

/// Kind of deck that was live (`activeDeckKind` in TS, which has no type name).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RecoveryDeckKind {
  /// A song deck.
  Song,
  /// A presentation deck.
  Presentation,
  /// A scripture deck.
  Bible,
}

/// Live studio state saved for crash recovery (`RecoverySessionSnapshot` in TS).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecoverySessionSnapshot {
  /// On-disk schema version.
  pub schema_version: u32,
  /// ISO time the snapshot was taken.
  pub saved_at: String,
  /// Open playlist id.
  pub active_playlist_id: Option<String>,
  /// Live service row id.
  pub active_service_item_id: Option<String>,
  /// Live deck kind.
  pub active_deck_kind: Option<RecoveryDeckKind>,
  /// Live deck slug or id.
  pub active_deck_slug: Option<String>,
  /// Live slide index.
  pub active_slide_index: Option<u32>,
  /// Output state at that moment.
  pub output_state: OutputState,
}

/// Live studio state to snapshot (the argument of `buildRecoverySnapshot` in TS, minus `savedAt`).
#[derive(Debug, Clone, PartialEq)]
pub struct RecoveryInput {
  /// Open playlist id.
  pub active_playlist_id: Option<String>,
  /// Live service row id.
  pub active_service_item_id: Option<String>,
  /// Live deck kind.
  pub active_deck_kind: Option<RecoveryDeckKind>,
  /// Live deck slug or id.
  pub active_deck_slug: Option<String>,
  /// Live slide index.
  pub active_slide_index: Option<u32>,
  /// Output state at that moment.
  pub output_state: OutputState,
}

/// Build a serializable snapshot from `input`: schema version `CURRENT_RECOVERY_VERSION` and the
/// caller's ISO `saved_at` (React defaults it to the current time; the caller supplies it here).
#[must_use]
pub fn build_recovery_snapshot(input: RecoveryInput, saved_at: &str) -> RecoverySessionSnapshot {
  RecoverySessionSnapshot {
    schema_version: CURRENT_RECOVERY_VERSION,
    saved_at: saved_at.to_string(),
    active_playlist_id: input.active_playlist_id,
    active_service_item_id: input.active_service_item_id,
    active_deck_kind: input.active_deck_kind,
    active_deck_slug: input.active_deck_slug,
    active_slide_index: input.active_slide_index,
    output_state: input.output_state,
  }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
  use super::*;
  use crate::types::{BackgroundPriority, InitialOutputMode, create_initial_output_state};
  use serde_json::json;

  fn output_state() -> OutputState {
    create_initial_output_state(
      BackgroundPriority::Slide,
      None,
      None,
      Some(InitialOutputMode::Black),
      0.0,
    )
  }

  fn input(kind: Option<RecoveryDeckKind>) -> RecoveryInput {
    RecoveryInput {
      active_playlist_id: None,
      active_service_item_id: None,
      active_deck_kind: kind,
      active_deck_slug: None,
      active_slide_index: None,
      output_state: output_state(),
    }
  }

  #[test]
  fn recovery_snapshot_with_live_song() {
    let snapshot = build_recovery_snapshot(
      RecoveryInput {
        active_playlist_id: Some("pl-1".to_string()),
        active_service_item_id: Some("a".to_string()),
        active_deck_slug: Some("way-maker".to_string()),
        active_slide_index: Some(3),
        ..input(Some(RecoveryDeckKind::Song))
      },
      "2026-12-18T10:00:00.000Z",
    );
    let value = serde_json::to_value(&snapshot).unwrap();
    assert_eq!(
      value,
      json!({
        "schemaVersion": 1,
        "savedAt": "2026-12-18T10:00:00.000Z",
        "activePlaylistId": "pl-1",
        "activeServiceItemId": "a",
        "activeDeckKind": "song",
        "activeDeckSlug": "way-maker",
        "activeSlideIndex": 3,
        "outputState": serde_json::to_value(output_state()).unwrap()
      })
    );
    let roundtrip: RecoverySessionSnapshot = serde_json::from_value(value).unwrap();
    assert_eq!(roundtrip, snapshot);
  }

  #[test]
  fn recovery_snapshot_nulls_and_deck_kinds() {
    let snapshot = build_recovery_snapshot(input(None), "2026-12-18T10:00:00.000Z");
    let value = serde_json::to_value(&snapshot).unwrap();
    let obj = value.as_object().unwrap();
    assert_eq!(obj.get("schemaVersion"), Some(&json!(1)));
    for key in [
      "activePlaylistId",
      "activeServiceItemId",
      "activeDeckKind",
      "activeDeckSlug",
      "activeSlideIndex",
    ] {
      assert!(obj.contains_key(key), "missing key {key}");
      assert_eq!(obj.get(key), Some(&json!(null)), "expected null for {key}");
    }

    for (kind, expected) in [
      (RecoveryDeckKind::Song, "song"),
      (RecoveryDeckKind::Presentation, "presentation"),
      (RecoveryDeckKind::Bible, "bible"),
    ] {
      let s = build_recovery_snapshot(input(Some(kind)), "2026-12-18T10:00:00.000Z");
      let v = serde_json::to_value(&s).unwrap();
      assert_eq!(v.get("activeDeckKind"), Some(&json!(expected)));
    }
  }
}
