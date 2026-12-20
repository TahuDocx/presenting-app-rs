# Card 059: song section type, arrangement and per-slide background edits (services::storage)
Milestone: M11 (section types, arrangement editor, slide backgrounds)
Tier: small
Size: large
Crate: presenting-services
Filter: storage_patch_
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\services\src\storage.rs
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\services\tests\storage_patch.rs (new)

Needs card 058 done.

## Goal
`update_song_section_type`, `update_song_arrangement` and `set_song_slide_background` rewrite
`song.json` like React, keeping every other stored field (React `patchSongMeta`).

## Read (React, read only, only these lines)
- C:\Users\yahuariel\Documents\Code\presenting-app\src\main\services\storage.ts lines 549-619, 645-700
- C:\Users\yahuariel\Documents\Code\presenting-app\tests\main\services\storage.test.ts lines 130-140, 397-432
- Rust: crates\services\src\storage.rs (cards 056-058)

## Rust shape (copy signatures exactly; append to storage.rs)
    /// React `patchSongMeta`: read the song, apply `patch` to its meta, write song.json, re-index.
    pub fn patch_song_meta(paths: &DataPaths, slug: &str, patch: impl FnOnce(&mut SongMeta)) -> AppResult<Song>
    pub fn update_song_section_type(paths: &DataPaths, slug: &str, section_label: &str, type_id: &str) -> AppResult<Song>
    pub fn update_song_arrangement(paths: &DataPaths, slug: &str, arrangement: Option<&[String]>) -> AppResult<Song>
    pub fn set_song_slide_background(paths: &DataPaths, slug: &str, slide_key: &str, background: Option<&BackgroundSpec>) -> AppResult<Song>

## Tests
Write first, in `crates\services\tests\storage_patch.rs` (`#![allow(clippy::unwrap_used,
clippy::expect_used)]`, tempdir, `paths = resolve_data_paths(dir, None)`; songs made with
`import_song`, default max lines 2).
- `storage_patch_section_type` (React lines 130-140): import
  `"Title: Alpha Praise\n\n[Bait 1]\nLine 1\n\n[Reff]\nLine 2"`;
  `update_song_section_type("alpha-praise", "Bait 1", "bridge")` -> section_types
  `{"Bait 1":"bridge"}`, sections[0] type bridge, sections[1] chorus; `duplicate_song` keeps
  `{"Bait 1":"bridge"}`; label `"  "` -> InvalidInput `Section label and section type must be non-empty.`
- `storage_patch_arrangement_and_backgrounds` (React lines 397-432): every call and expected
  value of that test: arrangement `["Verse 1","Chorus","Verse 1","Chorus"]`; background
  `{kind: image, src: "media://bg-chorus.png", fit: cover}` on `Chorus#1`; both survive
  `update_song_properties` (title `Grace Updated`, tags `["hymn"]`) and
  `update_song_section_type("grace","Chorus","chorus")`; `duplicate_song` copies the background;
  clearing the background (None) -> `slide_backgrounds` None; `update_song_arrangement(None)` ->
  `arrangement` None.
- `storage_patch_rejects`: `set_song_slide_background(.., "  ", Some(bg))` -> InvalidInput
  `Slide background key cannot be empty.`; a background with `src: "  "` -> InvalidInput
  `Invalid slide background media spec.`; arrangement `[" A ",""]` -> stored `["A"]`.
Vectors verified: React storage.test.ts 9 passed (vitest) 2026-12-20.

## Port notes
- `patch_song_meta`: `read_song`, take its meta fields (never `lyrics_raw` / `sections`), apply
  the closure, set schema 1, `write_json_atomic(song_dir/song.json)`, `build_song_from_files`,
  `upsert_song_in_index`.
- Section type (React lines 552-598): labels/types trimmed; merged map; the rest of the meta is
  rebuilt field by field like React (equal to keeping the current meta).
- Arrangement: trimmed non-empty items; empty -> `None`.
- Background: key trimmed; `None` removes the key; else kind must be image or video and src
  non-empty after trim; store `{kind, src trimmed, fit if Some, muted if Some, loop if Some}`;
  empty map -> `None`. Check the `BackgroundSpec` kind enum in `crates\core\src\types.rs`.

## Edits outside the new code
- None.

## Out of scope
- `markSongPresented`, `setSongCollections` (card 060).
