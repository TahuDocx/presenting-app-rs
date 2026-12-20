# Card 060: mark a song presented and set its collections (services::storage)
Milestone: M6.1 (library Recent filter, collections)
Tier: small
Size: base
Crate: presenting-services
Filter: storage_mark_
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\services\src\storage.rs
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\services\tests\storage_mark.rs (new)

Needs card 059 done (`patch_song_meta`, `update_song_section_type`).

## Goal
`mark_song_presented` stores `lastPresentedAt` and `set_song_collections` stores normalized
collections, like React, without touching other fields.

## Read (React, read only, only these lines)
- C:\Users\yahuariel\Documents\Code\presenting-app\src\main\services\storage.ts lines 621-643
- C:\Users\yahuariel\Documents\Code\presenting-app\tests\main\services\storage.test.ts lines 348-395

## Rust shape (copy signatures exactly; append to storage.rs)
    /// `lastPresentedAt` = `format_iso_timestamp(now_ms)`.
    pub fn mark_song_presented(paths: &DataPaths, slug: &str, now_ms: i64) -> AppResult<Song>
    pub fn set_song_collections(paths: &DataPaths, slug: &str, collections: &[String]) -> AppResult<Song>

## Tests
Write first, in `crates\services\tests\storage_mark.rs` (`#![allow(clippy::unwrap_used,
clippy::expect_used)]`, tempdir, `paths = resolve_data_paths(dir, None)`).
`T = 1_796_979_600_000` ms is `2026-12-11T09:00:00.000Z`.
- `storage_mark_presented_survives_rewrites` (React lines 348-369): import
  `"Title: Grace\n\n[Verse 1]\nAmazing grace"` (max 2); `mark_song_presented("grace", T)` ->
  `last_presented_at` Some(`2026-12-11T09:00:00.000Z`); `list_songs().songs[0]` has it; after
  `update_song_properties` (title `Grace (New)`, tags `["hymn"]`) and
  `update_song_section_type("grace","Verse 1","chorus")`, `read_song` still has it;
  `duplicate_song("grace").last_presented_at` == None.
- `storage_mark_collections` (React lines 371-395): import as above, mark at T;
  `set_song_collections("grace", [" Sunday Worship ","Hymns","sunday worship",""])` ->
  `["Sunday Worship","Hymns"]`; `read_song` has those collections, the same
  `last_presented_at`, lyrics containing `Amazing grace`; slug `missing` -> NotFound.
Vectors verified: React storage.test.ts 9 passed (vitest) 2026-12-20; T from node
`Date.parse('2026-12-11T09:00:00.000Z')` = 1796979600000 (2026-12-20).

## Port notes
- Both are `patch_song_meta(paths, slug, |m| ..)` one-liners; collections via `normalize_tags`.
- ISO text: `presenting_infra::logging::format_iso_timestamp`.

## Edits outside the new code
- None.

## Out of scope
- UI Recent filter (ui::filters is done).
