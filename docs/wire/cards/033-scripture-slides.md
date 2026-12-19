# Card 033: scripture slides, deck item, clipboard text
Milestone: M4 (Bible: split verses into slides, build the scripture deck, copy passage text)
Tier: small
Size: large
Crate: presenting-core
Filter: scripture::tests::scripture_
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\core\src\scripture.rs (new)
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\core\src\lib.rs

Needs cards 152 (`core::bible::BibleVerse`) and 144 (`crates/core/src/content.rs`: `DeckItem`, `Section`,
`Slide`) done. Read `content.rs` first and use its exact field and enum names (the `Section` `type` field,
the `DeckItem` kind variant for `bible`, `Slide` optional fields); the tests read results as JSON, so they
do not depend on those names. `VerseSpan` already exists in `crates/core/src/types.rs`.

## Goal

`format_verse_range_ref`, `verses_to_slides`, `verses_to_deck_item`, `format_copy_passage_text` return the
same references, slides, deck, and text as the React functions.

## Read (React, read only, only these lines)

- C:\Users\yahuariel\Documents\Code\presenting-app\src\renderer\model\data\scripture.ts lines 19-28: the two option types
- C:\Users\yahuariel\Documents\Code\presenting-app\src\renderer\model\data\scripture.ts lines 51-149: the four functions
- C:\Users\yahuariel\Documents\Code\presenting-app\tests\renderer\lib\scripture.test.ts lines 19-88: the first three tests

## Rust shape (copy exactly; you write only the function bodies)

    //! core::scripture -- Pure scripture slide and deck builders and clipboard text.
    //! Layer: core  Rank: 2 (imports core::bible, core::content, core::types)
    //! Invariant: verses are split by `verses_per_slide` (1..=10); inputs are never mutated.

    use crate::bible::BibleVerse;
    use crate::content::{DeckItem, Section, Slide};
    use crate::types::VerseSpan;

    /// How verses are split into slides.
    #[derive(Debug, Clone, Copy)]
    pub struct VersesToSlidesOptions<'a> {
      /// Verses per slide; 0 counts as 1 and anything above 10 counts as 10.
      pub verses_per_slide: u32,
      /// Show verse numbers as spans with a number and as `N text` lines.
      pub show_verse_numbers: bool,
      /// Translation abbreviation appended to the reference, e.g. `KJV`.
      pub translation_abbreviation: Option<&'a str>,
    }

    /// Options for building a whole scripture deck.
    #[derive(Debug, Clone, Copy)]
    pub struct VersesToDeckOptions<'a> {
      /// Translation id used in the deck id.
      pub translation_id: &'a str,
      /// Translation abbreviation appended to references.
      pub translation_abbreviation: &'a str,
      /// Verses per slide; 0 counts as 1 and anything above 10 counts as 10.
      pub verses_per_slide: u32,
      /// Show verse numbers.
      pub show_verse_numbers: bool,
    }

    /// Human reference of a contiguous verse list, e.g. `John 3:16-18 (KJV)`; empty for no verses.
    #[must_use]
    pub fn format_verse_range_ref(verses: &[BibleVerse], translation_abbr: Option<&str>) -> String

    /// Split `verses` into slides of `verses_per_slide`, each with lines, verse spans, and a reference.
    #[must_use]
    pub fn verses_to_slides(verses: &[BibleVerse], options: &VersesToSlidesOptions<'_>) -> Vec<Slide>

    /// Build a render-ready scripture `DeckItem` (bible kind) with one `verse` section holding all slides.
    #[must_use]
    pub fn verses_to_deck_item(verses: &[BibleVerse], options: &VersesToDeckOptions<'_>) -> DeckItem

    /// Plain text for the clipboard: the reference line, then one `N text` line per verse.
    #[must_use]
    pub fn format_copy_passage_text(verses: &[BibleVerse], translation_abbr: Option<&str>) -> String

## Tests

Write first, in `scripture.rs`, inside `#[cfg(test)] mod tests` with
`#[allow(clippy::unwrap_used, clippy::expect_used)]`, `use super::*;`, `use serde_json::json;`. Every test name
starts with `scripture_`. Helpers: `fn john() -> Vec<BibleVerse>` = `serde_json::from_value(json!([...])).unwrap()` of
`{"bookId":43,"bookName":"John","chapter":3,"verse":V,"text":T}` for (16, `For God so loved the world, that he gave his only begotten Son.`),
(17, `For God sent not his Son into the world to condemn the world.`), (18, `He that believeth on him is not condemned.`);
`fn verse(book_id: u32, book_name: &str, chapter: u32, verse: u32) -> BibleVerse` (text `"x"`);
`fn slides_json(verses: &[BibleVerse], per: u32, numbers: bool, abbr: Option<&str>) -> serde_json::Value`
= `serde_json::to_value(verses_to_slides(verses, &VersesToSlidesOptions { verses_per_slide: per, show_verse_numbers: numbers, translation_abbreviation: abbr })).unwrap()`.
Below, J16, J17, J18 are the three texts above.

- `scripture_ref_formats_single_range_and_cross_chapter` (`format_verse_range_ref`): `john()[..1]`, `Some("KJV")` -> `"John 3:16 (KJV)"`;
  `john()`, `Some("WEB")` -> `"John 3:16-18 (WEB)"`; `[]`, `None` -> `""`; `john()`, `None` -> `"John 3:16-18"`;
  `john()`, `Some("   ")` -> `"John 3:16-18"`; `john()[1..2]`, `Some(" KJV ")` -> `"John 3:17 (KJV)"`;
  `[verse(43,"John",3,36), verse(43,"John",4,1)]`, `Some("KJV")` -> `"John 3:36-4:1 (KJV)"`;
  `[verse(43,"John",21,25), verse(44,"Acts",1,1)]`, `None` -> `"John 21:25-1:1"`
- `scripture_slides_split_by_verses_per_slide_with_spans`:
  `slides_json(&john(), 2, true, Some("KJV"))` == `json!([{"id":"bible-43-3-16-0","lines":["16 J16","17 J17"],
  "verseSpans":[{"verseNumber":16,"text":J16},{"verseNumber":17,"text":J17}],"reference":"John 3:16-17 (KJV)"},
  {"id":"bible-43-3-18-1","lines":["18 J18"],"verseSpans":[{"verseNumber":18,"text":J18}],"reference":"John 3:18 (KJV)"}])`;
  `slides_json(&john(), 1, false, Some("WEB"))` == three slides, ids `bible-43-3-16-0`, `bible-43-3-17-1`, `bible-43-3-18-2`,
  `lines` `[J16]`, `[J17]`, `[J18]`, `verseSpans` `[{"text":J16}]`, `[{"text":J17}]`, `[{"text":J18}]` (no `verseNumber` key),
  `reference` `"John 3:16 (WEB)"`, `"John 3:17 (WEB)"`, `"John 3:18 (WEB)"`; `slides_json(&[], 2, true, None)` == `json!([])`
- `scripture_slides_clamp_verses_per_slide`: on `john()` with `per` 0 -> 3 slides, `per` 99 -> 1 slide (numbers false, no abbreviation);
  on 12 verses (book 19 `"Psalms"`, chapter 23, verse 1..=12, text `t1`..`t12`) with `per` 99, numbers true, `Some("KJV")` the slides are
  (id, reference, line count): (`"bible-19-23-1-0"`, `"Psalms 23:1-10 (KJV)"`, 10), (`"bible-19-23-11-1"`, `"Psalms 23:11-12 (KJV)"`, 2)
- `scripture_deck_item_and_empty_deck`: options `translation_id "kjv"`, abbreviation `"KJV"`, `verses_per_slide` 2, numbers true.
  `serde_json::to_value(verses_to_deck_item(&john(), &options))`: `["id"] == "bible-kjv-43-3-16"`, `["kind"] == "bible"`,
  `["title"] == "John 3:16-18 (KJV)"`, one section with `["id"] == "sec-bible-43-3"`, `["label"] == "John 3:16-18 (KJV)"`,
  `["type"] == "verse"`, `["slides"] == slides_json(&john(), 2, true, Some("KJV"))`. For `&[]`:
  `json!({"id":"bible-kjv-0-0-0","kind":"bible","title":"Scripture","sections":[{"id":"sec-bible-0-0","label":"Scripture","type":"verse","slides":[]}]})`
- `scripture_copy_text` (`format_copy_passage_text`): `john()`, `Some("KJV")` -> `"John 3:16-18 (KJV)\n16 J16\n17 J17\n18 J18"`;
  `john()[..1]`, `None` -> `"John 3:16\n16 J16"`; `[]`, `Some("KJV")` -> `""`

Vectors verified: `& "$env:APPDATA\fnm\node-versions\v26.13.1\installation\node.exe" node_modules/vitest/vitest.mjs run tests/renderer/lib/scripture.test.ts`
-> `Tests  4 passed (4)`; the extra values (cross chapter/book, blank abbreviation, clamp, 12 verses, empty deck) were printed from
`scripture.ts` bundled with esbuild
(`node.exe node_modules/esbuild/bin/esbuild src/renderer/model/data/scripture.ts --bundle --platform=node --format=cjs --outfile=<scratch>.js`),
2026-12-18; reference Rust bodies gave 0 mismatches.
Dry run: shapes + tests compile (cargo test --no-run), 2026-12-18 (stand-in `content.rs` written from the naming rule).

## Port notes

- `Math.max(1, Math.min(10, Math.trunc(x) || 1))`: `verses_per_slide.clamp(1, 10)`; 0 gives 1 (JS `|| 1`).
- `verses.slice(offset, offset + per)` loop -> `verses.chunks(per)`; the slide index in the id is the chunk number from 0.
- `showVerseNumbers ? { verseNumber, text } : { text }` -> `VerseSpan { verse_number: Some(v) / None, text }`.
- `translation_abbr?.trim()` empty -> no suffix; otherwise ` (` + trimmed abbreviation + `)`.
- Same book and same chapter -> `Book C:V` or `Book C:V1-V2`; otherwise `Book C1:V1-C2:V2` (the last book name is never printed).
- Empty verses: title `"Scripture"`, ids use `0` for book, chapter, and verse, `slides` is `[]`.
- Deck `Section.type` is the literal `"verse"`; `label` is the deck title.

## Edits outside the new code

- `C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\core\src\lib.rs`: add `pub mod scripture;` keeping the `pub mod` lines in alphabetical order.

## Out of scope

- The IPC fetch wrappers in `scripture.ts` (lines 151-216), the OutputView render test, Cargo.toml.
