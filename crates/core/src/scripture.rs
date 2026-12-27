//! core::scripture -- Pure scripture slide and deck builders and clipboard text.
//! Layer: core  Rank: 2 (imports core::bible, core::content, core::types)
//! Invariant: verses are split by `verses_per_slide` (1..=10); inputs are never mutated.

use crate::bible::BibleVerse;
use crate::content::{DeckItem, DeckItemKind, Section, Slide};
use crate::js_text::js_trim;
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
pub fn format_verse_range_ref(verses: &[BibleVerse], translation_abbr: Option<&str>) -> String {
  let (Some(first), Some(last)) = (verses.first(), verses.last()) else {
    return String::new();
  };
  let suffix = match translation_abbr.map(js_trim) {
    Some(abbr) if !abbr.is_empty() => format!(" ({abbr})"),
    _ => String::new(),
  };
  let range = if first.book_id == last.book_id && first.chapter == last.chapter {
    if first.verse == last.verse {
      format!("{} {}:{}", first.book_name, first.chapter, first.verse)
    } else {
      format!(
        "{} {}:{}-{}",
        first.book_name, first.chapter, first.verse, last.verse
      )
    }
  } else {
    format!(
      "{} {}:{}-{}:{}",
      first.book_name, first.chapter, first.verse, last.chapter, last.verse
    )
  };
  format!("{range}{suffix}")
}

/// Split `verses` into slides of `verses_per_slide`, each with lines, verse spans, and a reference.
#[must_use]
pub fn verses_to_slides(verses: &[BibleVerse], options: &VersesToSlidesOptions<'_>) -> Vec<Slide> {
  let per = options.verses_per_slide.clamp(1, 10) as usize;
  verses
    .chunks(per)
    .enumerate()
    .filter_map(|(index, chunk)| {
      let first = chunk.first()?;
      let lines = chunk
        .iter()
        .map(|verse| {
          if options.show_verse_numbers {
            format!("{} {}", verse.verse, verse.text)
          } else {
            verse.text.clone()
          }
        })
        .collect();
      let verse_spans = chunk
        .iter()
        .map(|verse| VerseSpan {
          verse_number: options.show_verse_numbers.then_some(verse.verse),
          text: verse.text.clone(),
        })
        .collect();
      Some(Slide {
        id: format!(
          "bible-{}-{}-{}-{}",
          first.book_id, first.chapter, first.verse, index
        ),
        lines,
        verse_spans: Some(verse_spans),
        reference: Some(format_verse_range_ref(
          chunk,
          options.translation_abbreviation,
        )),
        ..Slide::default()
      })
    })
    .collect()
}

/// Build a render-ready scripture `DeckItem` (bible kind) with one `verse` section holding all slides.
#[must_use]
pub fn verses_to_deck_item(verses: &[BibleVerse], options: &VersesToDeckOptions<'_>) -> DeckItem {
  let slide_options = VersesToSlidesOptions {
    verses_per_slide: options.verses_per_slide,
    show_verse_numbers: options.show_verse_numbers,
    translation_abbreviation: Some(options.translation_abbreviation),
  };
  let (id, title, section_id, slides) = match verses.first() {
    Some(first) => (
      format!(
        "bible-{}-{}-{}-{}",
        options.translation_id, first.book_id, first.chapter, first.verse
      ),
      format_verse_range_ref(verses, Some(options.translation_abbreviation)),
      format!("sec-bible-{}-{}", first.book_id, first.chapter),
      verses_to_slides(verses, &slide_options),
    ),
    None => (
      format!("bible-{}-0-0-0", options.translation_id),
      "Scripture".to_string(),
      "sec-bible-0-0".to_string(),
      Vec::new(),
    ),
  };
  DeckItem {
    id,
    kind: DeckItemKind::Bible,
    title: title.clone(),
    author: None,
    key: None,
    ccli: None,
    copyright: None,
    sections: vec![Section {
      id: section_id,
      label: title,
      section_type: "verse".to_string(),
      slides,
    }],
    arrangement: None,
  }
}

/// Plain text for the clipboard: the reference line, then one `N text` line per verse.
#[must_use]
pub fn format_copy_passage_text(verses: &[BibleVerse], translation_abbr: Option<&str>) -> String {
  if verses.is_empty() {
    return String::new();
  }
  let mut lines = vec![format_verse_range_ref(verses, translation_abbr)];
  lines.extend(
    verses
      .iter()
      .map(|verse| format!("{} {}", verse.verse, verse.text)),
  );
  lines.join("\n")
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
  use super::*;
  use serde_json::json;

  const J16: &str = "For God so loved the world, that he gave his only begotten Son.";
  const J17: &str = "For God sent not his Son into the world to condemn the world.";
  const J18: &str = "He that believeth on him is not condemned.";

  fn john() -> Vec<BibleVerse> {
    serde_json::from_value(json!([
      {"bookId":43,"bookName":"John","chapter":3,"verse":16,"text":J16},
      {"bookId":43,"bookName":"John","chapter":3,"verse":17,"text":J17},
      {"bookId":43,"bookName":"John","chapter":3,"verse":18,"text":J18}
    ]))
    .unwrap()
  }

  fn verse(book_id: u32, book_name: &str, chapter: u32, verse: u32) -> BibleVerse {
    BibleVerse {
      book_id,
      book_name: book_name.to_string(),
      chapter,
      verse,
      text: "x".to_string(),
    }
  }

  fn slides_json(
    verses: &[BibleVerse],
    per: u32,
    numbers: bool,
    abbr: Option<&str>,
  ) -> serde_json::Value {
    serde_json::to_value(verses_to_slides(
      verses,
      &VersesToSlidesOptions {
        verses_per_slide: per,
        show_verse_numbers: numbers,
        translation_abbreviation: abbr,
      },
    ))
    .unwrap()
  }

  #[test]
  fn scripture_ref_formats_single_range_and_cross_chapter() {
    assert_eq!(
      format_verse_range_ref(&john()[..1], Some("KJV")),
      "John 3:16 (KJV)"
    );
    assert_eq!(
      format_verse_range_ref(&john(), Some("WEB")),
      "John 3:16-18 (WEB)"
    );
    assert_eq!(format_verse_range_ref(&[], None), "");
    assert_eq!(format_verse_range_ref(&john(), None), "John 3:16-18");
    assert_eq!(format_verse_range_ref(&john(), Some("   ")), "John 3:16-18");
    assert_eq!(
      format_verse_range_ref(&john()[1..2], Some(" KJV ")),
      "John 3:17 (KJV)"
    );
    assert_eq!(
      format_verse_range_ref(
        &[verse(43, "John", 3, 36), verse(43, "John", 4, 1)],
        Some("KJV")
      ),
      "John 3:36-4:1 (KJV)"
    );
    assert_eq!(
      format_verse_range_ref(&[verse(43, "John", 21, 25), verse(44, "Acts", 1, 1)], None),
      "John 21:25-1:1"
    );
  }

  #[test]
  fn scripture_slides_split_by_verses_per_slide_with_spans() {
    assert_eq!(
      slides_json(&john(), 2, true, Some("KJV")),
      json!([
        {
          "id": "bible-43-3-16-0",
          "lines": [format!("16 {J16}"), format!("17 {J17}")],
          "verseSpans": [
            {"verseNumber": 16, "text": J16},
            {"verseNumber": 17, "text": J17}
          ],
          "reference": "John 3:16-17 (KJV)"
        },
        {
          "id": "bible-43-3-18-1",
          "lines": [format!("18 {J18}")],
          "verseSpans": [{"verseNumber": 18, "text": J18}],
          "reference": "John 3:18 (KJV)"
        }
      ])
    );
    assert_eq!(
      slides_json(&john(), 1, false, Some("WEB")),
      json!([
        {
          "id": "bible-43-3-16-0",
          "lines": [J16],
          "verseSpans": [{"text": J16}],
          "reference": "John 3:16 (WEB)"
        },
        {
          "id": "bible-43-3-17-1",
          "lines": [J17],
          "verseSpans": [{"text": J17}],
          "reference": "John 3:17 (WEB)"
        },
        {
          "id": "bible-43-3-18-2",
          "lines": [J18],
          "verseSpans": [{"text": J18}],
          "reference": "John 3:18 (WEB)"
        }
      ])
    );
    assert_eq!(slides_json(&[], 2, true, None), json!([]));
  }

  #[test]
  fn scripture_slides_clamp_verses_per_slide() {
    assert_eq!(
      slides_json(&john(), 0, false, None)
        .as_array()
        .unwrap()
        .len(),
      3
    );
    assert_eq!(
      slides_json(&john(), 99, false, None)
        .as_array()
        .unwrap()
        .len(),
      1
    );

    let psalms: Vec<BibleVerse> = (1..=12u32)
      .map(|v| BibleVerse {
        book_id: 19,
        book_name: "Psalms".to_string(),
        chapter: 23,
        verse: v,
        text: format!("t{v}"),
      })
      .collect();
    let slides = slides_json(&psalms, 99, true, Some("KJV"));
    let got: Vec<(String, String, usize)> = slides
      .as_array()
      .unwrap()
      .iter()
      .map(|s| {
        (
          s["id"].as_str().unwrap().to_string(),
          s["reference"].as_str().unwrap().to_string(),
          s["lines"].as_array().unwrap().len(),
        )
      })
      .collect();
    assert_eq!(
      got,
      vec![
        (
          "bible-19-23-1-0".to_string(),
          "Psalms 23:1-10 (KJV)".to_string(),
          10
        ),
        (
          "bible-19-23-11-1".to_string(),
          "Psalms 23:11-12 (KJV)".to_string(),
          2
        ),
      ]
    );
  }

  #[test]
  fn scripture_deck_item_and_empty_deck() {
    let options = VersesToDeckOptions {
      translation_id: "kjv",
      translation_abbreviation: "KJV",
      verses_per_slide: 2,
      show_verse_numbers: true,
    };
    let deck = serde_json::to_value(verses_to_deck_item(&john(), &options)).unwrap();
    assert_eq!(deck["id"], json!("bible-kjv-43-3-16"));
    assert_eq!(deck["kind"], json!("bible"));
    assert_eq!(deck["title"], json!("John 3:16-18 (KJV)"));
    let sections = deck["sections"].as_array().unwrap();
    assert_eq!(sections.len(), 1);
    assert_eq!(sections[0]["id"], json!("sec-bible-43-3"));
    assert_eq!(sections[0]["label"], json!("John 3:16-18 (KJV)"));
    assert_eq!(sections[0]["type"], json!("verse"));
    assert_eq!(
      sections[0]["slides"],
      slides_json(&john(), 2, true, Some("KJV"))
    );

    let empty = serde_json::to_value(verses_to_deck_item(&[], &options)).unwrap();
    assert_eq!(
      empty,
      json!({
        "id": "bible-kjv-0-0-0",
        "kind": "bible",
        "title": "Scripture",
        "sections": [
          {"id": "sec-bible-0-0", "label": "Scripture", "type": "verse", "slides": []}
        ]
      })
    );
  }

  #[test]
  fn scripture_copy_text() {
    assert_eq!(
      format_copy_passage_text(&john(), Some("KJV")),
      format!("John 3:16-18 (KJV)\n16 {J16}\n17 {J17}\n18 {J18}")
    );
    assert_eq!(
      format_copy_passage_text(&john()[..1], None),
      format!("John 3:16\n16 {J16}")
    );
    assert_eq!(format_copy_passage_text(&[], Some("KJV")), "");
  }

  #[test]
  fn trim230_scripture_abbreviation_like_js() {
    let verses = [verse(43, "John", 3, 16)];
    let label = |abbr: &str| format_verse_range_ref(&verses, Some(abbr));
    assert_eq!(label("\u{feff}KJV\u{feff}"), "John 3:16 (KJV)");
    assert_eq!(label("\u{feff}"), "John 3:16");
    assert_eq!(label("\u{85}"), "John 3:16 (\u{85})");
  }
}
