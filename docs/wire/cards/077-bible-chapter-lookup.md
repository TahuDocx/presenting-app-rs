# Card 077: Bible chapter read and reference lookup (services::bible)
Milestone: M4 (Bible lookup)
Tier: small
Size: base
Crate: presenting-services
Filter: bible_db_lookup_
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\services\src\bible.rs
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\services\tests\bible_lookup.rs (new)

Needs cards 075 and 076 done.

## Goal
`get_bible_chapter` and `lookup_bible_reference` return the same verses and errors as React
(reference parsed against the translation's own books; whole chapter or verse range).

## Read (React, read only, only these lines)
- C:\Users\yahuariel\Documents\Code\presenting-app\src\main\services\bible.ts lines 422-546
- C:\Users\yahuariel\Documents\Code\presenting-app\tests\main\services\bible.test.ts lines 160-180
- Rust: `presenting_core::bible::{parse_reference, BibleLookupResult, BibleVerse}` (cards 152, 075)

## Rust shape (copy signatures exactly; append to bible.rs)
    pub fn get_bible_chapter(paths: &DataPaths, translation_id: &str, book_id: u32, chapter: u32) -> AppResult<Vec<BibleVerse>>
    pub fn lookup_bible_reference(paths: &DataPaths, translation_id: &str, reference_query: &str) -> AppResult<BibleLookupResult>

## Tests
Write first, in `crates\services\tests\bible_lookup.rs` (`#![allow(clippy::unwrap_used,
clippy::expect_used)]`, tempdir, `paths = resolve_data_paths(dir, None)`, then
`ensure_bundled_bibles(&paths, &BUNDLED)` with `BUNDLED` as in `bible_list.rs`).
- `bible_db_lookup_chapter_and_ranges` (React lines 160-180): `get_bible_chapter(kjv, 43, 3)` ->
  at least 36 verses, verse 16 text contains `For God so loved the world`;
  `lookup(kjv, "Judges 6:12")` -> 1 verse, book_name `Judges`; `lookup(web, "John 3:16-18")` ->
  abbreviation `WEB`, 3 verses, first text contains `For God so loved the world`;
  `verses_fts MATCH 'everlasting'` count > 10 in both files (open read-only).
- `bible_db_lookup_whole_chapter_and_errors`: `lookup(kjv, "Psalm 23")` -> whole_chapter true, 6
  verses, translation_id `kjv`; `lookup(kjv, "Nowhere 1:1")` -> NotFound
  `Bible reference not recognized: "Nowhere 1:1".`; `lookup(kjv, "Jude 1:99")` -> NotFound
  `No verses found for "Jude 1:99" in KJV.`; `get_bible_chapter(kjv, 0, 1)` -> InvalidInput
  `Bible book id and chapter must be positive integers.`
Vectors verified: React bible.test.ts 3 passed (vitest) 2026-12-20; Psalm 23 = 6 verses, John max
chapter 21, meta abbreviation `KJV`, all read from React's `kjv.sqlite` with python sqlite3
(2026-12-20).

## Port notes
- Chapter: ids/chapters must be >= 1; open read-only, validate, SQL of React lines 443-454 with
  `?1`, `?2`; map rows into `BibleVerse`.
- Lookup: guard id; open, validate; abbreviation from `meta` (trimmed) or id uppercase;
  `read_books`; `parse_reference`; None -> NotFound message above; whole chapter -> chapter SQL,
  else the `BETWEEN` SQL of React lines 508-519 with end = `verse_end.unwrap_or(verse_start)`;
  empty -> NotFound `No verses found for "<normalized_ref>" in <abbr>.`
- Result `BibleLookupResult { translation_id, translation_abbreviation, reference, verses }`
  (check field names in core::bible).

## Edits outside the new code
- None.

## Out of scope
- Scripture slides (core::scripture is done); Bible UI (card 103).
