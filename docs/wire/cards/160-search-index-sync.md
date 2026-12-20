# Card 160: incremental search index sync, upsert and remove (services)
Milestone: M15 (library search)
Tier: small
Size: large
Crate: presenting-services
Filter: search_sync_
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\services\src\search.rs
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\services\tests\search_sync.rs (new)

Needs card 159 done.

## Goal
`sync_search_index`, `upsert_song_in_index`, `upsert_presentation_in_index` and
`remove_search_item` keep `library.sqlite` in step with the files like React, rebuilding the
whole index when the database is corrupt.

## Read (React, read only, only these lines)
- C:\Users\yahuariel\Documents\Code\presenting-app\src\main\services\search.ts lines 361-560
- C:\Users\yahuariel\Documents\Code\presenting-app\tests\main\services\search.test.ts lines 126-212
- Rust: crates\services\src\search.rs (card 159)

## Rust shape (copy signatures exactly; append to search.rs)
    pub fn sync_search_index(paths: &DataPaths) -> AppResult<RebuildSearchIndexResult>
    pub fn upsert_song_in_index(paths: &DataPaths, song: &Song) -> AppResult<()>
    pub fn upsert_presentation_in_index(paths: &DataPaths, presentation: &Presentation) -> AppResult<()>
    pub fn remove_search_item(paths: &DataPaths, kind: SearchItemKind, slug: &str) -> AppResult<()>

## Tests
Write first, in `crates\services\tests\search_sync.rs` (`#![allow(clippy::unwrap_used,
clippy::expect_used)]`, tempdir, `paths = resolve_data_paths(dir, None)`). Copy the helpers
`write_song`, `write_pres`, `fts_slugs` from `crates\services\tests\search_rebuild.rs`.
Build a `Song` for upserts with `serde_json::from_value(json!({...}))` (fields of
`presenting_core::content::Song`: schemaVersion, slug, title, tags, collections, lyricsRaw,
sections `[]`; add any other required field the struct has).
- `search_sync_upsert_replaces_song_row` (React lines 126-153): write song `original-title`
  (title `Original Title`, lyrics `Alpha beta gamma`); `upsert_song_in_index` with lyricsRaw
  `Alpha beta gamma` -> `fts_slugs("\"alpha\"*")` == `["original-title"]`; rewrite lyrics.txt and
  upsert with lyricsRaw `"[Verse 1]\nOmega delta epsilon"` -> alpha `[]`, `"\"omega\"*"` ==
  `["original-title"]`.
- `search_sync_presentation_upsert_and_remove` (lines 155-189): presentation `sermon-notes` with one
  slide line `Faithfulness` -> upsert -> `"\"faithfulness\"*"` == `["sermon-notes"]`; upsert again
  with line `Perseverance` and a text element `Perseverance` -> faithfulness `[]`, perseverance
  `["sermon-notes"]`; `remove_search_item(Presentation, "sermon-notes")` -> perseverance `[]`.
- `search_sync_picks_up_external_changes` (lines 191-212): index song `original-title` (upsert),
  then delete its folder; write `external-song` (`{"schemaVersion":1,"title":"External Song","tags":[],"collections":[]}`,
  lyrics `"[Verse 1]\nSynced from disk directly"`); `sync_search_index` -> songs 1;
  omega `[]`; `"\"synced\"*"` == `["external-song"]`; a second sync leaves `library_hashes` row
  count 1.
- `search_sync_rebuilds_when_corrupt`: write song `resilient-song` (lyrics `Unbreakable hope`);
  write `not-a-valid-sqlite-database` to `paths.library_db`; `upsert_song_in_index` -> Ok and
  `"\"unbreakable\"*"` == `["resilient-song"]`; same corrupt text again, then
  `remove_search_item(Song, "x")` -> Ok; `sync_search_index` on a corrupt file -> Ok, songs 1.
Vectors verified: React search.test.ts 6 passed (vitest) 2026-12-20.

## Port notes
- Every function: open with `open_writable_search_db`; an open error where
  `is_corrupt_sqlite_error` -> `rebuild_search_index(paths)` and return (Ok). Same for an error
  during the write (React lines 480-491).
- Upsert song: stamp = `file_stamp_for_song` or `""`; record from `extract_song_search_fields`
  with the song's slug/title/author/tags/lyrics_raw/max_lines_per_slide.
- Sync (React lines 377-450): existing stamps from `library_hashes`; for each slug of
  `list_subdir_slugs(songs_dir)` then presentations: no stamp -> skip; count it; stamp differs ->
  read record from disk, queue upsert; keys not seen -> delete; apply deletes then upserts in one
  transaction only if any.
- A corrupt error from the queries inside sync -> drop the connection, rebuild, return its result.

## Edits outside the new code
- None.

## Out of scope
- Queries (card 161); calling these from storage (cards 057-060, 062-063).
