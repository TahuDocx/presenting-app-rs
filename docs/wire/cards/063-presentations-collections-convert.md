# Card 063: presentation collections and song-to-presentation conversion (services::presentations)
Milestone: M23.2 (presentations library)
Tier: small
Size: base
Crate: presenting-services
Filter: pres_convert_
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\services\src\presentations.rs
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\services\tests\pres_convert.rs (new)

Needs cards 062 and 057 done.

## Goal
`set_presentation_collections` and `convert_song_to_presentation` behave like React (collections
normalized through save; a song becomes an independent deck with its sections and lines).

## Read (React, read only, only these lines)
- C:\Users\yahuariel\Documents\Code\presenting-app\src\main\services\presentations.ts lines 361-408
- C:\Users\yahuariel\Documents\Code\presenting-app\tests\main\services\presentations.test.ts lines 74-75, 101-116
- Rust: `presenting_core::lyrics::{song_to_deck_item, SongToDeckOptions}`; `crate::storage::read_song`

## Rust shape (copy signatures exactly; append to presentations.rs)
    pub fn set_presentation_collections(paths: &DataPaths, slug: &str, collections: &[String]) -> AppResult<Presentation>
    pub fn convert_song_to_presentation(paths: &DataPaths, song_slug: &str) -> AppResult<Presentation>

## Tests
Write first, in `crates\services\tests\pres_convert.rs` (`#![allow(clippy::unwrap_used,
clippy::expect_used)]`, tempdir, `paths = resolve_data_paths(dir, None)`).
- `pres_convert_collections` (React lines 74-75): create `Deck`;
  `set_presentation_collections(slug, ["  Liturgy  ","Liturgy"])` -> `["Liturgy"]`; title and
  sections unchanged.
- `pres_convert_song` (React lines 101-116): `create_new_song` with title `Amazing Grace`, tags
  `["Hymn"]`, lyrics `"Title: Amazing Grace\nKey: G\n\n[Verse 1]\nAmazing grace how sweet\nThat saved a wretch\n\n[Chorus]\nMy chains are gone\n"`
  (default max lines 2) -> converted title `Amazing Grace`, tags contain `Hymn`, at least 2
  sections, first slide lines `["Amazing grace how sweet","That saved a wretch"]`; a second
  conversion gets slug `amazing-grace-2`; missing song slug -> NotFound.
Vectors verified: React presentations.test.ts 3 passed (vitest) 2026-12-20.

## Port notes
- Collections: read the deck, then `save_presentation` with its slug, title, tags, template,
  sections and the new collections.
- Convert: `read_song`, `song_to_deck_item(&song, &SongToDeckOptions { empty_slide:
  Some(SongEmptySlideMode::None), ..Default::default() })` (check the options struct fields),
  slug from the song title among presentation slugs, sections through `normalize_sections`
  (`serde_json::to_value(&deck.sections)`), tags/collections normalized, template if any, now
  times; write + `upsert_presentation_in_index`.

## Edits outside the new code
- None.

## Out of scope
- UI (card 094).
