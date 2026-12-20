# Card 056: song folder list / read, meta validation and path guard (services::storage)
Milestone: M3 (songs library on disk)
Tier: small
Size: large
Crate: presenting-services
Filter: storage_read_
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\services\src\storage.rs (new)
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\services\src\lib.rs
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\services\tests\storage_read.rs (new)

Needs card 162 done (`presenting_core::library_types::SongListResult`).

## Goal
`list_songs`, `read_song` and `resolve_song_file_path` read `songs/<slug>/song.json` +
`lyrics.txt` like React's `storage.ts`: migrate, validate, normalize the meta, parse the lyrics,
flag corrupt folders without failing, sort by title.

## Read (React, read only, only these lines)
- C:\Users\yahuariel\Documents\Code\presenting-app\src\main\services\storage.ts lines 26-320
- C:\Users\yahuariel\Documents\Code\presenting-app\tests\main\services\storage.test.ts lines 42-47, 98-128
- Rust: crates\infra\src\json.rs lines 160-200 (`read_json`); crates\core\src\lyrics.rs lines 145-185
  (`parse_lyrics_text`); crates\core\src\content.rs (`SongMeta`, `Song`, `SongSummary`)

## Rust shape (copy signatures exactly)
    pub const CURRENT_SONG_SCHEMA_VERSION: u32 = 1;
    /// Trimmed slug if it matches `^[a-z0-9][a-z0-9-]*$` (no `/`, `\`, `..`), else InvalidInput `Invalid song slug: "<slug>".`
    pub fn assert_safe_slug(slug: &str) -> AppResult<String>
    pub fn resolve_song_file_path(paths: &DataPaths, slug: &str) -> AppResult<PathBuf>
    /// Names of sub-folders of `songs_dir`; a missing folder gives an empty set.
    /// (`HashSet` because `presenting_core::slug::allocate_unique_slug` takes one; `list_songs` sorts anyway.)
    pub fn list_existing_slugs(songs_dir: &Path) -> AppResult<HashSet<String>>
    /// read_json + migrate (v0 adds `tags`/`collections` arrays) + React `validateAndNormalizeMeta`.
    pub fn read_song_meta(meta_path: &Path, slug: &str) -> AppResult<SongMeta>
    #[must_use] pub fn build_song_from_files(meta: &SongMeta, lyrics_raw: &str) -> Song
    #[must_use] pub fn normalize_optional_string(value: Option<&str>) -> Option<String>
    /// Trim, drop empty, drop case-insensitive duplicates (first spelling wins).
    #[must_use] pub fn normalize_tags(raw_tags: &[String]) -> Vec<String>
    pub fn list_songs(paths: &DataPaths) -> AppResult<SongListResult>
    pub fn read_song(paths: &DataPaths, slug: &str) -> AppResult<Song>

## Tests
Write first, in `crates\services\tests\storage_read.rs` (`#![allow(clippy::unwrap_used,
clippy::expect_used)]`, tempdir, `paths = resolve_data_paths(dir, None)`). Helper
`write_song(paths, slug, meta_json, lyrics)` writes both files under `songs/<slug>/`.
- `storage_read_empty_library` (React lines 42-47): `list_songs` == `{songs: [], corrupt_count: 0}`.
- `storage_read_flags_corrupt` (lines 98-128): `valid-hymn` with
  `{"schemaVersion":1,"slug":"valid-hymn","title":"Valid Hymn","tags":[],"collections":[],"maxLinesPerSlide":2}`
  and lyrics `"Title: Valid Hymn\n\n[Verse 1]\nLine 1\nLine 2"`; `broken-song` with song.json
  `{not-valid-json` and lyrics `"[Verse 1]\nOrphan"` -> corrupt_count 1, 2 songs; valid:
  title `Valid Hymn`, slide_count 1, corrupt Some(false); broken: title `broken-song`, corrupt
  Some(true), error_message Some(non-empty), slide_count 0; `read_song("broken-song")` is Err.
- `storage_read_song_and_paths`: `read_song("valid-hymn")` -> 1 section, 1 slide `["Line 1","Line 2"]`,
  lyrics_raw equal to the file; `resolve_song_file_path("valid-hymn")` ==
  `songs_dir/valid-hymn/song.json`; `read_song("../escape")` -> InvalidInput with message
  `Invalid song slug: "../escape".`; folder `no-lyrics` with only song.json -> NotFound
  `Lyrics file missing for song "no-lyrics".`; `read_song("missing")` -> NotFound.
- `storage_read_normalizes_meta`: song `messy` with
  `{"schemaVersion":0,"title":"  Messy  ","author":"  ","arrangement":[" V ","",5],"slideBackgrounds":{" A#1 ":{"kind":"image","src":" m.png ","fit":"cover"},"B#1":{"kind":"audio","src":"x"},"":{"kind":"image","src":"y"}},"sectionTypes":[1]}`
  and lyrics `"[V]\nx"` -> title `Messy`, author None, tags `[]`, collections `[]`, arrangement
  Some(`["V"]`), slide_backgrounds = only key `A#1` with src `m.png`, fit cover, section_types None.
- `storage_read_sorted_by_title`: songs `b` (title `banana`), `a` (title `Apple`), `c` (title
  `cherry`), each lyrics `"[V]\nx"` -> slugs `["a","b","c"]`.
- `storage_read_helpers`: `normalize_tags([" worship ","Opener","WORSHIP",""," sunday "])` ==
  `["worship","Opener","sunday"]`; `normalize_optional_string(Some("  "))` == None,
  `(Some(" A "))` == Some("A"), `(None)` == None.
Vectors verified: React storage.test.ts 9 passed (vitest) 2026-12-20; normalize rules from React
lines 65-186 (slide background keys trimmed, kind image|video, src trimmed and non-empty).

## Port notes
- Normalize on the raw JSON `Value` before turning it into `SongMeta` (React keeps only string
  items): title trimmed, empty -> CorruptData `Song "<slug>" has empty or missing title.`;
  `slug` = folder slug; `schemaVersion` 1; tags/collections = string items; arrangement = trimmed
  non-empty string items, dropped if none; slideBackgrounds as React lines 65-93 (keep `fit`
  when truthy, `muted`/`loop` when present), dropped if none; sectionTypes kept only if an
  object. Then `serde_json::from_value::<SongMeta>`; failure -> CorruptData.
- `build_song_from_files`: `parse_lyrics_text(lyrics_raw, {max_lines_per_slide: meta.max_lines_per_slide,
  section_types: meta.section_types.as_ref(), title_fallback: Some(&meta.title)})`; title =
  meta title (or parsed title when empty); author/key/ccli/copyright through
  `normalize_optional_string`; `lyrics_raw`, `sections` = parsed sections; other fields copied.
- `list_songs`: per slug, any error -> corrupt summary (title = slug, error_message = the
  error's message); success -> summary with `slide_count` = total slides, `corrupt: Some(false)`.
  Sort with `sort_by_key(|s| s.title.to_lowercase())` (stable; JS localeCompare base).
- `read_song`: lyrics read error NotFound -> NotFound `Lyrics file missing for song "<slug>".`,
  other -> IoError `Failed to read lyrics for song "<slug>".`; a missing song.json is the
  NotFound from `read_json`.
- Unknown keys in song.json are dropped by the typed `SongMeta` (React keeps them): accepted.

## Edits outside the new code
- crates\services\src\lib.rs: add `pub mod storage;` (alphabetical).

## Out of scope
- Writing songs and the search index (cards 057-060).
