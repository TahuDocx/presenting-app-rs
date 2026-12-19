//! presenting_core::content -- Song, Slide, Section, DeckItem and Presentation content types.
//! Layer: core  Rank: 0  (pure data; serde only)
//! Invariant: Field names serialize camelCase exactly as presenting-app `shared/types.ts`; Rust field
//! names are the snake_case of the TS names (TS `type` becomes `section_type`).

use std::collections::BTreeMap;

use serde::{Deserialize, Deserializer, Serialize};

use crate::types::{BackgroundSpec, LayoutElement, VerseSpan};

/// One slide: lyric lines plus optional notes, dwell time, layout elements and background.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Slide {
  /// Stable slide id, e.g. `sec-1-verse-1-s1`.
  pub id: String,
  /// Audience lines (chords already stripped).
  pub lines: Vec<String>,
  /// Operator notes, lines joined by `\n`.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub notes: Option<String>,
  /// Auto-advance dwell time in milliseconds.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub dwell_ms: Option<u64>,
  /// Per-slide positioned elements.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub elements: Option<Vec<LayoutElement>>,
  /// Per-slide background.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub background: Option<BackgroundSpec>,
  /// Verse spans (scripture slides).
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub verse_spans: Option<Vec<VerseSpan>>,
  /// Scripture reference text.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub reference: Option<String>,
}

/// A labelled group of slides (`Verse 1`, `Chorus`, ...).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Section {
  /// Stable section id, e.g. `sec-1-verse-1`.
  pub id: String,
  /// Section label as typed in `lyrics.txt`.
  pub label: String,
  /// Section type id (JSON key `type`), e.g. `verse`.
  #[serde(rename = "type")]
  pub section_type: String,
  /// Slides in order.
  pub slides: Vec<Slide>,
}

/// Which kind of content a `DeckItem` holds (`DeckItem.kind` in TS).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DeckItemKind {
  /// A song.
  Song,
  /// A presentation.
  Presentation,
  /// A bible passage.
  Bible,
}

/// A render-ready deck shown in the slides panel and sent to output.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeckItem {
  /// Deck id (the song slug for songs).
  pub id: String,
  /// Content kind.
  pub kind: DeckItemKind,
  /// Title.
  pub title: String,
  /// Author.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub author: Option<String>,
  /// Musical key.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub key: Option<String>,
  /// CCLI number.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub ccli: Option<String>,
  /// Copyright line.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub copyright: Option<String>,
  /// Sections in stored order.
  pub sections: Vec<Section>,
  /// Section labels in play order.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub arrangement: Option<Vec<String>>,
}

/// A stored presentation (`Presentation` in TS).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Presentation {
  /// On-disk schema version.
  pub schema_version: u32,
  /// Stable slug.
  pub slug: String,
  /// Title.
  pub title: String,
  /// Tags.
  pub tags: Vec<String>,
  /// Collections.
  pub collections: Vec<String>,
  /// Default template id.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub default_template: Option<String>,
  /// Sections.
  pub sections: Vec<Section>,
  /// Creation time (ISO string).
  pub created_at: String,
  /// Last update time (ISO string).
  pub updated_at: String,
  /// Last presented time (ISO string).
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub last_presented_at: Option<String>,
}

/// One row of the presentation list (`PresentationSummary` in TS).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PresentationSummary {
  /// Stable slug.
  pub slug: String,
  /// Title.
  pub title: String,
  /// Tags.
  pub tags: Vec<String>,
  /// Collections.
  pub collections: Vec<String>,
  /// Number of slides.
  pub slide_count: u32,
  /// First lines of text for the preview.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub preview_lines: Option<Vec<String>>,
  /// Last update time (ISO string).
  pub updated_at: String,
  /// Last presented time (ISO string).
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub last_presented_at: Option<String>,
  /// True when the stored file could not be read.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub corrupt: Option<bool>,
  /// Error text when the stored file is corrupt.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub error_message: Option<String>,
}

/// Absent keeps `None`; JSON `null` becomes `Some(None)`; a value becomes `Some(Some(v))`.
///
/// # Errors
/// Returns the inner `T` deserializer error when the value is present but not a valid `T`.
fn double_option<'de, T, D>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
  T: Deserialize<'de>,
  D: Deserializer<'de>,
{
  Option::<T>::deserialize(deserializer).map(Some)
}

/// `song.json` contents (`SongMeta` in TS).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SongMeta {
  /// On-disk schema version.
  pub schema_version: u32,
  /// Stable slug.
  pub slug: String,
  /// Title.
  pub title: String,
  /// Author.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub author: Option<String>,
  /// CCLI number.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub ccli: Option<String>,
  /// Musical key.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub key: Option<String>,
  /// Copyright line.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub copyright: Option<String>,
  /// Transpose in semitones.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub transpose: Option<i32>,
  /// Capo fret.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub capo: Option<i32>,
  /// Tags.
  pub tags: Vec<String>,
  /// Collections.
  pub collections: Vec<String>,
  /// Default template id.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub default_template: Option<String>,
  /// Section labels in play order.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub arrangement: Option<Vec<String>>,
  /// Last background used: absent = never set, `null` = cleared.
  #[serde(
    default,
    deserialize_with = "double_option",
    skip_serializing_if = "Option::is_none"
  )]
  pub last_background: Option<Option<BackgroundSpec>>,
  /// Per-slide backgrounds keyed `"<section label>#<1-based slide index>"`.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub slide_backgrounds: Option<BTreeMap<String, BackgroundSpec>>,
  /// ISO time the song last went live.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub last_presented_at: Option<String>,
  /// Maximum lines per slide.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub max_lines_per_slide: Option<u32>,
  /// Explicit section type per label.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub section_types: Option<BTreeMap<String, String>>,
}

/// A stored song: every `SongMeta` field (same names, same order, same attributes, no flatten)
/// followed by the two fields below.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Song {
  /// On-disk schema version.
  pub schema_version: u32,
  /// Stable slug.
  pub slug: String,
  /// Title.
  pub title: String,
  /// Author.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub author: Option<String>,
  /// CCLI number.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub ccli: Option<String>,
  /// Musical key.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub key: Option<String>,
  /// Copyright line.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub copyright: Option<String>,
  /// Transpose in semitones.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub transpose: Option<i32>,
  /// Capo fret.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub capo: Option<i32>,
  /// Tags.
  pub tags: Vec<String>,
  /// Collections.
  pub collections: Vec<String>,
  /// Default template id.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub default_template: Option<String>,
  /// Section labels in play order.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub arrangement: Option<Vec<String>>,
  /// Last background used: absent = never set, `null` = cleared.
  #[serde(
    default,
    deserialize_with = "double_option",
    skip_serializing_if = "Option::is_none"
  )]
  pub last_background: Option<Option<BackgroundSpec>>,
  /// Per-slide backgrounds keyed `"<section label>#<1-based slide index>"`.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub slide_backgrounds: Option<BTreeMap<String, BackgroundSpec>>,
  /// ISO time the song last went live.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub last_presented_at: Option<String>,
  /// Maximum lines per slide.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub max_lines_per_slide: Option<u32>,
  /// Explicit section type per label.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub section_types: Option<BTreeMap<String, String>>,
  /// Raw `lyrics.txt` text.
  pub lyrics_raw: String,
  /// Parsed sections.
  pub sections: Vec<Section>,
}

/// One row of the song list (`SongSummary` in TS).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SongSummary {
  /// Stable slug.
  pub slug: String,
  /// Title.
  pub title: String,
  /// Author.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub author: Option<String>,
  /// Musical key.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub key: Option<String>,
  /// CCLI number.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub ccli: Option<String>,
  /// Tags.
  pub tags: Vec<String>,
  /// Collections.
  pub collections: Vec<String>,
  /// Number of slides.
  pub slide_count: u32,
  /// ISO time the song last went live.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub last_presented_at: Option<String>,
  /// True when the stored file could not be read.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub corrupt: Option<bool>,
  /// Error text when the stored file is corrupt.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub error_message: Option<String>,
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
  use super::*;
  use serde_json::{Value, json};

  /// Parse `value` into `T`, serialize it back, and require the same JSON.
  fn round_trip<T: Serialize + for<'de> Deserialize<'de>>(value: &Value) -> T {
    let parsed: T = serde_json::from_value(value.clone()).unwrap();
    assert_eq!(&serde_json::to_value(&parsed).unwrap(), value);
    parsed
  }

  #[test]
  fn content_core_slide_and_section_round_trip() {
    let value = json!({
      "id": "sec-1-verse-1",
      "label": "Verse 1",
      "type": "verse",
      "slides": [
        {
          "id": "sec-1-verse-1-s1",
          "lines": ["Line one", "Line two"],
          "notes": "Hold softly",
          "dwellMs": 4500,
          "background": { "kind": "image", "src": "media://sunset.png", "fit": "cover" },
          "verseSpans": [{ "verseNumber": 3, "text": "For God so loved" }],
          "reference": "John 3:16"
        },
        { "id": "sec-1-verse-1-s2", "lines": [] }
      ]
    });
    let section: Section = round_trip(&value);
    assert_eq!(section.section_type, "verse");
    assert_eq!(section.slides[0].dwell_ms, Some(4500));
    assert_eq!(section.slides[1].notes, None);
  }

  #[test]
  fn content_core_deck_item_round_trip() {
    let value = json!({
      "id": "test-song",
      "kind": "song",
      "title": "Test Song",
      "author": "Anon",
      "key": "C",
      "ccli": "123",
      "copyright": "PD",
      "sections": [],
      "arrangement": ["Verse 1", "Chorus"]
    });
    let deck: DeckItem = round_trip(&value);
    assert_eq!(deck.kind, DeckItemKind::Song);
    for (text, kind) in [
      ("presentation", DeckItemKind::Presentation),
      ("bible", DeckItemKind::Bible),
    ] {
      let min = json!({ "id": "x", "kind": text, "title": "T", "sections": [] });
      assert_eq!(round_trip::<DeckItem>(&min).kind, kind);
    }
  }

  #[test]
  fn content_core_presentation_round_trip() {
    let presentation = json!({
      "schemaVersion": 1, "slug": "welcome", "title": "Welcome", "tags": [], "collections": [],
      "sections": [], "createdAt": "2026-12-14T09:00:00.000Z",
      "updatedAt": "2026-12-14T09:30:00.000Z"
    });
    assert_eq!(round_trip::<Presentation>(&presentation).slug, "welcome");

    let summary = json!({
      "slug": "welcome", "title": "Welcome", "tags": [], "collections": [], "slideCount": 2,
      "previewLines": ["Hello"], "updatedAt": "2026-12-14T09:30:00.000Z"
    });
    let parsed = round_trip::<PresentationSummary>(&summary);
    assert_eq!(parsed.preview_lines.map(|l| l.len()), Some(1));
  }

  #[test]
  fn content_song_round_trip_and_last_background_null() {
    let value = json!({
      "schemaVersion": 1,
      "slug": "grace",
      "title": "Grace",
      "tags": ["hymn"],
      "collections": ["sunday"],
      "arrangement": ["Verse 1", "Chorus", "Chorus"],
      "lastBackground": null,
      "slideBackgrounds": {
        "Chorus#1": { "kind": "image", "src": "media://sunset.png", "fit": "cover" },
        "Verse 1#2": {
          "kind": "video", "src": "media://clouds.mp4", "fit": "cover", "muted": true, "loop": true
        }
      },
      "maxLinesPerSlide": 2,
      "sectionTypes": { "Reff": "chorus" },
      "lyricsRaw": "Title: Grace",
      "sections": []
    });
    let song: Song = round_trip(&value);
    assert_eq!(song.last_background, Some(None));
    assert_eq!(song.slide_backgrounds.as_ref().map(BTreeMap::len), Some(2));
    assert_eq!(song.max_lines_per_slide, Some(2));

    let absent = json!({
      "schemaVersion": 1, "slug": "a", "title": "A", "tags": [], "collections": [],
      "lyricsRaw": "", "sections": []
    });
    assert_eq!(round_trip::<Song>(&absent).last_background, None);
  }

  #[test]
  fn content_song_summary_round_trip() {
    let song_summary = json!({
      "slug": "grace", "title": "Grace", "tags": [], "collections": ["sunday"],
      "slideCount": 4, "lastPresentedAt": "2026-12-14T09:00:00.000Z",
      "corrupt": true, "errorMessage": "bad json"
    });
    assert_eq!(round_trip::<SongSummary>(&song_summary).slide_count, 4);
  }
}
