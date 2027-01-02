//! core::bible -- Bible translation, book, verse, and lookup types shared with presenting-app.
//! Layer: core  Rank: 0 (serde only)
//! Invariant: JSON keys are camelCase exactly as `shared/types.ts`; optional fields are omitted when `None`.

use std::collections::HashSet;
use std::sync::LazyLock;

use regex::Regex;
use serde::{Deserialize, Serialize};
use unicode_normalization::UnicodeNormalization;

static COLON_REF_RE: LazyLock<Option<Regex>> = LazyLock::new(|| {
  Regex::new(
    r"^(.*?)[\s\x{feff}&&[^\x{85}]]+([0-9]+)[\s\x{feff}&&[^\x{85}]]*:[\s\x{feff}&&[^\x{85}]]*([0-9]+)(?:[\s\x{feff}&&[^\x{85}]]*-[\s\x{feff}&&[^\x{85}]]*([0-9]+))?$",
  )
  .ok()
});
static CHAPTER_OR_SINGLE_VERSE_REF_RE: LazyLock<Option<Regex>> = LazyLock::new(|| {
  Regex::new(
    r"^(.*?)[\s\x{feff}&&[^\x{85}]]+([0-9]+)(?:[\s\x{feff}&&[^\x{85}]]*-[\s\x{feff}&&[^\x{85}]]*([0-9]+))?$",
  )
  .ok()
});
static PREFIX_3_RE: LazyLock<Option<Regex>> =
  LazyLock::new(|| Regex::new(r"^(?:iii|third|3rd)[\s\x{feff}&&[^\x{85}]]+").ok());
static PREFIX_2_RE: LazyLock<Option<Regex>> =
  LazyLock::new(|| Regex::new(r"^(?:ii|second|2nd)[\s\x{feff}&&[^\x{85}]]+").ok());
static PREFIX_1_RE: LazyLock<Option<Regex>> =
  LazyLock::new(|| Regex::new(r"^(?:i|first|1st)[\s\x{feff}&&[^\x{85}]]+").ok());
static NUM_ALPHA_RE: LazyLock<Option<Regex>> =
  LazyLock::new(|| Regex::new(r"^([123])([a-z])").ok());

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

/// Most verses one text search returns.
pub const BIBLE_SEARCH_LIMIT: usize = 200;

/// Verses found by a text search, best match first (M16).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BibleSearchResult {
  /// Number of matching verses, also those over [`BIBLE_SEARCH_LIMIT`].
  pub total: u32,
  /// The first matches.
  pub verses: Vec<BibleVerse>,
}

/// Fold diacritics, punctuation, Roman numerals, and whitespace for accent/case-insensitive Bible book lookup.
#[must_use]
pub fn normalize_bible_lookup_token(raw: &str) -> String {
  let stripped: String = raw
    .nfd()
    .filter(|c| !('\u{0300}'..='\u{036f}').contains(c))
    .collect();
  let mut folded = stripped
    .to_lowercase()
    .replace('.', " ")
    .split(crate::js_text::is_js_whitespace)
    .filter(|word| !word.is_empty())
    .collect::<Vec<_>>()
    .join(" ");

  if folded.is_empty() {
    return String::new();
  }

  if let Some(re) = PREFIX_3_RE.as_ref() {
    folded = re.replace(&folded, "3 ").into_owned();
  }
  if let Some(re) = PREFIX_2_RE.as_ref() {
    folded = re.replace(&folded, "2 ").into_owned();
  }
  if let Some(re) = PREFIX_1_RE.as_ref() {
    folded = re.replace(&folded, "1 ").into_owned();
  }
  if let Some(re) = NUM_ALPHA_RE.as_ref() {
    folded = re.replace(&folded, "$1 $2").into_owned();
  }

  folded
}

fn get_book_tokens(book: &BibleBook) -> Vec<String> {
  let mut seen = HashSet::new();
  let mut tokens = Vec::new();
  for raw in std::iter::once(book.name.as_str())
    .chain(std::iter::once(book.short_name.as_str()))
    .chain(book.aliases.iter().map(String::as_str))
  {
    let clean = normalize_bible_lookup_token(raw);
    if !clean.is_empty() && seen.insert(clean.clone()) {
      tokens.push(clean);
    }
  }
  tokens
}

/// The single book whose name/short name/aliases match exactly, else the single prefix match
/// (query of at least 2 compact chars); `None` when none or ambiguous.
#[must_use]
pub fn resolve_book_by_token<'a>(
  raw_book_query: &str,
  books: &'a [BibleBook],
) -> Option<&'a BibleBook> {
  let query_token = normalize_bible_lookup_token(raw_book_query);
  if query_token.is_empty() {
    return None;
  }
  let query_compact = query_token.replace(' ', "");

  let mut exact_matches: Vec<&'a BibleBook> = Vec::new();
  for book in books {
    let tokens = get_book_tokens(book);
    if tokens
      .iter()
      .any(|token| *token == query_token || token.replace(' ', "") == query_compact)
    {
      exact_matches.push(book);
    }
  }
  if exact_matches.len() == 1 {
    return exact_matches.first().copied();
  }
  if exact_matches.len() > 1 {
    return None;
  }

  if query_compact.chars().count() < 2 {
    return None;
  }

  let mut prefix_matches: Vec<&'a BibleBook> = Vec::new();
  for book in books {
    let tokens = get_book_tokens(book);
    if tokens.iter().any(|token| {
      token.starts_with(&query_token) || token.replace(' ', "").starts_with(&query_compact)
    }) {
      prefix_matches.push(book);
    }
  }

  if prefix_matches.len() == 1 {
    prefix_matches.first().copied()
  } else {
    None
  }
}

/// Parse a typed scripture reference (`John 3:16-18`, `Jude 24`, `Psalm 23`, `Génesis 1:1`) against a translation's book table.
#[must_use]
pub fn parse_reference(raw_query: &str, books: &[BibleBook]) -> Option<ParsedBibleReference> {
  if books.is_empty() {
    return None;
  }

  let normalized_query = raw_query
    .replace(['–', '—'], "-")
    .split(crate::js_text::is_js_whitespace)
    .filter(|word| !word.is_empty())
    .collect::<Vec<_>>()
    .join(" ");
  if normalized_query.is_empty() {
    return None;
  }

  if let Some(colon_re) = COLON_REF_RE.as_ref()
    && let Some(caps) = colon_re.captures(&normalized_query)
  {
    let book = resolve_book_by_token(caps.get(1)?.as_str(), books)?;
    let chapter = caps.get(2)?.as_str().parse::<u32>().ok()?;
    let verse_start = caps.get(3)?.as_str().parse::<u32>().ok()?;
    let verse_end = match caps.get(4) {
      Some(m) => Some(m.as_str().parse::<u32>().ok()?),
      None => None,
    };

    if chapter < 1
      || chapter > book.chapter_count
      || verse_start < 1
      || verse_end.is_some_and(|end| end < verse_start)
    {
      return None;
    }

    let ref_suffix = match verse_end {
      Some(end) => format!("{verse_start}-{end}"),
      None => format!("{verse_start}"),
    };
    return Some(ParsedBibleReference {
      book_id: book.id,
      book_name: book.name.clone(),
      chapter,
      verse_start,
      verse_end,
      whole_chapter: false,
      normalized_ref: format!("{} {chapter}:{ref_suffix}", book.name),
    });
  }

  let chapter_re = CHAPTER_OR_SINGLE_VERSE_REF_RE.as_ref()?;
  let caps = chapter_re.captures(&normalized_query)?;
  let book = resolve_book_by_token(caps.get(1)?.as_str(), books)?;

  let num1 = caps.get(2)?.as_str().parse::<u32>().ok()?;
  let num2 = match caps.get(3) {
    Some(m) => Some(m.as_str().parse::<u32>().ok()?),
    None => None,
  };
  if num1 < 1 {
    return None;
  }

  // Single-chapter books (e.g. Jude) accept `Jude 24` and `Jude 24-25`, while `Jude 1` selects the whole chapter.
  if book.chapter_count == 1 && (num2.is_some() || num1 > 1) {
    if num2.is_some_and(|end| end < num1) {
      return None;
    }
    let ref_suffix = match num2 {
      Some(end) => format!("{num1}-{end}"),
      None => format!("{num1}"),
    };
    return Some(ParsedBibleReference {
      book_id: book.id,
      book_name: book.name.clone(),
      chapter: 1,
      verse_start: num1,
      verse_end: num2,
      whole_chapter: false,
      normalized_ref: format!("{} 1:{ref_suffix}", book.name),
    });
  }

  if num2.is_some() || num1 > book.chapter_count {
    return None;
  }

  Some(ParsedBibleReference {
    book_id: book.id,
    book_name: book.name.clone(),
    chapter: num1,
    verse_start: 1,
    verse_end: None,
    whole_chapter: true,
    normalized_ref: format!("{} {num1}", book.name),
  })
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

  fn sample_books() -> Vec<BibleBook> {
    vec![
      BibleBook {
        id: 1,
        name: "Genesis".into(),
        short_name: "Gen".into(),
        aliases: vec!["gen".into(), "ge".into(), "génesis".into()],
        chapter_count: 50,
      },
      BibleBook {
        id: 7,
        name: "Judges".into(),
        short_name: "Judg".into(),
        aliases: vec![
          "judg".into(),
          "jdg".into(),
          "jg".into(),
          "hakim-hakim".into(),
        ],
        chapter_count: 21,
      },
      BibleBook {
        id: 19,
        name: "Psalms".into(),
        short_name: "Ps".into(),
        aliases: vec!["ps".into(), "psa".into(), "psalm".into(), "mazmur".into()],
        chapter_count: 150,
      },
      BibleBook {
        id: 43,
        name: "John".into(),
        short_name: "John".into(),
        aliases: vec!["jn".into(), "joh".into(), "yohanes".into()],
        chapter_count: 21,
      },
      BibleBook {
        id: 62,
        name: "1 John".into(),
        short_name: "1John".into(),
        aliases: vec![
          "1jn".into(),
          "1jo".into(),
          "i john".into(),
          "1 yohanes".into(),
        ],
        chapter_count: 5,
      },
      BibleBook {
        id: 65,
        name: "Jude".into(),
        short_name: "Jude".into(),
        aliases: vec!["jude".into(), "jud".into(), "jd".into(), "yudas".into()],
        chapter_count: 1,
      },
      BibleBook {
        id: 101,
        name: "Kejadian".into(),
        short_name: "Kej".into(),
        aliases: vec!["kej".into(), "kejadian".into()],
        chapter_count: 50,
      },
    ]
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

  #[test]
  fn bible_parse_react_cases() {
    let books = sample_books();

    assert_eq!(
      parse_reference("Judges 6:12", &books),
      Some(ParsedBibleReference {
        book_id: 7,
        book_name: "Judges".into(),
        chapter: 6,
        verse_start: 12,
        verse_end: None,
        whole_chapter: false,
        normalized_ref: "Judges 6:12".into(),
      })
    );

    assert_eq!(
      parse_reference("Jude 1:24", &books),
      Some(ParsedBibleReference {
        book_id: 65,
        book_name: "Jude".into(),
        chapter: 1,
        verse_start: 24,
        verse_end: None,
        whole_chapter: false,
        normalized_ref: "Jude 1:24".into(),
      })
    );

    assert_eq!(
      parse_reference("Jude 24-25", &books),
      Some(ParsedBibleReference {
        book_id: 65,
        book_name: "Jude".into(),
        chapter: 1,
        verse_start: 24,
        verse_end: Some(25),
        whole_chapter: false,
        normalized_ref: "Jude 1:24-25".into(),
      })
    );

    assert_eq!(
      parse_reference("Jude 1", &books),
      Some(ParsedBibleReference {
        book_id: 65,
        book_name: "Jude".into(),
        chapter: 1,
        verse_start: 1,
        verse_end: None,
        whole_chapter: true,
        normalized_ref: "Jude 1".into(),
      })
    );

    assert_eq!(
      parse_reference("1 John 3:16-18", &books),
      Some(ParsedBibleReference {
        book_id: 62,
        book_name: "1 John".into(),
        chapter: 3,
        verse_start: 16,
        verse_end: Some(18),
        whole_chapter: false,
        normalized_ref: "1 John 3:16-18".into(),
      })
    );

    assert_eq!(
      parse_reference("1Jn 3:16–18", &books).map(|r| r.book_id),
      Some(62)
    );
    assert_eq!(
      parse_reference("I John 3:16", &books).map(|r| r.book_id),
      Some(62)
    );

    assert_eq!(
      parse_reference("Psalm 23", &books),
      Some(ParsedBibleReference {
        book_id: 19,
        book_name: "Psalms".into(),
        chapter: 23,
        verse_start: 1,
        verse_end: None,
        whole_chapter: true,
        normalized_ref: "Psalms 23".into(),
      })
    );

    assert_eq!(
      parse_reference("Kejadian 1:1-3", &books).map(|r| r.book_id),
      Some(101)
    );
    assert_eq!(
      parse_reference("Mázmur 23:1", &books).map(|r| r.book_id),
      Some(19)
    );
    assert_eq!(
      parse_reference("Génesis 1:1", &books).map(|r| r.book_id),
      Some(1)
    );

    assert_eq!(parse_reference("J 1:1", &books), None);
    assert_eq!(parse_reference("John 99:1", &books), None);
    assert_eq!(parse_reference("John 3:18-16", &books), None);
  }

  #[test]
  fn bible_parse_extra_cases() {
    let books = sample_books();

    assert_eq!(parse_reference("Ju 1:1", &books), None);
    assert_eq!(
      parse_reference("Jud 3", &books),
      Some(ParsedBibleReference {
        book_id: 65,
        book_name: "Jude".into(),
        chapter: 1,
        verse_start: 3,
        verse_end: None,
        whole_chapter: false,
        normalized_ref: "Jude 1:3".into(),
      })
    );
    assert_eq!(
      parse_reference("jo 3:16", &books),
      Some(ParsedBibleReference {
        book_id: 43,
        book_name: "John".into(),
        chapter: 3,
        verse_start: 16,
        verse_end: None,
        whole_chapter: false,
        normalized_ref: "John 3:16".into(),
      })
    );
    assert_eq!(parse_reference("Psa 151", &books), None);
    assert_eq!(parse_reference("Jude 2-1", &books), None);
    assert_eq!(parse_reference("John 3:0", &books), None);
    assert_eq!(
      parse_reference("Gen 1 : 1 - 3", &books),
      Some(ParsedBibleReference {
        book_id: 1,
        book_name: "Genesis".into(),
        chapter: 1,
        verse_start: 1,
        verse_end: Some(3),
        whole_chapter: false,
        normalized_ref: "Genesis 1:1-3".into(),
      })
    );
    assert_eq!(parse_reference("Genesis", &books), None);
    assert_eq!(parse_reference("Psalms 23-24", &books), None);
    assert_eq!(
      parse_reference("1 yohanes 2:1", &books),
      Some(ParsedBibleReference {
        book_id: 62,
        book_name: "1 John".into(),
        chapter: 2,
        verse_start: 1,
        verse_end: None,
        whole_chapter: false,
        normalized_ref: "1 John 2:1".into(),
      })
    );
    let judges = parse_reference("hakim-hakim 1:1", &books).unwrap();
    assert_eq!(judges.book_id, 7);
    assert_eq!(judges.normalized_ref, "Judges 1:1");
    let yudas = parse_reference("Yudas 1:3", &books).unwrap();
    assert_eq!(yudas.book_id, 65);
    assert_eq!(yudas.normalized_ref, "Jude 1:3");
    assert_eq!(
      parse_reference("Joh 3:16—17", &books),
      Some(ParsedBibleReference {
        book_id: 43,
        book_name: "John".into(),
        chapter: 3,
        verse_start: 16,
        verse_end: Some(17),
        whole_chapter: false,
        normalized_ref: "John 3:16-17".into(),
      })
    );
    assert_eq!(parse_reference("John 3:16", &[]), None);
  }

  #[test]
  fn bible_parse_token_fold() {
    assert_eq!(normalize_bible_lookup_token("  Gén.  esis "), "gen esis");
    assert_eq!(normalize_bible_lookup_token("1st John"), "1 john");
    assert_eq!(normalize_bible_lookup_token("Second Kings"), "2 kings");
    assert_eq!(normalize_bible_lookup_token("III John"), "3 john");
    assert_eq!(normalize_bible_lookup_token("iii john"), "3 john");
    assert_eq!(normalize_bible_lookup_token("1John"), "1 john");
    assert_eq!(normalize_bible_lookup_token("2Sam."), "2 sam");
    assert_eq!(normalize_bible_lookup_token("I"), "i");
    assert_eq!(normalize_bible_lookup_token("First"), "first");
    assert_eq!(normalize_bible_lookup_token(""), "");
    assert_eq!(normalize_bible_lookup_token("  ..  "), "");
    assert_eq!(normalize_bible_lookup_token("Mázmur"), "mazmur");
  }

  #[test]
  fn jswsb_bible_tokens() {
    let cases = [
      ("1\u{85}john", "1\u{85}john"),
      ("1\u{feff}john", "1 john"),
      ("ii\u{85}kings", "ii\u{85}kings"),
      ("ii\u{feff}kings", "2 kings"),
      ("\u{85}john\u{85}", "\u{85}john\u{85}"),
      ("\u{feff}john\u{feff}", "john"),
    ];
    for (input, expected) in cases {
      assert_eq!(normalize_bible_lookup_token(input), expected, "{input:?}");
    }
  }

  #[test]
  fn jswsb_bible_references() {
    let books = vec![BibleBook {
      id: 43,
      name: "John".to_string(),
      short_name: "Jn".to_string(),
      aliases: vec![],
      chapter_count: 21,
    }];
    let parse = |q: &str| parse_reference(q, &books).map(|r| r.normalized_ref);
    for q in ["John\u{85}3:16", "John 3\u{85}:16", "John \u{663}:16"] {
      assert_eq!(parse(q), None, "{q:?}");
    }
    for q in ["John\u{feff}3:16", "John 3\u{feff}:\u{feff}16", "John 3:16"] {
      assert_eq!(parse(q), Some("John 3:16".to_string()), "{q:?}");
    }
  }
}
