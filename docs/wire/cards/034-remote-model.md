# Card 034: phone remote service snapshot and insert slot
Milestone: M19 (phone remote: service plan snapshot, insert slot index and label)
Tier: small
Size: large
Crate: presenting-core
Filter: remote_model::tests::snapshot_
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\core\src\remote_model.rs (new)
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\core\src\lib.rs

Needs card 150 done (`core::service::{ServiceItem, ServiceItemKind, ServicePlaylist}`).

## Goal

`build_remote_service_snapshot`, `resolve_remote_insert_index`, `format_insert_slot_label` and the remote
snapshot types behave and serialize exactly like the React ones.

## Read (React, read only, only these lines)

- C:\Users\yahuariel\Documents\Code\presenting-app\src\shared\types.ts lines 1140-1156: `RemoteServiceItem`, `RemoteServiceSnapshot`
- C:\Users\yahuariel\Documents\Code\presenting-app\src\renderer\model\data\remote.ts lines 16-52: `resolveRemoteInsertIndex`, `buildRemoteServiceSnapshot`
- C:\Users\yahuariel\Documents\Code\presenting-app\src\remote\remote-model.ts lines 8-18: `RemoteTab`, `formatInsertSlotLabel`
- C:\Users\yahuariel\Documents\Code\presenting-app\tests\renderer\lib\remote-service.test.ts lines 13-57: all three tests
- C:\Users\yahuariel\Documents\Code\presenting-app\tests\renderer\remote\remote-model.test.ts lines 13-32 and 34-39: `makeSnapshot` and the first test

## Rust shape (copy exactly; you write only the function bodies)

    //! core::remote_model -- Phone remote service snapshot, insert slot, and local countdown math.
    //! Layer: core  Rank: 3 (imports core::service, core::service_plan, core::types)
    //! Invariant: phone adds land after the live item, else at the end; countdown time is computed locally.

    use serde::{Deserialize, Serialize};

    use crate::service::{ServiceItem, ServiceItemKind, ServicePlaylist};

    /// One service plan row as the phone remote sees it (`RemoteServiceItem` in TS).
    #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
    #[serde(rename_all = "camelCase")]
    pub struct RemoteServiceItem {
      /// Row id.
      pub id: String,
      /// Row kind.
      pub kind: ServiceItemKind,
      /// Row title.
      pub title: String,
      /// Secondary line; omitted when empty.
      #[serde(default, skip_serializing_if = "Option::is_none")]
      pub subtitle: Option<String>,
    }

    /// Service plan snapshot Control publishes to phone remotes (`RemoteServiceSnapshot` in TS).
    #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
    #[serde(rename_all = "camelCase")]
    pub struct RemoteServiceSnapshot {
      /// Playlist name, `null` when no playlist is open.
      pub playlist_name: Option<String>,
      /// Rows in order.
      pub items: Vec<RemoteServiceItem>,
      /// Live row id, `null` when none (or unknown).
      pub active_item_id: Option<String>,
      /// Index the next phone add lands at (after the live item, else the end).
      pub insert_index: usize,
    }

    /// Tab of the phone remote app (`RemoteTab` in TS).
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
    #[serde(rename_all = "camelCase")]
    pub enum RemoteTab {
      /// Slide control.
      Control,
      /// Service plan.
      Service,
      /// Song search.
      Song,
      /// Bible lookup.
      Bible,
    }

    /// Index a phone add lands at: right after the live item, else the end.
    /// `None`, an empty id, or an unknown id gives `items.len()`.
    #[must_use]
    pub fn resolve_remote_insert_index(items: &[ServiceItem], active_item_id: Option<&str>) -> usize

    /// Build the snapshot sent to phone remotes: display fields only (no notes, verses, or media paths).
    /// An unknown or empty `active_item_id` becomes `None`; an empty subtitle is dropped.
    #[must_use]
    pub fn build_remote_service_snapshot(
      playlist: Option<&ServicePlaylist>,
      active_item_id: Option<&str>,
    ) -> RemoteServiceSnapshot

    /// `AFTER NN` (1-based live row, two digits) or `AT END`.
    /// `AT END` for no snapshot, `insert_index` 0, or `insert_index` at or past the item count.
    #[must_use]
    pub fn format_insert_slot_label(snapshot: Option<&RemoteServiceSnapshot>) -> String

## Tests

Write first, in `remote_model.rs`, inside `#[cfg(test)] mod tests` with
`#[allow(clippy::unwrap_used, clippy::expect_used)]`, `use super::*;`, `use serde_json::json;`. Every test name
starts with `snapshot_`. Helpers:

    fn playlist(items: serde_json::Value) -> ServicePlaylist   // from_value of {"schemaVersion":1,"id":"pl-1",
                                                               // "name":"Sunday Service","createdAt":"2026-12-14T00:00:00.000Z",
                                                               // "updatedAt":"2026-12-14T00:00:00.000Z","items":items}
    fn react_items() -> serde_json::Value   // json!([
      // {"id":"a","kind":"song","title":"Way Maker","subtitle":"Key E · 6 slides","songSlug":"way-maker"},
      // {"id":"b","kind":"verse","title":"John 3:16","subtitle":"KJV · 1 verse"},
      // {"id":"c","kind":"note","title":"Offering","note":"Pass the plates"}])
    fn snapshot(insert_index: usize, count: usize) -> RemoteServiceSnapshot   // playlist_name Some("Sunday"),
      // `count` rows (id "i{idx}", kind Note, title "Item {idx+1}", subtitle None), active_item_id None

- `snapshot_insert_index_after_live_item_or_end`, on `playlist(react_items()).items`, active id -> index:
  `Some("a")` -> 1; `Some("c")` -> 3; `None` -> 3; `Some("missing")` -> 3; `Some("")` -> 3; empty list with `None` -> 0
- `snapshot_has_only_display_fields`: `serde_json::to_value(build_remote_service_snapshot(Some(&pl), Some("b")))` ==
  `json!({"playlistName":"Sunday Service","items":[{"id":"a","kind":"song","title":"Way Maker","subtitle":"Key E · 6 slides"},
  {"id":"b","kind":"verse","title":"John 3:16","subtitle":"KJV · 1 verse"},{"id":"c","kind":"note","title":"Offering"}],
  "activeItemId":"b","insertIndex":2})`; with `None` for the playlist and `Some("b")`:
  `json!({"playlistName":null,"items":[],"activeItemId":null,"insertIndex":0})`
- `snapshot_drops_unknown_active_and_empty_subtitle`: playlist `name` "Sunday Service" with items
  `[{"id":"a","kind":"song","title":"A","subtitle":""},{"id":"b","kind":"note","title":"B","note":"secret"}]`; snapshot JSON always has
  `"items":[{"id":"a","kind":"song","title":"A"},{"id":"b","kind":"note","title":"B"}]`; (active, `activeItemId`, `insertIndex`):
  `Some("a")` -> `"a"`, 1; `Some("zz")` -> `null`, 2; `None` -> `null`, 2; `Some("")` -> `null`, 2. A playlist with
  `items` `[]` and `Some("a")` -> `json!({"playlistName":"Sunday Service","items":[],"activeItemId":null,"insertIndex":0})`
- `snapshot_slot_label_after_live_item_or_at_end` (`snapshot(insert_index, count)` -> label): (2,4) `"AFTER 02"`; (4,4) `"AT END"`;
  (0,0) `"AT END"`; `None` -> `"AT END"`; (1,3) `"AFTER 01"`; (9,12) `"AFTER 09"`; (10,12) `"AFTER 10"`
- `snapshot_tab_strings`: `serde_json::to_value` of `Control`, `Service`, `Song`, `Bible` == `"control"`, `"service"`, `"song"`, `"bible"`

Vectors verified: `& "$env:APPDATA\fnm\node-versions\v26.13.1\installation\node.exe" node_modules/vitest/vitest.mjs run tests/renderer/lib/remote-service.test.ts`
-> `Tests  3 passed (3)`, and `.../tests/renderer/remote/remote-model.test.ts` -> `Tests  5 passed (5)`; the extra values (empty subtitle,
unknown or empty active id, labels 1/9/10) were printed from `remote.ts` and `remote-model.ts` bundled with esbuild
(`node.exe node_modules/esbuild/bin/esbuild <file> --bundle --platform=node --format=cjs --outfile=<scratch>.js`), 2026-12-18;
reference Rust bodies gave 0 mismatches.
Dry run: shapes + tests compile (cargo test --no-run), 2026-12-18.

## Port notes

- `active_item_id ? findIndex(...) : -1` and `active_index >= 0 ? active_index + 1 : items.length`: an empty id is falsy, so it counts as no id.
- `...(item.subtitle ? { subtitle } : {})`: keep the subtitle only when it is not empty (`filter(|s| !s.is_empty())`).
- `known_active`: the active id only when it is non-empty and some row has that id; `insert_index` is computed from `known_active`, not the raw id.
- `playlist_name` and `active_item_id` are plain `Option` without `skip_serializing_if`: `None` must serialize as `null`.
- `String(n).padStart(2, '0')` -> `format!("{n:02}")`; `AFTER` + space + that.

## Edits outside the new code

- `C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\core\src\lib.rs`: add `pub mod remote_model;` keeping the `pub mod` lines in alphabetical order.

## Out of scope

- Countdown and list-reorder helpers (card 153), the IPC wrappers in `remote.ts`, Cargo.toml.
