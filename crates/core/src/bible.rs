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

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
  use super::*;
  use serde::de::DeserializeOwned;
  use serde_json::Value;

  /// Parse `raw` into `T`, serialize it back, and require the same JSON value.
  fn roundtrip<T: DeserializeOwned + Serialize>(raw: &str) {
    let parsed: T = serde_json::from_str(raw).unwrap();
    let expected: Value = serde_json::from_str(raw).unwrap();
    assert_eq!(serde_json::to_value(&parsed).unwrap(), expected);
  }

  #[test]
  fn types_translation_and_book_roundtrip() {
    roundtrip::<BibleTranslationInfo>(
      r#"{"id":"kjv","name":"King James Version","abbreviation":"KJV","language":"en","bookCount":66}"#,
    );
    roundtrip::<BibleBook>(
      r#"{"id":43,"name":"John","shortName":"John","aliases":["jn","joh","yohanes"],"chapterCount":21}"#,
    );
  }

  #[test]
  fn types_verse_and_reference_roundtrip() {
    roundtrip::<BibleVerse>(
      r#"{"bookId":43,"bookName":"John","chapter":3,"verse":16,"text":"For God so loved the world, that he gave his only begotten Son."}"#,
    );
    roundtrip::<ParsedBibleReference>(
      r#"{"bookId":65,"bookName":"Jude","chapter":1,"verseStart":24,"verseEnd":25,"wholeChapter":false,"normalizedRef":"Jude 1:24-25"}"#,
    );
    roundtrip::<ParsedBibleReference>(
      r#"{"bookId":7,"bookName":"Judges","chapter":6,"verseStart":12,"wholeChapter":false,"normalizedRef":"Judges 6:12"}"#,
    );
  }

  #[test]
  fn types_lookup_result_roundtrip() {
    roundtrip::<BibleLookupResult>(
      r#"{"translationId":"kjv","translationAbbreviation":"KJV","reference":{"bookId":7,"bookName":"Judges","chapter":6,"verseStart":12,"wholeChapter":false,"normalizedRef":"Judges 6:12"},"verses":[{"bookId":43,"bookName":"John","chapter":3,"verse":16,"text":"For God so loved the world, that he gave his only begotten Son."}]}"#,
    );
  }
}
