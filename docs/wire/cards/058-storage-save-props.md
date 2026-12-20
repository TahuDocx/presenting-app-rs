# Card 058: save, edit properties, duplicate and delete songs (services::storage)
Milestone: M3.1 (song editor, properties, duplicate, delete)
Tier: small
Size: large
Crate: presenting-services
Filter: storage_save_
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\services\src\storage.rs
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\services\tests\storage_save.rs (new)

Needs card 057 done.

## Goal
`save_song`, `update_song_properties`, `duplicate_song` and `delete_song` change song folders and
the search index exactly like React (slug never changes on rename; other meta kept).

## Read (React, read only, only these lines)
- C:\Users\yahuariel\Documents\Code\presenting-app\src\main\services\storage.ts lines 427-547, 702-728
- C:\Users\yahuariel\Documents\Code\presenting-app\tests\main\services\storage.test.ts lines 130-172, 256-346
- Rust: crates\services\src\storage.rs (cards 056-057); `crate::search::{upsert_song_in_index,
  remove_search_item}`; `presenting_core::library_types::{SaveSongInput, UpdateSongPropertiesInput}`

## Rust shape (copy signatures exactly; append to storage.rs)
    pub fn save_song(paths: &DataPaths, input: &SaveSongInput) -> AppResult<Song>
    pub fn update_song_properties(paths: &DataPaths, input: &UpdateSongPropertiesInput) -> AppResult<Song>
    pub fn duplicate_song(paths: &DataPaths, slug: &str) -> AppResult<Song>
    pub fn delete_song(paths: &DataPaths, slug: &str) -> AppResult<()>

## Tests
Write first, in `crates\services\tests\storage_save.rs` (`#![allow(clippy::unwrap_used,
clippy::expect_used)]`, tempdir, `paths = resolve_data_paths(dir, None)`; create songs with
`import_song` from card 057, default max lines 2).
- `storage_save_section_dup_save_delete` (React lines 130-172) without the section-type step
  (that is card 059): import `"Title: Alpha Praise\n\n[Bait 1]\nLine 1\n\n[Reff]\nLine 2"` ->
  section types `[verse, chorus]`; `duplicate_song("alpha-praise")` -> slug `alpha-praise-2`,
  title `Alpha Praise`; `save_song` with the meta of React lines 147-154 and the lyrics of line
  156 -> title `Alpha Praise Edited`, `sections[1].type` chorus; `delete_song("alpha-praise-2")`;
  `list_songs` slugs == `["alpha-praise"]`; `delete_song("missing-slug")` -> NotFound
  `Song not found: "missing-slug".`; `read_song("../escape")` -> InvalidInput.
- `storage_save_update_properties` (React lines 256-346): every call and expected value of that
  test (import with section types `{"Bait 1": "bridge"}`, `save_song` with collections
  `["sunday-am"]`, then `update_song_properties` with padded fields and max 4): slug unchanged,
  title `Renamed Praise Song`, author None, ccli `7654321`, key `G`, copyright `Public Domain`,
  tags `["worship","Opener","sunday"]`, collections `["sunday-am"]`, section_types
  `{"Bait 1":"bridge"}`, max 4, 1 slide, section type bridge; no folder `renamed-praise-song`;
  re-read and `list_songs` agree; title `"   "` -> InvalidInput `Song title cannot be empty.`;
  slug `does-not-exist` -> NotFound.
- `storage_save_duplicate_drops_last_presented`: import `"Title: Grace\n\n[Verse 1]\nAmazing grace"`,
  then write `"lastPresentedAt":"2026-12-11T09:00:00.000Z"` into its song.json by `save_song`
  with `last_presented_at` set -> `duplicate_song("grace").last_presented_at` == None and its
  section/lyrics equal the source.
- `storage_save_index_follows`: after `save_song` the `library_hashes` row for `song:<slug>`
  exists; after `delete_song` it is gone.
Vectors verified: React storage.test.ts 9 passed (vitest) 2026-12-20.

## Port notes
- `save_song` (React lines 483-510): meta = input meta with slug, schema 1, trimmed title
  (empty -> InvalidInput), `max_lines_per_slide` via `normalize_max_lines_per_slide(.., 2)`,
  slide backgrounds normalized (reuse card 056's normalizer; make it a `fn` taking
  `Option<&BTreeMap<String, BackgroundSpec>>` if needed), section types copied.
- `update_song_properties` (React lines 431-477): build the next meta field by field exactly as
  React lines 452-471 (keep transpose, capo, collections, defaultTemplate, arrangement,
  lastBackground, slideBackgrounds, lastPresentedAt, sectionTypes; max lines default = current
  or 2). Write only song.json.
- `duplicate_song` (React lines 515-547): new slug from the title; copy meta without
  `lastPresentedAt`; write both files.
- `delete_song`: `fs::metadata` NotFound -> NotFound `Song not found: "<slug>".`; other error ->
  IoError `Failed to inspect song folder: <dir>`; `remove_dir_all`; then
  `remove_search_item(paths, Song, slug)`.
- After every write: `upsert_song_in_index`.

## Edits outside the new code
- None.

## Out of scope
- Section type, arrangement, slide background, presented mark, collections (cards 059, 060).
