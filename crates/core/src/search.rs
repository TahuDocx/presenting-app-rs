//! presenting_core::search -- Search types, text folding, FTS5 match query builder, and remote song hits.
//! Layer: core  Rank: 1
//! Invariant: Pure functions; JSON field names match presenting-app `shared/types.ts` (camelCase / lowercase).

use serde::{Deserialize, Serialize};
use unicode_normalization::UnicodeNormalization;

use crate::content::{Presentation, SongSummary};
use crate::js_text::{is_js_whitespace, js_trim};
use crate::lyrics::{ParseLyricsOptions, parse_lyrics_text};
use crate::types::LayoutElementType;

/// Maximum number of song hits returned to the phone remote by default (TS `REMOTE_SONG_SEARCH_LIMIT`).
pub const REMOTE_SONG_SEARCH_LIMIT: usize = 30;

/// Item kind indexed in `library.sqlite` FTS5 search (TS `SearchItemKind`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SearchItemKind {
  /// A song item.
  Song,
  /// A presentation item.
  Presentation,
}

/// Song hit returned by the remote song search query (TS `RemoteSongHit`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteSongHit {
  /// Stable song slug identifier.
  pub slug: String,
  /// Song title.
  pub title: String,
  /// Optional song author.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub author: Option<String>,
  /// Optional musical key.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub key: Option<String>,
}

/// Ranked FTS5 match returned by `search:query` (TS `SearchLibraryHit`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchLibraryHit {
  /// Kind of library item matched.
  pub kind: SearchItemKind,
  /// Slug of the matched item.
  pub slug: String,
  /// FTS5 rank score.
  pub rank: f64,
}

/// Response returned by `search:query` (TS `SearchLibraryResponse`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchLibraryResponse {
  /// Original search query string.
  pub query: String,
  /// Matched song slugs in rank order.
  pub song_slugs: Vec<String>,
  /// Matched presentation slugs in rank order.
  pub presentation_slugs: Vec<String>,
  /// Combined ranked hits across songs and presentations.
  pub hits: Vec<SearchLibraryHit>,
}

/// Summary returned by `search:rebuild` (TS `RebuildSearchIndexResult`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RebuildSearchIndexResult {
  /// Number of songs indexed.
  pub songs_indexed: u32,
  /// Number of presentations indexed.
  pub presentations_indexed: u32,
  /// Total rebuild duration in milliseconds.
  pub duration_ms: u64,
}

/// NFD, drop U+0300..=U+036F, lowercase, trim.
#[must_use]
pub fn fold_search_text(raw: &str) -> String {
  let folded: String = raw
    .nfd()
    .filter(|c| !('\u{300}'..='\u{36f}').contains(c))
    .collect::<String>()
    .to_lowercase();
  js_trim(&folded).to_string()
}

/// Build a safe FTS5 MATCH expression with NFC normalization and prefix matching per word token.
/// Returns `None` when the query contains no searchable word tokens.
#[must_use]
pub fn build_fts_match_query(raw_query: &str) -> Option<String> {
  let nfc_query: String = raw_query.nfc().collect();
  let trimmed = js_trim(&nfc_query);
  if trimmed.is_empty() {
    return None;
  }
  let tokens: Vec<String> = trimmed
    .split(|c: char| is_js_whitespace(c) || matches!(c, '"' | '(' | ')' | '*' | '^' | ':'))
    .map(|token| {
      let cleaned = token.replace(['"', '*', '^', ':'], "");
      js_trim(&cleaned).to_string()
    })
    .filter(|token| !token.is_empty())
    .collect();
  if tokens.is_empty() {
    return None;
  }
  Some(
    tokens
      .into_iter()
      .map(|token| format!("\"{token}\"*"))
      .collect::<Vec<String>>()
      .join(" "),
  )
}

/// Return up to `limit` song hits whose title or author contains `text`, title-prefix matches first,
/// then alphabetical by title. Blank `text` returns the alphabetical library.
#[must_use]
pub fn search_song_hits(songs: &[SongSummary], text: &str, limit: usize) -> Vec<RemoteSongHit> {
  let needle = fold_search_text(text);
  let mut ranked: Vec<(&SongSummary, u8, String)> = Vec::new();

  for song in songs {
    if song.corrupt == Some(true) {
      continue;
    }
    let title_key = fold_search_text(&song.title);
    if needle.is_empty() {
      ranked.push((song, 0, title_key));
      continue;
    }
    if title_key.starts_with(&needle) {
      ranked.push((song, 0, title_key));
    } else if title_key.contains(&needle)
      || fold_search_text(song.author.as_deref().unwrap_or("")).contains(&needle)
    {
      ranked.push((song, 1, title_key));
    }
  }

  ranked.sort_by(|a, b| a.1.cmp(&b.1).then_with(|| a.2.cmp(&b.2)));
  ranked
    .into_iter()
    .take(limit)
    .map(|(song, _, _)| RemoteSongHit {
      slug: song.slug.clone(),
      title: song.title.clone(),
      author: song
        .author
        .as_deref()
        .filter(|s| !s.is_empty())
        .map(str::to_string),
      key: song
        .key
        .as_deref()
        .filter(|s| !s.is_empty())
        .map(str::to_string),
    })
    .collect()
}

/// One `library_fts` row plus its change stamp (React `IndexedRecord`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexedRecord {
  /// Composite key `"<kind>:<slug>"`.
  pub item_key: String,
  /// Indexed item kind.
  pub kind: SearchItemKind,
  /// Stable item slug.
  pub slug: String,
  /// Item title.
  pub title: String,
  /// Author string (empty when absent).
  pub author: String,
  /// Space-joined tags.
  pub tags: String,
  /// Extracted searchable body text.
  pub body: String,
  /// Change stamp.
  pub stamp: String,
}

/// The song fields React's `extractSongSearchFields` reads.
#[derive(Debug, Clone, Copy)]
pub struct SongSearchInput<'a> {
  /// Stable song slug.
  pub slug: &'a str,
  /// Song title.
  pub title: &'a str,
  /// Optional author.
  pub author: Option<&'a str>,
  /// Tags slice.
  pub tags: &'a [String],
  /// Raw `lyrics.txt` text.
  pub lyrics_raw: &'a str,
  /// Optional max lines per slide.
  pub max_lines_per_slide: Option<u32>,
}

/// `"<kind>:<slug>"` (React `itemKey`).
#[must_use]
pub fn search_item_key(kind: SearchItemKind, slug: &str) -> String {
  let prefix = match kind {
    SearchItemKind::Song => "song",
    SearchItemKind::Presentation => "presentation",
  };
  format!("{prefix}:{slug}")
}

/// Extract clean searchable text fields from a song using the shared lyrics parser.
#[must_use]
pub fn extract_song_search_fields(song: SongSearchInput<'_>, stamp: &str) -> IndexedRecord {
  let parsed = parse_lyrics_text(
    song.lyrics_raw,
    &ParseLyricsOptions {
      max_lines_per_slide: song.max_lines_per_slide,
      section_types: None,
      title_fallback: None,
    },
  );
  let body = parsed
    .sections
    .iter()
    .flat_map(|section| section.slides.iter().map(|slide| slide.lines.join(" ")))
    .collect::<Vec<String>>()
    .join("\n");
  IndexedRecord {
    item_key: search_item_key(SearchItemKind::Song, song.slug),
    kind: SearchItemKind::Song,
    slug: song.slug.to_string(),
    title: song.title.to_string(),
    author: song.author.unwrap_or("").to_string(),
    tags: song.tags.join(" "),
    body,
    stamp: stamp.to_string(),
  }
}

/// Extract searchable title, tags, and slide text from a presentation deck.
#[must_use]
pub fn extract_presentation_search_fields(
  presentation: &Presentation,
  stamp: &str,
) -> IndexedRecord {
  let mut slide_texts: Vec<&str> = Vec::new();
  for section in &presentation.sections {
    for slide in &section.slides {
      for line in &slide.lines {
        if !js_trim(line).is_empty() {
          slide_texts.push(line.as_str());
        }
      }
      if let Some(elements) = &slide.elements {
        for element in elements {
          if element.element_type == LayoutElementType::Text
            && let Some(text) = element.text.as_deref()
            && !text.is_empty()
          {
            slide_texts.push(text);
          }
        }
      }
    }
  }
  IndexedRecord {
    item_key: search_item_key(SearchItemKind::Presentation, &presentation.slug),
    kind: SearchItemKind::Presentation,
    slug: presentation.slug.clone(),
    title: presentation.title.clone(),
    author: String::new(),
    tags: presentation.tags.join(" "),
    body: slide_texts.join("\n"),
    stamp: stamp.to_string(),
  }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
  use super::*;

  fn make_song(
    slug: &str,
    title: &str,
    author: Option<&str>,
    key: Option<&str>,
    corrupt: Option<bool>,
  ) -> SongSummary {
    SongSummary {
      slug: slug.to_string(),
      title: title.to_string(),
      author: author.map(str::to_string),
      key: key.map(str::to_string),
      ccli: None,
      tags: vec![],
      collections: vec![],
      slide_count: 4,
      last_presented_at: None,
      corrupt,
      error_message: None,
    }
  }

  fn library() -> Vec<SongSummary> {
    vec![
      make_song("way-maker", "Way Maker", Some("Sinach"), Some("E"), None),
      make_song(
        "amazing-grace",
        "Amazing Grace",
        Some("John Newton"),
        Some("G"),
        None,
      ),
      make_song("kasih-setia", "Kásih Setia", None, None, None),
      make_song(
        "grace-alone",
        "Grace Alone",
        Some("Dustin Kensrue"),
        None,
        None,
      ),
      make_song("broken", "Broken Song", None, None, Some(true)),
    ]
  }

  #[test]
  fn search_pure_matches_title_or_author() {
    let lib = library();
    let kasih: Vec<String> = search_song_hits(&lib, "kasih", REMOTE_SONG_SEARCH_LIMIT)
      .into_iter()
      .map(|hit| hit.slug)
      .collect();
    assert_eq!(kasih, vec!["kasih-setia"]);

    let newton: Vec<String> = search_song_hits(&lib, "NEWTON", REMOTE_SONG_SEARCH_LIMIT)
      .into_iter()
      .map(|hit| hit.slug)
      .collect();
    assert_eq!(newton, vec!["amazing-grace"]);
  }

  #[test]
  fn search_pure_title_prefix_first() {
    let lib = library();
    let grace: Vec<String> = search_song_hits(&lib, "grace", REMOTE_SONG_SEARCH_LIMIT)
      .into_iter()
      .map(|hit| hit.slug)
      .collect();
    assert_eq!(grace, vec!["grace-alone", "amazing-grace"]);
  }

  #[test]
  fn search_pure_skips_corrupt_and_fields() {
    let lib = library();
    assert_eq!(
      search_song_hits(&lib, "broken", REMOTE_SONG_SEARCH_LIMIT),
      vec![]
    );
    assert_eq!(
      search_song_hits(&lib, "way", REMOTE_SONG_SEARCH_LIMIT),
      vec![RemoteSongHit {
        slug: "way-maker".to_string(),
        title: "Way Maker".to_string(),
        author: Some("Sinach".to_string()),
        key: Some("E".to_string()),
      }]
    );
  }

  #[test]
  fn search_pure_blank_is_alphabetical_with_limit() {
    let lib = library();
    let blank: Vec<String> = search_song_hits(&lib, "  ", 2)
      .into_iter()
      .map(|hit| hit.slug)
      .collect();
    assert_eq!(blank, vec!["amazing-grace", "grace-alone"]);
  }

  #[test]
  fn search_pure_fts_query() {
    assert_eq!(
      build_fts_match_query("kasih"),
      Some("\"kasih\"*".to_string())
    );
    assert_eq!(
      build_fts_match_query("  sweet the sound "),
      Some("\"sweet\"* \"the\"* \"sound\"*".to_string())
    );
    assert_eq!(
      build_fts_match_query("ka\u{301}sih"),
      Some("\"k\u{e1}sih\"*".to_string())
    );
    assert_eq!(
      build_fts_match_query("\"quoted\" (paren) a*b ^c:d"),
      Some("\"quoted\"* \"paren\"* \"a\"* \"b\"* \"c\"* \"d\"*".to_string())
    );
    assert_eq!(
      build_fts_match_query("foo-bar"),
      Some("\"foo-bar\"*".to_string())
    );
    assert_eq!(
      build_fts_match_query("a\"b"),
      Some("\"a\"* \"b\"*".to_string())
    );
    assert_eq!(
      build_fts_match_query("Tuhan:baik"),
      Some("\"Tuhan\"* \"baik\"*".to_string())
    );
    assert_eq!(build_fts_match_query("***"), None);
    assert_eq!(build_fts_match_query(""), None);
    assert_eq!(build_fts_match_query("   "), None);
    assert_eq!(build_fts_match_query("\""), None);
  }

  #[test]
  fn search_pure_fold() {
    assert_eq!(fold_search_text("  Kásih Setia "), "kasih setia");
    assert_eq!(fold_search_text("ÉCOLE"), "ecole");
    assert_eq!(fold_search_text("Straße"), "straße");
  }

  #[test]
  fn search_pure_types_json() {
    assert_eq!(
      serde_json::to_string(&SearchItemKind::Presentation).unwrap(),
      "\"presentation\""
    );
    let result = RebuildSearchIndexResult {
      songs_indexed: 1,
      presentations_indexed: 2,
      duration_ms: 3,
    };
    let val = serde_json::to_value(&result).unwrap();
    let obj = val.as_object().unwrap();
    assert_eq!(obj.get("songsIndexed").unwrap(), 1);
    assert_eq!(obj.get("presentationsIndexed").unwrap(), 2);
    assert_eq!(obj.get("durationMs").unwrap(), 3);
  }

  fn make_element(
    id: &str,
    element_type: LayoutElementType,
    text: &str,
  ) -> crate::types::LayoutElement {
    crate::types::LayoutElement {
      id: id.to_string(),
      element_type,
      x: 0.0,
      y: 0.0,
      w: 1.0,
      h: 1.0,
      z: 0.0,
      rotation: None,
      opacity: None,
      fill: None,
      stroke: None,
      shadow: None,
      radius: None,
      src: None,
      is_background: None,
      locked: None,
      hidden: None,
      style: crate::types::TextStyle::default(),
      text: Some(text.to_string()),
    }
  }

  #[test]
  fn search_record_song_strips_markup() {
    let tags = vec!["A".to_string(), "B c".to_string()];
    let lyrics_raw = [
      "[Bridge]",
      "@note: Whisper softly here",
      "@dwell: 4500",
      "\\[LiteralAtSign]",
      "Through [G]many dangers [D]toils and snares",
      "Line three",
      "Line four",
    ]
    .join("\n");
    let record = extract_song_search_fields(
      SongSearchInput {
        slug: "clean-lyrics-test",
        title: "Clean Lyrics Test",
        author: None,
        tags: &tags,
        lyrics_raw: &lyrics_raw,
        max_lines_per_slide: Some(2),
      },
      "st",
    );
    assert_eq!(record.item_key, "song:clean-lyrics-test");
    assert_eq!(record.kind, SearchItemKind::Song);
    assert_eq!(record.slug, "clean-lyrics-test");
    assert_eq!(record.title, "Clean Lyrics Test");
    assert_eq!(record.author, "");
    assert_eq!(record.tags, "A B c");
    assert_eq!(
      record.body,
      "\\[LiteralAtSign] Through many dangers toils and snares\nLine three Line four"
    );
    assert_eq!(record.stamp, "st");
  }

  #[test]
  fn search_record_song_one_line_slides() {
    let tags: Vec<String> = vec![];
    let record = extract_song_search_fields(
      SongSearchInput {
        slug: "x",
        title: "X",
        author: Some("Ann"),
        tags: &tags,
        lyrics_raw: "Title: X\n\n[Verse 1]\nOne\nTwo\n\n[Chorus]\nThree",
        max_lines_per_slide: Some(1),
      },
      "",
    );
    assert_eq!(record.author, "Ann");
    assert_eq!(record.tags, "");
    assert_eq!(record.body, "One\nTwo\nThree");
  }

  #[test]
  fn search_record_presentation() {
    let presentation = Presentation {
      schema_version: 1,
      slug: "sermon-notes".to_string(),
      title: "Sermon Notes".to_string(),
      tags: vec!["T1".to_string(), "T2".to_string()],
      collections: vec![],
      default_template: None,
      sections: vec![crate::content::Section {
        id: "sec-1".to_string(),
        label: "Section 1".to_string(),
        section_type: "content".to_string(),
        slides: vec![
          crate::content::Slide {
            id: "s1".to_string(),
            lines: vec!["Perseverance".to_string(), "  ".to_string(), "".to_string()],
            elements: Some(vec![
              make_element("t1", LayoutElementType::Text, "Perseverance"),
              make_element("t2", LayoutElementType::Content, "ignored"),
              make_element("t3", LayoutElementType::Text, ""),
            ]),
            ..crate::content::Slide::default()
          },
          crate::content::Slide {
            id: "s2".to_string(),
            lines: vec!["Second".to_string()],
            elements: None,
            ..crate::content::Slide::default()
          },
        ],
      }],
      created_at: String::new(),
      updated_at: String::new(),
      last_presented_at: None,
    };
    let record = extract_presentation_search_fields(&presentation, "9:9");
    assert_eq!(record.item_key, "presentation:sermon-notes");
    assert_eq!(record.kind, SearchItemKind::Presentation);
    assert_eq!(record.slug, "sermon-notes");
    assert_eq!(record.title, "Sermon Notes");
    assert_eq!(record.author, "");
    assert_eq!(record.tags, "T1 T2");
    assert_eq!(record.body, "Perseverance\nPerseverance\nSecond");
    assert_eq!(record.stamp, "9:9");
  }

  #[test]
  fn js_text_fts_bom() {
    assert_eq!(
      build_fts_match_query("\u{feff}grace"),
      Some("\"grace\"*".to_string())
    );
    assert_eq!(
      build_fts_match_query("grace\u{feff}amazing"),
      Some("\"grace\"* \"amazing\"*".to_string())
    );
    assert_eq!(build_fts_match_query("\u{feff}"), None);
    assert_eq!(build_fts_match_query(" \u{feff} "), None);
    assert_eq!(
      build_fts_match_query("a\u{85}b"),
      Some("\"a\u{85}b\"*".to_string())
    );
    assert_eq!(
      build_fts_match_query("\u{85}"),
      Some("\"\u{85}\"*".to_string())
    );
    assert_eq!(
      build_fts_match_query("grace\u{3000}amazing"),
      Some("\"grace\"* \"amazing\"*".to_string())
    );
    assert_eq!(fold_search_text("\u{feff}Grâce\u{feff}"), "grace");
  }

  #[test]
  fn trim230_search_skips_blank_lines_like_js() {
    let deck: Presentation = serde_json::from_value(serde_json::json!({
      "schemaVersion": 1, "slug": "d", "title": "D", "tags": [], "collections": [], "createdAt": "", "updatedAt": "",
      "sections": [{"id": "s", "type": "verse", "label": "V",
        "slides": [{"id": "a", "lines": ["\u{feff}", "\u{85}", "x"]}]}]
    }))
    .unwrap();
    assert_eq!(
      extract_presentation_search_fields(&deck, "1:1").body,
      "\u{85}\nx"
    );
  }
}
