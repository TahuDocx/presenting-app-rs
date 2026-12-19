# Card 152: Bible types
Milestone: M4 (Bible; shared types used by service plan, scripture slides, and later Bible services)
Tier: small
Size: large
Crate: presenting-core
Filter: bible::tests::types_
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\core\src\bible.rs (new)
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\core\src\lib.rs

## Goal

`presenting_core::bible` holds `BibleTranslationInfo`, `BibleBook`, `BibleVerse`,
`ParsedBibleReference`, `BibleLookupResult`, and each one serializes to the same JSON as
`shared/types.ts`.

## Read (React, read only, only these lines)

- C:\Users\yahuariel\Documents\Code\presenting-app\src\shared\types.ts lines 356-398: the five types

## Rust shape (copy exactly; type card, so there are no function bodies to write)

The whole of `bible.rs` above `#[cfg(test)]` is this (types only, no functions):

    //! core::bible -- Bible translation, book, verse, and lookup types shared with presenting-app.
    //! Layer: core  Rank: 0 (serde only)
    //! Invariant: JSON keys are camelCase exactly as `shared/types.ts`; optional fields are omitted when `None`.

    use serde::{Deserialize, Serialize};

    /// One installed Bible translation (`BibleTranslationInfo` in TS).
    #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
    #[serde(rename_all = "camelCase")]
    pub struct BibleTranslationInfo {
      /// Translation id (file stem), e.g. `kjv`.
      pub id: String,
      /// Full name, e.g. `King James Version`.
      pub name: String,
      /// Short label, e.g. `KJV`.
      pub abbreviation: String,
      /// Language code, e.g. `en`.
      pub language: String,
      /// Number of books in the translation.
      pub book_count: u32,
    }

    /// One book of a translation (`BibleBook` in TS).
    #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
    #[serde(rename_all = "camelCase")]
    pub struct BibleBook {
      /// Book id (1-based, 43 is John).
      pub id: u32,
      /// Display name.
      pub name: String,
      /// Short name.
      pub short_name: String,
      /// Lowercase lookup aliases.
      pub aliases: Vec<String>,
      /// Number of chapters.
      pub chapter_count: u32,
    }

    /// One verse (`BibleVerse` in TS).
    #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
    #[serde(rename_all = "camelCase")]
    pub struct BibleVerse {
      /// Book id.
      pub book_id: u32,
      /// Book display name.
      pub book_name: String,
      /// Chapter number.
      pub chapter: u32,
      /// Verse number.
      pub verse: u32,
      /// Verse text.
      pub text: String,
    }

    /// A typed scripture reference after parsing (`ParsedBibleReference` in TS).
    #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
    #[serde(rename_all = "camelCase")]
    pub struct ParsedBibleReference {
      /// Book id.
      pub book_id: u32,
      /// Book display name.
      pub book_name: String,
      /// Chapter number.
      pub chapter: u32,
      /// First verse.
      pub verse_start: u32,
      /// Last verse of a range; omitted for a single verse.
      #[serde(default, skip_serializing_if = "Option::is_none")]
      pub verse_end: Option<u32>,
      /// True when the whole chapter was requested.
      pub whole_chapter: bool,
      /// Canonical text of the reference, e.g. `Jude 1:24-25`.
      pub normalized_ref: String,
    }

    /// Result of looking up a reference in one translation (`BibleLookupResult` in TS).
    #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
    #[serde(rename_all = "camelCase")]
    pub struct BibleLookupResult {
      /// Translation id.
      pub translation_id: String,
      /// Translation abbreviation.
      pub translation_abbreviation: String,
      /// The parsed reference.
      pub reference: ParsedBibleReference,
      /// The verses found.
      pub verses: Vec<BibleVerse>,
    }

## Tests

Step 3: create `bible.rs` with the banner (`//!` lines) and only the test module below, add
`pub mod bible;` to `lib.rs`; `red` then fails to compile (types missing), which is the expected red.
Step 4: add the types above the test module. Test module (`#[cfg(test)]`, with
`#[allow(clippy::unwrap_used, clippy::expect_used)]`; `use super::*;`, `use serde::de::DeserializeOwned;`,
`use serde_json::Value;`):

    /// Parse `raw` into `T`, serialize it back, and require the same JSON value.
    fn roundtrip<T: DeserializeOwned + Serialize>(raw: &str) {
      let parsed: T = serde_json::from_str(raw).unwrap();
      let expected: Value = serde_json::from_str(raw).unwrap();
      assert_eq!(serde_json::to_value(&parsed).unwrap(), expected);
    }

- `types_translation_and_book_roundtrip`:
  `roundtrip::<BibleTranslationInfo>(r#"{"id":"kjv","name":"King James Version","abbreviation":"KJV","language":"en","bookCount":66}"#)`;
  `roundtrip::<BibleBook>(r#"{"id":43,"name":"John","shortName":"John","aliases":["jn","joh","yohanes"],"chapterCount":21}"#)`
- `types_verse_and_reference_roundtrip`:
  `roundtrip::<BibleVerse>(r#"{"bookId":43,"bookName":"John","chapter":3,"verse":16,"text":"For God so loved the world, that he gave his only begotten Son."}"#)`;
  `roundtrip::<ParsedBibleReference>(r#"{"bookId":65,"bookName":"Jude","chapter":1,"verseStart":24,"verseEnd":25,"wholeChapter":false,"normalizedRef":"Jude 1:24-25"}"#)`;
  `roundtrip::<ParsedBibleReference>(r#"{"bookId":7,"bookName":"Judges","chapter":6,"verseStart":12,"wholeChapter":false,"normalizedRef":"Judges 6:12"}"#)`
- `types_lookup_result_roundtrip`:
  `roundtrip::<BibleLookupResult>(r#"{"translationId":"kjv","translationAbbreviation":"KJV","reference":{"bookId":7,"bookName":"Judges","chapter":6,"verseStart":12,"wholeChapter":false,"normalizedRef":"Judges 6:12"},"verses":[{"bookId":43,"bookName":"John","chapter":3,"verse":16,"text":"For God so loved the world, that he gave his only begotten Son."}]}"#)`

Vectors verified: John verse text from `tests/renderer/lib/scripture.test.ts`; key names and the other samples
typed against `shared/types.ts` with `node_modules/typescript/bin/tsc --noEmit --strict` and printed with
`JSON.stringify` (node 26), 2026-12-18; that React file's vitest run: `Tests  4 passed (4)` (scripture.test.ts).
Dry run: shapes + tests compile (cargo test --no-run), 2026-12-18 (the tests also pass against the given types).

## Port notes

- TS `verseEnd?: number` absent -> `Option<u32>` with `skip_serializing_if`; the Judges sample has no `verseEnd` key.
- Ids and counts are `u32` (never `i32`, never `usize`).

## Edits outside the new code

- `C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\core\src\lib.rs`: add `pub mod bible;` keeping the `pub mod` lines in alphabetical order.

## Out of scope

- Reference parsing, Bible database code, anything in `crates/services`, Cargo.toml.
