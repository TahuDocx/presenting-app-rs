# Card 057: import pasted lyrics and create a new song folder (services::storage)
Milestone: M3.1 (new song, import lyrics)
Tier: small
Size: large
Crate: presenting-services
Filter: storage_create_
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\services\src\storage.rs
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\services\tests\storage_create.rs (new)

Needs cards 056 and 160 done.

## Goal
`import_song` and `create_new_song` write `songs/<slug>/lyrics.txt` + `song.json` with a unique
ASCII slug (`-2`, `-3` on collisions) and update the search index, like React's `importSong` /
`createNewSong`.

## Read (React, read only, only these lines)
- C:\Users\yahuariel\Documents\Code\presenting-app\src\main\services\storage.ts lines 206-216, 322-425
- C:\Users\yahuariel\Documents\Code\presenting-app\tests\main\services\storage.test.ts lines 49-96, 174-254
- Rust: crates\services\src\storage.rs (card 056); `presenting_core::slug::allocate_unique_slug`;
  `presenting_core::library_types::{ImportSongInput, CreateSongInput}`;
  `crate::search::upsert_song_in_index` (card 160); `presenting_infra::json::{write_text_atomic, write_json_atomic, SELF_WRITE_TTL}`

## Rust shape (copy signatures exactly; append to storage.rs)
    /// `None` -> `fallback`; else must be 1..=20 (InvalidInput `maxLinesPerSlide must be an integer between 1 and 20.`).
    pub fn normalize_max_lines_per_slide(raw_value: Option<u32>, fallback: u32) -> AppResult<u32>
    pub fn import_song(paths: &DataPaths, input: &ImportSongInput, default_max_lines: u32) -> AppResult<Song>
    pub fn create_new_song(paths: &DataPaths, input: &CreateSongInput, default_max_lines: u32) -> AppResult<Song>

## Tests
Write first, in `crates\services\tests\storage_create.rs` (`#![allow(clippy::unwrap_used,
clippy::expect_used)]`, tempdir, `paths = resolve_data_paths(dir, None)`, default max lines 2).
- `storage_create_import_collisions` (React lines 49-96): import the 9-line text of React lines
  53-63 with max lines Some(2) -> slug `kasih-bapa`, title `Kásih Bapa`, author
  `Sari Simorangkir`, key `D`, max lines Some(2), 1 section with 2 slides, first slide lines
  `["Line one","Line two"]`; song.json has `schemaVersion` 1 and `slug` `kasih-bapa`; importing
  `"Title: Kásih Bapa\n\n[Reff]\nLine one"` then `"...Line two"` -> `kasih-bapa-2`, `kasih-bapa-3`;
  `read_song("kasih-bapa")` has 2 slides.
- `storage_create_import_rejects_empty`: lyrics `"  \n "` -> InvalidInput `Lyrics text cannot be empty.`;
  max lines Some(21) -> InvalidInput.
- `storage_create_new_song_cases` (React lines 174-254): every `createNewSong` call and expected
  value of that test, in order: `Great Are You Lord` (max 3) -> slug `great-are-you-lord`, tags
  `[]`, lyrics contains `Title: Great Are You Lord`, file `maxLinesPerSlide` 3; same title with 4
  lyric lines -> `great-are-you-lord-2`, max lines 2, 2 slides; `Amazing Mercy` with padded
  author/key/ccli/copyright and tags `[" worship ","Opener","WORSHIP",""]` -> trimmed values,
  tags `["worship","Opener"]`, 2 slides; lyrics-only `Holy Forever` text with key `A`, tags
  `["praise"]` -> slug `holy-forever`, author `Chris Tomlin`, key `A`, tags `["praise"]`, 2
  slides; title `"   "` -> InvalidInput `Song title or lyrics cannot be empty.`
- `storage_create_writes_index_row`: after `create_new_song` `Great Are You Lord`,
  `library.sqlite` table `library_hashes` has a row with `item_key` `song:great-are-you-lord`.
- `storage_create_meta_json_shape`: the song.json of `Amazing Mercy` parsed as JSON equals
  `{"schemaVersion":1,"slug":"amazing-mercy","title":"Amazing Mercy","author":"Worship Team","ccli":"998877","key":"A","copyright":"Public Domain","tags":["worship","Opener"],"collections":[],"maxLinesPerSlide":3}`
  (compare as `serde_json::Value`, key order free).
Vectors verified: React storage.test.ts 9 passed (vitest) 2026-12-20; JSON shape from React lines
405-416 with those inputs.

## Port notes
- Import (React lines 326-366): lyrics trimmed empty -> error; max lines via
  `normalize_max_lines_per_slide`; parse with section types / title fallback from the input; slug
  = `allocate_unique_slug(parsed_title, &existing)`; meta with author/key/ccli/copyright only when
  parsed non-empty, tags/collections `[]`, `max_lines_per_slide`, `section_types` from input.
- Create (React lines 372-425): default lyrics `format!("Title: {title}\n\n[Verse 1]\n")` when no
  lyrics; explicit inputs win over parsed headers (`normalize_optional_string(input) or parsed`);
  tags via `normalize_tags`.
- Write order: `lyrics.txt` (`write_text_atomic`), then `song.json` (`write_json_atomic`), both
  with `SELF_WRITE_TTL`; then `build_song_from_files`, then `upsert_song_in_index` (propagate its
  error), return the song.

## Edits outside the new code
- None.

## Out of scope
- Save, properties, duplicate, delete (card 058).
