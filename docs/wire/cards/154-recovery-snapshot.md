# Card 154: recovery session snapshot type and builder
Milestone: M33 (crash recovery)
Tier: small
Size: large
Crate: presenting-core
Filter: recovery::tests::recovery_
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\core\src\recovery.rs (new)
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\core\src\lib.rs

Split out of card 035 (type plus builder). Uses `core::types::OutputState` and `create_initial_output_state`, which exist.

## Goal

`RecoverySessionSnapshot` serializes like the TS type and `build_recovery_snapshot` fills schema version 1 and
the caller's time.

## Read (React, read only, only these lines)

- C:\Users\yahuariel\Documents\Code\presenting-app\src\shared\types.ts lines 1086-1094: `RecoverySessionSnapshot`
- C:\Users\yahuariel\Documents\Code\presenting-app\src\renderer\model\data\reliability.ts lines 27-49: `buildRecoverySnapshot`

## Rust shape (copy exactly; you write only the function body)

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
    pub fn build_recovery_snapshot(input: RecoveryInput, saved_at: &str) -> RecoverySessionSnapshot

## Tests

Write first, in `recovery.rs`, inside `#[cfg(test)] mod tests` with `#[allow(clippy::unwrap_used, clippy::expect_used)]`,
`use super::*;`, `use crate::types::{BackgroundPriority, InitialOutputMode, create_initial_output_state};`,
`use serde_json::json;`. Every test name starts with `recovery_`. Helpers:

    fn output_state() -> OutputState {
      create_initial_output_state(BackgroundPriority::Slide, None, None, Some(InitialOutputMode::Black), 0.0)
    }
    fn input(kind: Option<RecoveryDeckKind>) -> RecoveryInput   // all ids and the index None, deck kind `kind`, output_state()

- `recovery_snapshot_with_live_song`: `RecoveryInput { active_playlist_id: Some("pl-1"), active_service_item_id: Some("a"),
  active_deck_slug: Some("way-maker"), active_slide_index: Some(3), ..input(Some(RecoveryDeckKind::Song)) }` with
  `saved_at` `"2026-12-18T10:00:00.000Z"`; `serde_json::to_value(&snapshot)` == `json!({"schemaVersion":1,
  "savedAt":"2026-12-18T10:00:00.000Z","activePlaylistId":"pl-1","activeServiceItemId":"a","activeDeckKind":"song",
  "activeDeckSlug":"way-maker","activeSlideIndex":3,"outputState": serde_json::to_value(output_state()).unwrap()})`;
  parsing that JSON back with `serde_json::from_value::<RecoverySessionSnapshot>` equals `snapshot`
- `recovery_snapshot_nulls_and_deck_kinds`: `build_recovery_snapshot(input(None), "2026-12-18T10:00:00.000Z")`
  serializes `activePlaylistId`, `activeServiceItemId`, `activeDeckKind`, `activeDeckSlug`, `activeSlideIndex`
  all as JSON `null` (the keys are present) and `schemaVersion` 1; deck kind `Song`, `Presentation`, `Bible` serialize
  `activeDeckKind` as `"song"`, `"presentation"`, `"bible"`

Vectors verified: the TS builder bundled with esbuild
(`node.exe node_modules/esbuild/bin/esbuild src/renderer/model/data/reliability.ts --bundle --platform=node --format=cjs --outfile=<scratch>.js`)
and called with `savedAt` `2026-12-18T10:00:00.000Z` for a live song, all-null, bible, and presentation input printed exactly the
JSON above (key order `schemaVersion, savedAt, activePlaylistId, ...`), node 26, 2026-12-18; no React test file covers it.
Dry run: shapes + tests compile (cargo test --no-run), 2026-12-18.

## Port notes

- The nullable fields are plain `Option<T>` with NO `skip_serializing_if`: TS writes `null`, never omits the key.
- `savedAt ?? new Date().toISOString()`: the Rust function takes the time as a parameter; it never reads the clock.
- `activeDeckKind` has an inline TS union, so the enum name `RecoveryDeckKind` is local to this card.

## Edits outside the new code

- `C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\core\src\lib.rs`: add `pub mod recovery;` keeping the `pub mod` lines in alphabetical order.

## Out of scope

- Backup and recovery IPC wrappers in `reliability.ts`, file writing (services), Cargo.toml.
