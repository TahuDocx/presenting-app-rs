//! presenting_core::lyrics -- Pure lyrics helpers ported from presenting-app `shared/lyrics.ts`.
//! Layer: core  Rank: 0  (pure; zero fs, db, or ui deps)
//! Invariant: same output as presenting-app for every input.

use crate::content::{DeckItem, DeckItemKind, Section, Slide, Song};
use crate::js_text::{js_trim, js_trim_start};
use crate::settings::SongEmptySlideMode;
use crate::slug::slugify_ascii;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::LazyLock;
use unicode_normalization::UnicodeNormalization;

/// ChordPro chord marker: `[G]`, `[D7sus4]`, `[C/E]`, `[N.C.]` (React `CHORD_MARKER_RE`).
static CHORD_MARKER_RE: LazyLock<Option<Regex>> = LazyLock::new(|| {
  Regex::new(r"\[([A-G][#b]?(?:(?:maj|min|m|dim|aug|sus|add|no|M)[0-9]*|[0-9]+|b[0-9]+|#[0-9]+)*(?:/[A-G][#b]?)?|N\.C\.)\]").ok()
});

/// Two or more whitespace characters in a row.
static MULTI_SPACE_RE: LazyLock<Option<Regex>> =
  LazyLock::new(|| Regex::new(r"[\s\x{feff}&&[^\x{85}]]{2,}").ok());

/// Section type id and label pattern, in React's order (first match wins).
/// `(?-u:\b)` and `[0-9]` keep JS's ASCII-only `\b` and `\d`.
const SECTION_TYPE_PATTERNS: [(&str, &str); 7] = [
  (
    "pre-chorus",
    r"^(?:pre[\s\x{feff}\-&&[^\x{85}]]?chorus|pre[\s\x{feff}\-&&[^\x{85}]]?ch|pre[\s\x{feff}\-&&[^\x{85}]]?reff?|pra[\s\x{feff}\-&&[^\x{85}]]?reff?|pra[\s\x{feff}\-&&[^\x{85}]]?korus|pre[\s\x{feff}\-&&[^\x{85}]]?korus|lift)(?:(?-u:\b)|[0-9])",
  ),
  (
    "verse",
    r"^(?:(?:verse|bait|stanza|ayat|kuplet)(?-u:\b)|v(?:[0-9]|(?-u:\b)))",
  ),
  (
    "chorus",
    r"^(?:(?:chorus|refrein|refrain|reff?|korus|koor)(?-u:\b)|ch(?:[0-9]|(?-u:\b)))",
  ),
  (
    "bridge",
    r"^(?:(?:bridge|jembatan)(?-u:\b)|br(?:[0-9]|(?-u:\b)))",
  ),
  (
    "intro",
    r"^(?:intro|introduction|pembukaan|awal|prelude)(?-u:\b)",
  ),
  (
    "outro",
    r"^(?:outro|ending|penutup|akhir|coda|postlude)(?-u:\b)",
  ),
  ("tag", r"^(?:tag|vamp|hook|ulangan)(?-u:\b)"),
];

/// Compiled `SECTION_TYPE_PATTERNS`.
static SECTION_TYPE_RULES: LazyLock<Vec<(&'static str, Regex)>> = LazyLock::new(|| {
  SECTION_TYPE_PATTERNS
    .iter()
    .filter_map(|(id, pattern)| Regex::new(pattern).ok().map(|re| (*id, re)))
    .collect()
});

/// Whitespace runs inside a label.
static WHITESPACE_RE: LazyLock<Option<Regex>> =
  LazyLock::new(|| Regex::new(r"[\s\x{feff}&&[^\x{85}]]+").ok());

/// Remove inline chord markers, collapse runs of 2+ whitespace to one space, and trim.
#[must_use]
pub fn strip_inline_chords(line: &str) -> String {
  let (Some(chord), Some(space)) = (CHORD_MARKER_RE.as_ref(), MULTI_SPACE_RE.as_ref()) else {
    return js_trim(line).to_string();
  };
  let no_chords = chord.replace_all(line, "");
  js_trim(&space.replace_all(&no_chords, " ")).to_string()
}

/// Built-in section type id for a label (English or Indonesian), or `"other"`.
#[must_use]
pub fn infer_section_type_from_label(label: &str) -> &'static str {
  let stripped = label
    .nfkd()
    .filter(|c| !('\u{300}'..='\u{36f}').contains(c))
    .collect::<String>();
  let mut normalized = js_trim(&stripped).to_lowercase();

  // Collapse multiple whitespace runs to single space
  if let Some(re) = &*WHITESPACE_RE {
    normalized = re.replace_all(&normalized, " ").to_string();
  }

  if normalized.is_empty() {
    return "other";
  }

  for (id, re) in &*SECTION_TYPE_RULES {
    if re.is_match(&normalized) {
      return id;
    }
  }
  "other"
}

/// Song metadata used for the copyright line (all parts optional).
#[derive(Debug, Clone, Copy, Default)]
pub struct DeckMeta<'a> {
  /// Copyright text.
  pub copyright: Option<&'a str>,
  /// Author, used when there is no copyright text.
  pub author: Option<&'a str>,
  /// CCLI song number.
  pub ccli: Option<&'a str>,
}

/// `copyright` (else `author`), then `CCLI #<ccli>` unless the copyright text already contains the
/// ccli number; parts joined with `" \u{b7} "`. Every input is trimmed; blank counts as missing.
/// `None` when there is nothing to show.
#[must_use]
pub fn format_deck_copyright(meta: &DeckMeta<'_>) -> Option<String> {
  let copyright = meta.copyright.map(js_trim).filter(|t| !t.is_empty());
  let author = meta.author.map(js_trim).filter(|t| !t.is_empty());
  let ccli = meta.ccli.map(js_trim).filter(|t| !t.is_empty());
  let mut parts: Vec<String> = Vec::new();

  if let Some(text) = copyright {
    parts.push(text.to_string());
  } else if let Some(name) = author {
    parts.push(name.to_string());
  }

  if let Some(number) = ccli
    && !copyright.is_some_and(|text| text.contains(number))
  {
    parts.push(format!("CCLI #{number}"));
  }

  if parts.is_empty() {
    None
  } else {
    Some(parts.join(" \u{b7} "))
  }
}

/// `"<label trimmed>#<index + 1>"`, e.g. `"Verse 1#1"`.
#[must_use]
pub fn slide_background_key(section_label: &str, slide_index_in_section: usize) -> String {
  format!("{}#{}", js_trim(section_label), slide_index_in_section + 1)
}

/// Options for `parse_lyrics_text` (React `ParseLyricsOptions`).
#[derive(Debug, Clone, Copy, Default)]
pub struct ParseLyricsOptions<'a> {
  /// Split a chunk into slides of at most this many lines (`None` or `0`: no split).
  pub max_lines_per_slide: Option<u32>,
  /// Explicit section type per label; wins over inference when non-blank.
  pub section_types: Option<&'a BTreeMap<String, String>>,
  /// Title used when the text has no `Title:` header.
  pub title_fallback: Option<&'a str>,
}

/// Result of `parse_lyrics_text` (React `ParsedLyrics`); JSON key order is the field order.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ParsedLyrics {
  /// Resolved title.
  pub title: String,
  /// `Author:` header.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub author: Option<String>,
  /// `Key:` header.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub key: Option<String>,
  /// `CCLI:` header.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub ccli: Option<String>,
  /// `Copyright:` header.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub copyright: Option<String>,
  /// Parsed sections.
  pub sections: Vec<Section>,
}

/// Parse canonical `lyrics.txt` text into metadata and section/slide blocks.
#[must_use]
pub fn parse_lyrics_text(raw_text: &str, options: &ParseLyricsOptions<'_>) -> ParsedLyrics {
  let normalized = raw_text.replace("\r\n", "\n").replace('\r', "\n");
  let lines: Vec<&str> = normalized.split('\n').collect();

  let mut title: Option<String> = None;
  let mut author: Option<String> = None;
  let mut key: Option<String> = None;
  let mut ccli: Option<String> = None;
  let mut copyright: Option<String> = None;

  let mut line_index = 0;
  while line_index < lines.len() && js_trim(lines.get(line_index).copied().unwrap_or("")).is_empty()
  {
    line_index += 1;
  }

  while let Some(&raw) = lines.get(line_index) {
    let trimmed = js_trim(raw);
    if trimmed.is_empty() || is_section_line(trimmed) {
      break;
    }
    let Some(caps) = METADATA_HEADER_RE
      .as_ref()
      .and_then(|re| re.captures(trimmed))
    else {
      break;
    };
    let name = first_group(&caps).to_lowercase();
    let value = js_trim(second_group(&caps));
    if !value.is_empty() {
      let value = value.to_string();
      match name.as_str() {
        "title" => title = Some(value),
        "author" => author = Some(value),
        "key" => key = Some(value),
        "ccli" => ccli = Some(value),
        "copyright" => copyright = Some(value),
        _ => {}
      }
    }
    line_index += 1;
  }

  let mut sections: Vec<Section> = Vec::new();
  let mut active: Option<usize> = None;
  let mut pending: Vec<&str> = Vec::new();

  for &raw_line in lines.iter().skip(line_index) {
    let trimmed = js_trim(raw_line);
    if let Some(caps) = SECTION_HEADER_RE
      .as_ref()
      .and_then(|re| re.captures(trimmed))
      && !has_chord_marker(trimmed)
    {
      flush_active_chunk(&mut pending, &mut sections, &mut active, options);
      let label_text = js_trim(first_group(&caps));
      let label = if label_text.is_empty() {
        format!("Section {}", sections.len() + 1)
      } else {
        label_text.to_string()
      };
      active = Some(ensure_section(&mut sections, &label, options));
      continue;
    }

    if trimmed.is_empty() {
      flush_active_chunk(&mut pending, &mut sections, &mut active, options);
      continue;
    }

    pending.push(raw_line);
  }
  flush_active_chunk(&mut pending, &mut sections, &mut active, options);

  let first_lyric = sections
    .iter()
    .flat_map(|s| s.slides.iter())
    .flat_map(|slide| slide.lines.iter())
    .next()
    .cloned();
  let fallback = options
    .title_fallback
    .map(js_trim)
    .filter(|t| !t.is_empty())
    .map(str::to_string);
  let resolved_title = title
    .or(fallback)
    .or(first_lyric)
    .unwrap_or_else(|| "Untitled Song".to_string());

  ParsedLyrics {
    title: resolved_title,
    author,
    key,
    ccli,
    copyright,
    sections,
  }
}

/// Input of `serialize_lyrics` (React `SerializeLyricsInput`).
#[derive(Debug, Clone, Copy)]
pub struct SerializeLyricsInput<'a> {
  /// `Title:` header text.
  pub title: Option<&'a str>,
  /// `Author:` header text.
  pub author: Option<&'a str>,
  /// `Key:` header text.
  pub key: Option<&'a str>,
  /// `CCLI:` header text.
  pub ccli: Option<&'a str>,
  /// `Copyright:` header text.
  pub copyright: Option<&'a str>,
  /// Sections to write; ids starting with `sec-blank-` are skipped.
  pub sections: &'a [Section],
}

/// Write structured song data back to canonical `lyrics.txt` text.
#[must_use]
pub fn serialize_lyrics(input: &SerializeLyricsInput<'_>) -> String {
  let mut header_lines: Vec<String> = Vec::new();
  let headers = [
    ("Title", input.title),
    ("Author", input.author),
    ("Key", input.key),
    ("CCLI", input.ccli),
    ("Copyright", input.copyright),
  ];
  for (name, value) in headers {
    if let Some(text) = value.map(js_trim).filter(|t| !t.is_empty()) {
      header_lines.push(format!("{name}: {text}"));
    }
  }

  let mut section_blocks: Vec<String> = Vec::new();
  for section in input.sections {
    if section.id.starts_with("sec-blank-") {
      continue;
    }
    let mut slide_blocks: Vec<String> = Vec::new();
    for slide in &section.slides {
      let mut slide_lines: Vec<String> = Vec::new();
      if let Some(notes) = &slide.notes {
        for note_line in notes.replace("\r\n", "\n").replace('\r', "\n").split('\n') {
          let trimmed_note = js_trim(note_line);
          if !trimmed_note.is_empty() {
            slide_lines.push(format!("@note: {trimmed_note}"));
          }
        }
      }
      if let Some(dwell) = slide.dwell_ms.filter(|n| *n > 0) {
        slide_lines.push(format!("@dwell: {dwell}"));
      }
      for line in &slide.lines {
        let trimmed_start = js_trim_start(line);
        if trimmed_start.starts_with('@') || trimmed_start.starts_with("\\@") {
          slide_lines.push(format!("\\{trimmed_start}"));
        } else {
          slide_lines.push(line.clone());
        }
      }
      if !slide_lines.is_empty() {
        slide_blocks.push(slide_lines.join("\n"));
      }
    }
    let header = format!("[{}]", js_trim(&section.label));
    section_blocks.push(if slide_blocks.is_empty() {
      header
    } else {
      format!("{header}\n{}", slide_blocks.join("\n\n"))
    });
  }

  let mut out_parts: Vec<String> = Vec::new();
  if !header_lines.is_empty() {
    out_parts.push(header_lines.join("\n"));
  }
  if !section_blocks.is_empty() {
    out_parts.push(section_blocks.join("\n\n"));
  }

  if out_parts.is_empty() {
    String::new()
  } else {
    format!("{}\n", out_parts.join("\n\n"))
  }
}

/// Text of capture group 1, or `""`.
fn first_group<'h>(caps: &regex::Captures<'h>) -> &'h str {
  caps.get(1).map_or("", |m| m.as_str())
}

/// Text of capture group 2, or `""`.
fn second_group<'h>(caps: &regex::Captures<'h>) -> &'h str {
  caps.get(2).map_or("", |m| m.as_str())
}

/// True when the trimmed line contains a chord marker anywhere.
fn has_chord_marker(trimmed: &str) -> bool {
  CHORD_MARKER_RE
    .as_ref()
    .is_some_and(|re| re.is_match(trimmed))
}

/// A section header line: matches `[label]` and contains no chord marker.
fn is_section_line(trimmed: &str) -> bool {
  SECTION_HEADER_RE
    .as_ref()
    .is_some_and(|re| re.is_match(trimmed))
    && !has_chord_marker(trimmed)
}

/// Append a section for `label` and return its index. Explicit type wins when non-blank.
fn ensure_section(
  sections: &mut Vec<Section>,
  label: &str,
  options: &ParseLyricsOptions<'_>,
) -> usize {
  let section_index = sections.len() + 1;
  let section_id = format!("sec-{}-{}", section_index, slugify_ascii(label));
  let explicit_type = options
    .section_types
    .and_then(|types| types.get(label))
    .map(|t| js_trim(t))
    .filter(|t| !t.is_empty());
  let section_type = match explicit_type {
    Some(explicit) => explicit.to_string(),
    None => infer_section_type_from_label(label).to_string(),
  };
  sections.push(Section {
    id: section_id,
    label: label.to_string(),
    section_type,
    slides: Vec::new(),
  });
  sections.len() - 1
}

/// Flush the pending chunk into the active section, creating `Verse 1` when none is active.
fn flush_active_chunk(
  pending: &mut Vec<&str>,
  sections: &mut Vec<Section>,
  active: &mut Option<usize>,
  options: &ParseLyricsOptions<'_>,
) {
  if pending.is_empty() {
    return;
  }
  let index = match *active {
    Some(index) => index,
    None => {
      let index = ensure_section(sections, "Verse 1", options);
      *active = Some(index);
      index
    }
  };
  if let Some(section) = sections.get_mut(index) {
    let section_id = section.id.clone();
    flush_slide_chunk(
      pending.as_slice(),
      &section_id,
      &mut section.slides,
      options.max_lines_per_slide,
    );
  }
  pending.clear();
}

/// Turn one chunk of raw lines into slides: notes and dwell directives, escapes, chord stripping,
/// and splitting into slides of at most `max_lines_per_slide` lines.
fn flush_slide_chunk(
  chunk_raw_lines: &[&str],
  section_id: &str,
  target_slides: &mut Vec<Slide>,
  max_lines_per_slide: Option<u32>,
) {
  if chunk_raw_lines.is_empty() {
    return;
  }

  let mut audience_lines: Vec<String> = Vec::new();
  let mut note_lines: Vec<String> = Vec::new();
  let mut dwell_ms: Option<u64> = None;

  for &raw_line in chunk_raw_lines {
    let trimmed = js_trim(raw_line);
    if let Some(caps) = NOTE_DIRECTIVE_RE
      .as_ref()
      .and_then(|re| re.captures(trimmed))
    {
      let note_text = js_trim(first_group(&caps));
      if !note_text.is_empty() {
        note_lines.push(note_text.to_string());
      }
      continue;
    }

    if let Some(caps) = DWELL_DIRECTIVE_RE
      .as_ref()
      .and_then(|re| re.captures(trimmed))
    {
      if let Some(value) = first_group(&caps).parse::<u64>().ok().filter(|v| *v > 0) {
        dwell_ms = Some(value);
      }
      continue;
    }

    let unescaped = trimmed
      .strip_prefix('\\')
      .filter(|rest| rest.starts_with('@'))
      .unwrap_or(raw_line);
    let stripped = strip_inline_chords(unescaped);
    if !stripped.is_empty() {
      audience_lines.push(stripped);
    }
  }

  if audience_lines.is_empty() {
    return;
  }

  let chunk_size = match max_lines_per_slide {
    Some(n) if n >= 1 => n as usize,
    _ => audience_lines.len(),
  };
  let joined_notes = if note_lines.is_empty() {
    None
  } else {
    Some(note_lines.join("\n"))
  };

  for (offset, slice) in audience_lines.chunks(chunk_size).enumerate() {
    let slide_index = target_slides.len() + 1;
    let is_first = offset == 0;
    target_slides.push(Slide {
      id: format!("{section_id}-s{slide_index}"),
      lines: slice.to_vec(),
      notes: if is_first { joined_notes.clone() } else { None },
      dwell_ms: if is_first { dwell_ms } else { None },
      ..Slide::default()
    });
  }
}

/// Header line regex: `Title:`, `Author:`, `Key:`, `CCLI:`, `Copyright:` (case-insensitive).
static METADATA_HEADER_RE: LazyLock<Option<Regex>> = LazyLock::new(|| {
  Regex::new(
    r"(?i)^(Title|Author|Key|CCLI|Copyright)[\s\x{feff}&&[^\x{85}]]*:[\s\x{feff}&&[^\x{85}]]*(.*)$",
  )
  .ok()
});

/// Section header regex: `[label]`.
static SECTION_HEADER_RE: LazyLock<Option<Regex>> =
  LazyLock::new(|| Regex::new(r"^\[([^\]]+)\]$").ok());

/// `@note: text` directive.
static NOTE_DIRECTIVE_RE: LazyLock<Option<Regex>> = LazyLock::new(|| {
  Regex::new(r"(?i)^@note[\s\x{feff}&&[^\x{85}]]*:[\s\x{feff}&&[^\x{85}]]*(.*)$").ok()
});

/// `@dwell: <digits>` directive; `[0-9]` keeps JS's ASCII-only `\d`.
static DWELL_DIRECTIVE_RE: LazyLock<Option<Regex>> = LazyLock::new(|| {
  Regex::new(r"(?i)^@dwell[\s\x{feff}&&[^\x{85}]]*:[\s\x{feff}&&[^\x{85}]]*([0-9]+)$").ok()
});

/// Options of `song_to_deck_item` (React `SongToDeckOptions`).
#[derive(Debug, Clone, Copy, Default)]
pub struct SongToDeckOptions {
  /// Where to put a blank slide; `None` means `SongEmptySlideMode::None`.
  pub empty_slide: Option<SongEmptySlideMode>,
}

/// Turn a stored song into a render-ready deck, with optional blank slides and slide backgrounds.
#[must_use]
pub fn song_to_deck_item(song: &Song, options: &SongToDeckOptions) -> DeckItem {
  let empty_mode = options.empty_slide.unwrap_or(SongEmptySlideMode::None);
  let include_start = matches!(
    empty_mode,
    SongEmptySlideMode::Start | SongEmptySlideMode::Both
  );
  let include_end = matches!(
    empty_mode,
    SongEmptySlideMode::End | SongEmptySlideMode::Both
  );

  let mut sections: Vec<Section> = song.sections.clone();
  if let Some(slide_bgs) = &song.slide_backgrounds {
    for section in &mut sections {
      for (slide_idx, slide) in section.slides.iter_mut().enumerate() {
        let key = slide_background_key(&section.label, slide_idx);
        if let Some(bg) = slide_bgs.get(&key) {
          slide.background = Some(bg.clone());
        }
      }
    }
  }
  if include_start {
    sections.insert(0, blank_section(&song.slug, "start"));
  }
  if include_end {
    sections.push(blank_section(&song.slug, "end"));
  }

  let arrangement = song.arrangement.as_ref().map(|list| {
    let mut out = list.clone();
    if include_start {
      out.insert(0, "Blank".to_string());
    }
    if include_end {
      out.push("Blank".to_string());
    }
    out
  });

  DeckItem {
    id: song.slug.clone(),
    kind: DeckItemKind::Song,
    title: song.title.clone(),
    author: song.author.clone().filter(|t| !t.is_empty()),
    key: song.key.clone().filter(|t| !t.is_empty()),
    ccli: song.ccli.clone().filter(|t| !t.is_empty()),
    copyright: song.copyright.clone().filter(|t| !t.is_empty()),
    sections,
    arrangement,
  }
}

/// Private helper: a blank section for `edge` (`"start"` or `"end"`).
fn blank_section(slug: &str, edge: &str) -> Section {
  Section {
    id: format!("sec-blank-{edge}-{slug}"),
    label: "Blank".to_string(),
    section_type: "other".to_string(),
    slides: vec![Slide {
      id: format!("{slug}-blank-{edge}"),
      lines: Vec::new(),
      ..Slide::default()
    }],
  }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
  use super::*;
  use serde_json::json;

  #[test]
  fn jsws_lyrics_labels_and_chords() {
    assert_eq!(infer_section_type_from_label("pre\u{85}chorus"), "other");
    assert_eq!(
      infer_section_type_from_label("pre\u{feff}chorus"),
      "pre-chorus"
    );
    assert_eq!(infer_section_type_from_label("pre-chorus"), "pre-chorus");
    assert_eq!(infer_section_type_from_label("pre chorus"), "pre-chorus");
    assert_eq!(strip_inline_chords("a\u{85}\u{85}b"), "a\u{85}\u{85}b");
    assert_eq!(strip_inline_chords("a\u{feff}\u{feff}b"), "a b");
    assert_eq!(strip_inline_chords("a \u{85}b"), "a \u{85}b");
    assert_eq!(strip_inline_chords("a \u{feff}b"), "a b");
  }

  #[test]
  fn jsws_lyrics_headers_and_directives() {
    let none = ParseLyricsOptions::default();
    let title = |head: &str| parse_lyrics_text(&format!("{head}\n\n[V]\nHello"), &none).title;
    assert_eq!(title("Title\u{85}: A"), "Title\u{85}: A");
    assert_eq!(title("Title\u{feff}: A"), "A");
    assert_eq!(title("Title:\u{85}A"), "\u{85}A");
    assert_eq!(title("Title:\u{feff}A"), "A");
    let first = |line: &str| {
      parse_lyrics_text(&format!("Title: T\n\n[V]\n{line}\nHello"), &none).sections[0].slides[0]
        .clone()
    };
    assert_eq!(first("@note:\u{85}n").notes, Some("\u{85}n".to_string()));
    assert_eq!(first("@note:\u{feff}n").notes, Some("n".to_string()));
    assert_eq!(first("@note\u{feff}: n").notes, Some("n".to_string()));
    let slide = first("@dwell:\u{85}5");
    assert_eq!(
      slide.lines,
      vec!["@dwell:\u{85}5".to_string(), "Hello".to_string()]
    );
    assert!(slide.dwell_ms.is_none());
    let slide = first("@dwell:\u{feff}5");
    assert_eq!(slide.lines, vec!["Hello".to_string()]);
    assert_eq!(
      serde_json::to_value(slide.dwell_ms).unwrap().as_f64(),
      Some(5.0)
    );
  }

  #[test]
  fn strip_removes_chords_in_a_line() {
    assert_eq!(
      strip_inline_chords("[G]Amazing [C/E]grace how [D7sus4]sweet the [Em7]sound"),
      "Amazing grace how sweet the sound"
    );
    assert_eq!(strip_inline_chords("q[G]r"), "qr");
    assert_eq!(strip_inline_chords("[Cadd9] a"), "a");
  }

  #[test]
  fn strip_line_of_only_chords_is_empty() {
    assert_eq!(strip_inline_chords("[G]  [D/F#]  [N.C.]"), "");
    assert_eq!(strip_inline_chords("[Dmaj7] [F#m]"), "");
  }

  #[test]
  fn strip_keeps_non_chord_brackets() {
    assert_eq!(
      strip_inline_chords("Sing [all together] in [Am7]harmony"),
      "Sing [all together] in harmony"
    );
    assert_eq!(
      strip_inline_chords("Text [Verse] text"),
      "Text [Verse] text"
    );
    assert_eq!(strip_inline_chords("[H]b"), "[H]b");
    assert_eq!(strip_inline_chords("[g]c"), "[g]c");
    assert_eq!(strip_inline_chords("[X]h"), "[X]h");
    assert_eq!(strip_inline_chords("[]i"), "[]i");
    assert_eq!(strip_inline_chords("[Bbb]m"), "[Bbb]m");
    assert_eq!(strip_inline_chords("[N.C]p"), "[N.C]p");
  }

  #[test]
  fn strip_handles_extended_chords() {
    assert_eq!(strip_inline_chords("[Gm7b5]x"), "x");
    assert_eq!(strip_inline_chords("[Bb/D]y"), "y");
    assert_eq!(strip_inline_chords("[C#/E]n"), "n");
    assert_eq!(strip_inline_chords("[Asus4add9]o"), "o");
    assert_eq!(strip_inline_chords("[Gno3]j"), "j");
    assert_eq!(strip_inline_chords("[CM7]l"), "l");
    assert_eq!(strip_inline_chords("[Emin]k"), "k");
  }

  #[test]
  fn strip_collapses_whitespace_runs_only() {
    assert_eq!(strip_inline_chords("  a   b  "), "a b");
    assert_eq!(strip_inline_chords("a\t\tb"), "a b");
    assert_eq!(strip_inline_chords("a\tb"), "a\tb");
  }

  #[test]
  fn infer_english_labels() {
    assert_eq!(infer_section_type_from_label("Verse"), "verse");
    assert_eq!(infer_section_type_from_label("verse 2"), "verse");
    assert_eq!(infer_section_type_from_label("V1"), "verse");
    assert_eq!(infer_section_type_from_label("v"), "verse");
    assert_eq!(infer_section_type_from_label("v.2"), "verse");
    assert_eq!(infer_section_type_from_label("Chorus"), "chorus");
    assert_eq!(infer_section_type_from_label("CH2"), "chorus");
    assert_eq!(infer_section_type_from_label("ch"), "chorus");
    assert_eq!(infer_section_type_from_label("Bridge"), "bridge");
    assert_eq!(infer_section_type_from_label("Br"), "bridge");
    assert_eq!(infer_section_type_from_label("Intro"), "intro");
    assert_eq!(infer_section_type_from_label("Outro"), "outro");
    assert_eq!(infer_section_type_from_label("Ending"), "outro");
    assert_eq!(infer_section_type_from_label("Coda"), "outro");
    assert_eq!(infer_section_type_from_label("Postlude"), "outro");
    assert_eq!(infer_section_type_from_label("Tag"), "tag");
    assert_eq!(infer_section_type_from_label("Vamp"), "tag");
    assert_eq!(infer_section_type_from_label("Hook"), "tag");
  }

  #[test]
  fn infer_indonesian_labels() {
    assert_eq!(infer_section_type_from_label("Bait 1"), "verse");
    assert_eq!(infer_section_type_from_label("Ayat 3"), "verse");
    assert_eq!(infer_section_type_from_label("Stanza"), "verse");
    assert_eq!(infer_section_type_from_label("Reff"), "chorus");
    assert_eq!(infer_section_type_from_label("Reff A"), "chorus");
    assert_eq!(infer_section_type_from_label("Refrein"), "chorus");
    assert_eq!(infer_section_type_from_label("Korus 2"), "chorus");
    assert_eq!(infer_section_type_from_label("KOOR"), "chorus");
    assert_eq!(infer_section_type_from_label("Jembatan"), "bridge");
    assert_eq!(infer_section_type_from_label("Pembukaan"), "intro");
    assert_eq!(infer_section_type_from_label("Akhir"), "outro");
    assert_eq!(infer_section_type_from_label("Ulangan"), "tag");
  }

  #[test]
  fn infer_pre_chorus_before_chorus() {
    assert_eq!(infer_section_type_from_label("Pre-Chorus"), "pre-chorus");
    assert_eq!(infer_section_type_from_label("PreChorus"), "pre-chorus");
    assert_eq!(infer_section_type_from_label("pre chorus"), "pre-chorus");
    assert_eq!(infer_section_type_from_label("Pre  Chorus"), "pre-chorus");
    assert_eq!(infer_section_type_from_label("Pra-Reff"), "pre-chorus");
    assert_eq!(infer_section_type_from_label("Prareff"), "pre-chorus");
    assert_eq!(infer_section_type_from_label("Pre-ch1"), "pre-chorus");
    assert_eq!(infer_section_type_from_label("Lift"), "pre-chorus");
    assert_eq!(infer_section_type_from_label("Lift2"), "pre-chorus");
  }

  #[test]
  fn infer_unknown_is_other() {
    assert_eq!(infer_section_type_from_label("Interlude"), "other");
    assert_eq!(infer_section_type_from_label(""), "other");
    assert_eq!(infer_section_type_from_label("  "), "other");
    assert_eq!(infer_section_type_from_label("verses"), "other");
    assert_eq!(infer_section_type_from_label("chorusline"), "other");
    assert_eq!(infer_section_type_from_label("brx"), "other");
    assert_eq!(infer_section_type_from_label("Ñ"), "other");
    assert_eq!(infer_section_type_from_label("chorus_2"), "other");
    assert_eq!(infer_section_type_from_label("Verseé"), "other");
  }

  #[test]
  fn infer_folds_accents_and_unicode() {
    assert_eq!(infer_section_type_from_label("Vérse"), "verse");
    assert_eq!(infer_section_type_from_label("Chorus\u{a0}2"), "chorus");
    assert_eq!(infer_section_type_from_label("verseø"), "verse");
    assert_eq!(infer_section_type_from_label("v\u{663}"), "verse");
    assert_eq!(infer_section_type_from_label("verse-2"), "verse");
    assert_eq!(infer_section_type_from_label("Reff:"), "chorus");
    assert_eq!(infer_section_type_from_label("BRIDGE 2"), "bridge");
  }

  fn meta<'a>(c: Option<&'a str>, a: Option<&'a str>, k: Option<&'a str>) -> DeckMeta<'a> {
    DeckMeta {
      copyright: c,
      author: a,
      ccli: k,
    }
  }

  #[test]
  fn deck_copyright_joins_parts() {
    assert_eq!(
      format_deck_copyright(&meta(Some("Public Domain"), None, Some("22025"))),
      Some("Public Domain · CCLI #22025".to_string())
    );
    assert_eq!(
      format_deck_copyright(&meta(None, Some("John Newton"), Some("22025"))),
      Some("John Newton · CCLI #22025".to_string())
    );
    assert_eq!(
      format_deck_copyright(&meta(Some("Public Domain"), Some("Someone"), None)),
      Some("Public Domain".to_string())
    );
    assert_eq!(
      format_deck_copyright(&meta(None, Some("Someone"), None)),
      Some("Someone".to_string())
    );
    assert_eq!(
      format_deck_copyright(&meta(None, None, Some("55"))),
      Some("CCLI #55".to_string())
    );
  }

  #[test]
  fn deck_copyright_skips_embedded_ccli() {
    assert_eq!(
      format_deck_copyright(&meta(
        Some("CCLI #22025 · Public Domain"),
        None,
        Some("22025")
      )),
      Some("CCLI #22025 · Public Domain".to_string())
    );
    assert_eq!(
      format_deck_copyright(&meta(Some("Copyright 1234 Co"), Some("A"), Some("1234"))),
      Some("Copyright 1234 Co".to_string())
    );
  }

  #[test]
  fn deck_copyright_trims_and_blank_is_missing() {
    assert_eq!(format_deck_copyright(&meta(None, None, None)), None);
    assert_eq!(
      format_deck_copyright(&meta(Some("  "), Some("  "), Some("  "))),
      None
    );
    assert_eq!(
      format_deck_copyright(&meta(Some("  Hymn  "), Some("A"), Some(" 123 "))),
      Some("Hymn · CCLI #123".to_string())
    );
    assert_eq!(
      format_deck_copyright(&meta(Some(""), Some("Auth"), Some(""))),
      Some("Auth".to_string())
    );
    assert_eq!(
      format_deck_copyright(&meta(Some("PD"), None, Some(""))),
      Some("PD".to_string())
    );
  }

  #[test]
  fn deck_background_key() {
    assert_eq!(slide_background_key("Verse 1", 0), "Verse 1#1");
    assert_eq!(slide_background_key("Chorus", 1), "Chorus#2");
    assert_eq!(slide_background_key("  Bridge  ", 4), "Bridge#5");
    assert_eq!(slide_background_key("", 0), "#1");
  }

  fn parse_json(text: &str, options: &ParseLyricsOptions<'_>) -> String {
    serde_json::to_string(&parse_lyrics_text(text, options)).unwrap()
  }

  fn lines_of(slide: &Slide) -> Vec<&str> {
    slide.lines.iter().map(String::as_str).collect()
  }

  #[test]
  fn parse_reads_headers_splits_slides_and_directives() {
    let raw = [
      "Title: Kasih Bapa",
      "Author: Sidney Mohede",
      "Key: G",
      "CCLI: 551122",
      "Copyright: Insight Unlimited",
      "",
      "[Bait 1]",
      "[G]Line one of four",
      "[C]Line two of four",
      "Line three of four",
      "Line four of four",
      "",
      "[Reff]",
      "@note: Hold on last word",
      "@dwell: 4500",
      "\\@Special escaped line",
      "[D]Chorus line two",
    ]
    .join("\n");
    let mut types = BTreeMap::new();
    types.insert("Bait 1".to_string(), "verse".to_string());
    types.insert("Reff".to_string(), "chorus".to_string());
    let options = ParseLyricsOptions {
      max_lines_per_slide: Some(2),
      section_types: Some(&types),
      ..ParseLyricsOptions::default()
    };
    let parsed = parse_lyrics_text(&raw, &options);
    assert_eq!(parsed.title, "Kasih Bapa");
    assert_eq!(parsed.author.as_deref(), Some("Sidney Mohede"));
    assert_eq!(parsed.key.as_deref(), Some("G"));
    assert_eq!(parsed.ccli.as_deref(), Some("551122"));
    assert_eq!(parsed.copyright.as_deref(), Some("Insight Unlimited"));
    assert_eq!(parsed.sections.len(), 2);
    assert_eq!(parsed.sections[0].label, "Bait 1");
    assert_eq!(parsed.sections[0].section_type, "verse");
    assert_eq!(parsed.sections[0].slides.len(), 2);
    assert_eq!(
      lines_of(&parsed.sections[0].slides[0]),
      ["Line one of four", "Line two of four"]
    );
    assert_eq!(
      lines_of(&parsed.sections[0].slides[1]),
      ["Line three of four", "Line four of four"]
    );
    assert_eq!(parsed.sections[1].label, "Reff");
    assert_eq!(parsed.sections[1].section_type, "chorus");
    assert_eq!(parsed.sections[1].slides.len(), 1);
    let chorus = &parsed.sections[1].slides[0];
    assert_eq!(chorus.notes.as_deref(), Some("Hold on last word"));
    assert_eq!(chorus.dwell_ms, Some(4500));
    assert_eq!(
      lines_of(chorus),
      ["@Special escaped line", "Chorus line two"]
    );
  }

  #[test]
  fn parse_infers_section_types_and_title() {
    let raw = [
      "[Intro]",
      "Line 0",
      "",
      "[Verse 1]",
      "Line A",
      "",
      "[Pre-Chorus]",
      "Line B1",
      "",
      "[Chorus]",
      "Line B",
      "",
      "[Bait 1]",
      "Line C",
      "",
      "[Reff]",
      "Line D",
      "",
      "[Jembatan]",
      "Line E",
      "",
      "[Tag]",
      "Line F",
      "",
      "[Outro]",
      "Line G",
      "",
      "[Doa]",
      "Line H",
    ]
    .join("\n");
    let auto = parse_lyrics_text(&raw, &ParseLyricsOptions::default());
    let types: Vec<&str> = auto
      .sections
      .iter()
      .map(|s| s.section_type.as_str())
      .collect();
    assert_eq!(
      types,
      [
        "intro",
        "verse",
        "pre-chorus",
        "chorus",
        "verse",
        "chorus",
        "bridge",
        "tag",
        "outro",
        "other"
      ]
    );
    assert_eq!(auto.title, "Line 0");

    let mut overrides = BTreeMap::new();
    overrides.insert("Verse 1".to_string(), "other".to_string());
    overrides.insert("Reff".to_string(), "bridge".to_string());
    let options = ParseLyricsOptions {
      section_types: Some(&overrides),
      ..ParseLyricsOptions::default()
    };
    let forced = parse_lyrics_text(&raw, &options);
    let type_of = |label: &str| {
      forced
        .sections
        .iter()
        .find(|s| s.label == label)
        .map(|s| s.section_type.clone())
    };
    assert_eq!(type_of("Verse 1").as_deref(), Some("other"));
    assert_eq!(type_of("Reff").as_deref(), Some("bridge"));
    assert_eq!(type_of("Chorus").as_deref(), Some("chorus"));

    let options = ParseLyricsOptions {
      title_fallback: Some("My File Name"),
      ..ParseLyricsOptions::default()
    };
    let with_fallback = parse_lyrics_text("Only one line\nSecond line", &options);
    assert_eq!(with_fallback.title, "My File Name");
    assert_eq!(with_fallback.sections[0].label, "Verse 1");
    assert_eq!(with_fallback.sections[0].section_type, "verse");
  }

  #[test]
  fn parse_edge_inputs_match_react_json() {
    let none = ParseLyricsOptions::default();
    let max = |n: u32| ParseLyricsOptions {
      max_lines_per_slide: Some(n),
      ..ParseLyricsOptions::default()
    };
    // (input, options, JSON that React's JSON.stringify gives for the same call)
    let cases: Vec<(&str, ParseLyricsOptions<'_>, &str)> = vec![
      ("", none, r#"{"title":"Untitled Song","sections":[]}"#),
      (
        "\r\nTitle: A\r\n\r\n[V1]\r\nx\r\n",
        none,
        r#"{"title":"A","sections":[{"id":"sec-1-v1","label":"V1","type":"verse","slides":[{"id":"sec-1-v1-s1","lines":["x"]}]}]}"#,
      ),
      (
        "Title:   \nAuthor: B\n[Chorus]\nhi",
        none,
        r#"{"title":"hi","author":"B","sections":[{"id":"sec-1-chorus","label":"Chorus","type":"chorus","slides":[{"id":"sec-1-chorus-s1","lines":["hi"]}]}]}"#,
      ),
      (
        "[G]\nHello",
        none,
        r#"{"title":"Hello","sections":[{"id":"sec-1-verse-1","label":"Verse 1","type":"verse","slides":[{"id":"sec-1-verse-1-s1","lines":["Hello"]}]}]}"#,
      ),
      (
        "@note: only note\n\n[Chorus]\nLine",
        none,
        r#"{"title":"Line","sections":[{"id":"sec-1-verse-1","label":"Verse 1","type":"verse","slides":[]},{"id":"sec-2-chorus","label":"Chorus","type":"chorus","slides":[{"id":"sec-2-chorus-s1","lines":["Line"]}]}]}"#,
      ),
      (
        "a\nb\nc\nd\ne",
        max(0),
        r#"{"title":"a","sections":[{"id":"sec-1-verse-1","label":"Verse 1","type":"verse","slides":[{"id":"sec-1-verse-1-s1","lines":["a","b","c","d","e"]}]}]}"#,
      ),
      (
        "a\nb\nc\nd\ne",
        max(2),
        r#"{"title":"a","sections":[{"id":"sec-1-verse-1","label":"Verse 1","type":"verse","slides":[{"id":"sec-1-verse-1-s1","lines":["a","b"]},{"id":"sec-1-verse-1-s2","lines":["c","d"]},{"id":"sec-1-verse-1-s3","lines":["e"]}]}]}"#,
      ),
      (
        "[]\nx",
        none,
        r#"{"title":"[]","sections":[{"id":"sec-1-verse-1","label":"Verse 1","type":"verse","slides":[{"id":"sec-1-verse-1-s1","lines":["[]","x"]}]}]}"#,
      ),
      (
        "[ ]\nx",
        none,
        r#"{"title":"x","sections":[{"id":"sec-1-section-1","label":"Section 1","type":"other","slides":[{"id":"sec-1-section-1-s1","lines":["x"]}]}]}"#,
      ),
      (
        "@dwell: 0\nline",
        none,
        r#"{"title":"line","sections":[{"id":"sec-1-verse-1","label":"Verse 1","type":"verse","slides":[{"id":"sec-1-verse-1-s1","lines":["line"]}]}]}"#,
      ),
      (
        "@dwell: 4500\n@dwell: 900\nline",
        none,
        r#"{"title":"line","sections":[{"id":"sec-1-verse-1","label":"Verse 1","type":"verse","slides":[{"id":"sec-1-verse-1-s1","lines":["line"],"dwellMs":900}]}]}"#,
      ),
      (
        "\u{feff}Title: Bom\n[V]\nx",
        none,
        r#"{"title":"Bom","sections":[{"id":"sec-1-v","label":"V","type":"verse","slides":[{"id":"sec-1-v-s1","lines":["x"]}]}]}"#,
      ),
      (
        "Title: T\nfoo\n[Chorus]\nbar",
        none,
        r#"{"title":"T","sections":[{"id":"sec-1-verse-1","label":"Verse 1","type":"verse","slides":[{"id":"sec-1-verse-1-s1","lines":["foo"]}]},{"id":"sec-2-chorus","label":"Chorus","type":"chorus","slides":[{"id":"sec-2-chorus-s1","lines":["bar"]}]}]}"#,
      ),
      (
        "\\@Escaped\n  \\@Indented\n@other: kept",
        none,
        r#"{"title":"@Escaped","sections":[{"id":"sec-1-verse-1","label":"Verse 1","type":"verse","slides":[{"id":"sec-1-verse-1-s1","lines":["@Escaped","@Indented","@other: kept"]}]}]}"#,
      ),
      (
        "[Verse 1]\n@note: one\n@note:  \n@note: two\nlyric\nlyric2\nlyric3",
        max(2),
        r#"{"title":"lyric","sections":[{"id":"sec-1-verse-1","label":"Verse 1","type":"verse","slides":[{"id":"sec-1-verse-1-s1","lines":["lyric","lyric2"],"notes":"one\ntwo"},{"id":"sec-1-verse-1-s2","lines":["lyric3"]}]}]}"#,
      ),
      (
        "tItLe: Mixed\nCCLI: 5\nccli: 6\nkey:\n[A]\nz",
        none,
        r#"{"title":"Mixed","ccli":"6","sections":[{"id":"sec-1-verse-1","label":"Verse 1","type":"verse","slides":[{"id":"sec-1-verse-1-s1","lines":["z"]}]}]}"#,
      ),
      (
        "[Am]\n[Chorus]\nx",
        none,
        r#"{"title":"x","sections":[{"id":"sec-1-verse-1","label":"Verse 1","type":"verse","slides":[]},{"id":"sec-2-chorus","label":"Chorus","type":"chorus","slides":[{"id":"sec-2-chorus-s1","lines":["x"]}]}]}"#,
      ),
    ];
    for (input, options, expected) in cases {
      assert_eq!(parse_json(input, &options), expected, "input {input:?}");
    }
  }

  #[test]
  fn parse_title_fallback_and_blank_type_override() {
    let blank = ParseLyricsOptions {
      title_fallback: Some("   "),
      ..ParseLyricsOptions::default()
    };
    assert_eq!(parse_lyrics_text("x", &blank).title, "x");
    let padded = ParseLyricsOptions {
      title_fallback: Some("  Name  "),
      ..ParseLyricsOptions::default()
    };
    assert_eq!(parse_lyrics_text("x", &padded).title, "Name");

    let mut blank_type = BTreeMap::new();
    blank_type.insert("Reff".to_string(), "  ".to_string());
    let options = ParseLyricsOptions {
      section_types: Some(&blank_type),
      ..ParseLyricsOptions::default()
    };
    assert_eq!(
      parse_lyrics_text("[Reff]\nx", &options).sections[0].section_type,
      "chorus"
    );

    let mut padded_type = BTreeMap::new();
    padded_type.insert("Reff".to_string(), " bridge ".to_string());
    let options = ParseLyricsOptions {
      section_types: Some(&padded_type),
      ..ParseLyricsOptions::default()
    };
    assert_eq!(
      parse_lyrics_text("[Reff]\nx", &options).sections[0].section_type,
      "bridge"
    );
  }

  fn sections_of(value: serde_json::Value) -> Vec<Section> {
    serde_json::from_value(value).unwrap()
  }

  fn serialize_only(title: Option<&str>, sections: &[Section]) -> String {
    serialize_lyrics(&SerializeLyricsInput {
      title,
      author: None,
      key: None,
      ccli: None,
      copyright: None,
      sections,
    })
  }

  #[test]
  fn serialize_round_trips_headers_sections_notes_dwell_and_escaped_at() {
    let source = [
      "Title: Kasih Bapa",
      "Author: Sidney Mohede",
      "Key: G",
      "CCLI: 551122",
      "Copyright: Insight Unlimited",
      "",
      "[Verse 1]",
      "Line one",
      "Line two",
      "",
      "Line three",
      "Line four",
      "",
      "[Chorus]",
      "@note: Hold softly",
      "@dwell: 4500",
      "\\@Special literal at line",
      "Chorus line two",
    ]
    .join("\n");
    let options = ParseLyricsOptions {
      max_lines_per_slide: Some(2),
      ..ParseLyricsOptions::default()
    };
    let first = parse_lyrics_text(&source, &options);
    let serialized = serialize_lyrics(&SerializeLyricsInput {
      title: Some(&first.title),
      author: first.author.as_deref(),
      key: first.key.as_deref(),
      ccli: first.ccli.as_deref(),
      copyright: first.copyright.as_deref(),
      sections: &first.sections,
    });
    let second = parse_lyrics_text(&serialized, &options);
    assert_eq!(second, first);
    assert!(serialized.contains("Title: Kasih Bapa"));
    assert!(serialized.contains("@note: Hold softly"));
    assert!(serialized.contains("@dwell: 4500"));
    assert!(serialized.contains("\\@Special literal at line"));
  }

  #[test]
  fn serialize_headers_and_section_layout_match_react() {
    assert_eq!(serialize_only(None, &[]), "");
    let headers = serialize_lyrics(&SerializeLyricsInput {
      title: Some(" T "),
      author: Some("  "),
      key: Some("G"),
      ccli: Some("5"),
      copyright: Some(" C "),
      sections: &[],
    });
    assert_eq!(headers, "Title: T\nKey: G\nCCLI: 5\nCopyright: C\n");

    let only_header = sections_of(json!([
      { "id": "sec-1-v", "label": " Verse 1 ", "type": "verse", "slides": [] }
    ]));
    assert_eq!(
      serialize_only(Some("T"), &only_header),
      "Title: T\n\n[Verse 1]\n"
    );

    let skip_blank = sections_of(json!([
      { "id": "sec-blank-start-x", "label": "Blank", "type": "other",
        "slides": [{ "id": "b", "lines": [] }] },
      { "id": "sec-1-v", "label": "Verse 1", "type": "verse",
        "slides": [
          { "id": "a", "lines": ["one", "two"] },
          { "id": "b", "lines": [] },
          { "id": "c", "lines": ["three"] }
        ] }
    ]));
    assert_eq!(
      serialize_only(Some("T"), &skip_blank),
      "Title: T\n\n[Verse 1]\none\ntwo\n\nthree\n"
    );

    let two = sections_of(json!([
      { "id": "a", "label": "A", "type": "verse", "slides": [{ "id": "x", "lines": ["1"] }] },
      { "id": "b", "label": "B", "type": "verse",
        "slides": [{ "id": "y", "lines": ["2"] }, { "id": "z", "lines": ["3"] }] }
    ]));
    assert_eq!(
      serialize_only(Some("T"), &two),
      "Title: T\n\n[A]\n1\n\n[B]\n2\n\n3\n"
    );
  }

  #[test]
  fn serialize_notes_dwell_and_at_escapes_match_react() {
    let notes = sections_of(json!([
      { "id": "s", "label": "Chorus", "type": "chorus", "slides": [
        { "id": "a", "lines": ["x"], "notes": " one \r\n\r\n two\rthree ", "dwellMs": 4500 },
        { "id": "b", "lines": ["y"], "dwellMs": 0 },
        { "id": "c", "lines": [], "notes": "only note" },
        { "id": "d", "lines": ["z"] }
      ] }
    ]));
    assert_eq!(
      serialize_only(None, &notes),
      "[Chorus]\n@note: one\n@note: two\n@note: three\n@dwell: 4500\nx\n\ny\n\n@note: only note\n\nz\n"
    );

    let at = sections_of(json!([
      { "id": "s", "label": "V", "type": "verse", "slides": [
        { "id": "a",
          "lines": ["@alone", "  @indented", "\\@already", "plain @mid", "  keep lead"] }
      ] }
    ]));
    assert_eq!(
      serialize_only(None, &at),
      "[V]\n\\@alone\n\\@indented\n\\\\@already\nplain @mid\n  keep lead\n"
    );
  }

  fn song_from(extra: serde_json::Value) -> Song {
    let mut value = json!({
      "schemaVersion": 1, "slug": "g", "title": "Grace", "tags": [], "collections": [],
      "lyricsRaw": "",
      "sections": [
        { "id": "sec-1-v", "label": "Verse 1", "type": "verse", "slides": [
          { "id": "a", "lines": ["one"] },
          { "id": "b", "lines": ["two"], "background": { "kind": "image", "src": "old.png" } }
        ] },
        { "id": "sec-2-c", "label": " Chorus ", "type": "chorus",
          "slides": [{ "id": "c", "lines": ["three"] }] }
      ]
    });
    if let (Some(base), Some(more)) = (value.as_object_mut(), extra.as_object()) {
      base.extend(more.clone());
    }
    serde_json::from_value(value).unwrap()
  }

  fn deck_json(song: &Song, mode: Option<SongEmptySlideMode>) -> serde_json::Value {
    let options = SongToDeckOptions { empty_slide: mode };
    serde_json::to_value(song_to_deck_item(song, &options)).unwrap()
  }

  #[test]
  fn to_deck_maps_song_and_adds_blank_slides() {
    let parsed = parse_lyrics_text(
      "Title: Test Song\n\n[Verse 1]\nLine 1\n\n[Chorus]\nLine 2",
      &ParseLyricsOptions::default(),
    );
    let song = Song {
      schema_version: 1,
      slug: "test-song".to_string(),
      title: parsed.title.clone(),
      author: Some("Anon".to_string()),
      key: Some("C".to_string()),
      ccli: Some("123".to_string()),
      copyright: Some("PD".to_string()),
      tags: vec!["hymn".to_string()],
      collections: vec!["sunday".to_string()],
      arrangement: Some(vec!["Verse 1".to_string(), "Chorus".to_string()]),
      lyrics_raw: "Title: Test Song".to_string(),
      sections: parsed.sections.clone(),
      ..Song::default()
    };
    let none = song_to_deck_item(&song, &SongToDeckOptions::default());
    assert_eq!(none.id, "test-song");
    assert_eq!(none.kind, DeckItemKind::Song);
    assert_eq!(none.title, "Test Song");
    assert_eq!(none.author.as_deref(), Some("Anon"));
    assert_eq!(none.copyright.as_deref(), Some("PD"));
    assert_eq!(none.sections, parsed.sections);
    assert_eq!(
      none.arrangement,
      Some(vec!["Verse 1".to_string(), "Chorus".to_string()])
    );

    let blank = |edge: &str| Section {
      id: format!("sec-blank-{edge}-test-song"),
      label: "Blank".to_string(),
      section_type: "other".to_string(),
      slides: vec![Slide {
        id: format!("test-song-blank-{edge}"),
        lines: Vec::new(),
        ..Slide::default()
      }],
    };
    let start = song_to_deck_item(
      &song,
      &SongToDeckOptions {
        empty_slide: Some(SongEmptySlideMode::Start),
      },
    );
    assert_eq!(start.sections[0], blank("start"));
    assert_eq!(start.sections.len(), 3);
    assert_eq!(
      start.arrangement,
      Some(vec![
        "Blank".to_string(),
        "Verse 1".to_string(),
        "Chorus".to_string()
      ])
    );

    let end = song_to_deck_item(
      &song,
      &SongToDeckOptions {
        empty_slide: Some(SongEmptySlideMode::End),
      },
    );
    assert_eq!(end.sections.last(), Some(&blank("end")));
    assert_eq!(end.sections.len(), 3);
    assert_eq!(
      end.arrangement,
      Some(vec![
        "Verse 1".to_string(),
        "Chorus".to_string(),
        "Blank".to_string()
      ])
    );

    let both = song_to_deck_item(
      &song,
      &SongToDeckOptions {
        empty_slide: Some(SongEmptySlideMode::Both),
      },
    );
    assert_eq!(both.sections.len(), 4);
    assert_eq!(both.sections[0], blank("start"));
    assert_eq!(both.sections[3], blank("end"));
    assert_eq!(
      both.arrangement,
      Some(vec![
        "Blank".to_string(),
        "Verse 1".to_string(),
        "Chorus".to_string(),
        "Blank".to_string()
      ])
    );
  }

  #[test]
  fn to_deck_attaches_slide_backgrounds_by_label_and_index() {
    let song = song_from(json!({
      "arrangement": ["Verse 1", "Chorus", "Chorus"],
      "slideBackgrounds": {
        "Chorus#1": { "kind": "image", "src": "media://sunset.png", "fit": "cover" },
        "Verse 1#2": { "kind": "video", "src": "media://clouds.mp4", "fit": "cover", "muted": true, "loop": true },
        "Removed Section#1": { "kind": "image", "src": "media://unused.png" }
      }
    }));
    let deck = song_to_deck_item(&song, &SongToDeckOptions::default());
    let chorus = deck
      .sections
      .iter()
      .find(|s| s.label == " Chorus ")
      .unwrap();
    assert_eq!(
      serde_json::to_value(&chorus.slides[0].background).unwrap(),
      json!({ "kind": "image", "src": "media://sunset.png", "fit": "cover" })
    );
    let verse = deck.sections.iter().find(|s| s.label == "Verse 1").unwrap();
    assert_eq!(verse.slides[0].background, None);
    assert_eq!(
      serde_json::to_value(&verse.slides[1].background).unwrap(),
      json!({ "kind": "video", "src": "media://clouds.mp4", "fit": "cover", "muted": true, "loop": true })
    );
  }

  #[test]
  fn to_deck_edge_cases_match_react_json() {
    let plain = song_from(json!({}));
    let plain_expected = json!({"id":"g","kind":"song","title":"Grace","sections":[{"id":"sec-1-v","label":"Verse 1","type":"verse","slides":[{"id":"a","lines":["one"]},{"id":"b","lines":["two"],"background":{"kind":"image","src":"old.png"}}]},{"id":"sec-2-c","label":" Chorus ","type":"chorus","slides":[{"id":"c","lines":["three"]}]}]});
    assert_eq!(deck_json(&plain, None), plain_expected);

    // empty strings are left out, like React's truthiness checks
    let blanks = song_from(json!({ "author": "", "key": "", "ccli": "", "copyright": "" }));
    assert_eq!(deck_json(&blanks, None), plain_expected);

    // an empty arrangement still gets the Blank entries
    let empty_arr = song_from(json!({ "arrangement": [] }));
    let both = deck_json(&empty_arr, Some(SongEmptySlideMode::Both));
    assert_eq!(both["arrangement"], json!(["Blank", "Blank"]));
    assert_eq!(both["sections"][0]["id"], "sec-blank-start-g");
    assert_eq!(both["sections"][3]["id"], "sec-blank-end-g");

    // a new slide background replaces an old one; the key uses the trimmed label
    let replaced = song_from(json!({ "slideBackgrounds": {
      "Verse 1#2": { "kind": "video", "src": "new.mp4", "muted": true },
      "Chorus#1": { "kind": "image", "src": "trim.png" }
    } }));
    let value = deck_json(&replaced, None);
    assert_eq!(
      value["sections"][0]["slides"][1]["background"],
      json!({ "kind": "video", "src": "new.mp4", "muted": true })
    );
    assert_eq!(
      value["sections"][1]["slides"][0]["background"],
      json!({ "kind": "image", "src": "trim.png" })
    );

    // empty slideBackgrounds map: nothing attached, end blank added
    let empty_map = song_from(json!({ "slideBackgrounds": {} }));
    let end = deck_json(&empty_map, Some(SongEmptySlideMode::End));
    assert_eq!(end["sections"][2]["id"], "sec-blank-end-g");
    assert_eq!(end["sections"][1]["slides"][0].get("background"), None);
    assert_eq!(end.get("arrangement"), None);
  }

  #[test]
  fn lyrics_nel_trim_helpers() {
    assert_eq!(strip_inline_chords("\u{85}x\u{85}"), "\u{85}x\u{85}");
    assert_eq!(strip_inline_chords("[G]\u{85}"), "\u{85}");
    assert_eq!(strip_inline_chords("\u{feff}[G]x\u{feff}"), "x");
    assert_eq!(
      slide_background_key("\u{85}Verse 1\u{85}", 0),
      "\u{85}Verse 1\u{85}#1"
    );
    assert_eq!(
      slide_background_key("\u{feff}Verse 1\u{feff}", 1),
      "Verse 1#2"
    );
    assert_eq!(infer_section_type_from_label("\u{85}verse"), "other");
    assert_eq!(infer_section_type_from_label("\u{feff}verse"), "verse");
    assert_eq!(infer_section_type_from_label("verse\u{85}"), "verse");
  }

  #[test]
  fn lyrics_nel_trim_copyright() {
    let bom = DeckMeta {
      copyright: Some("\u{feff}C\u{feff}"),
      ..DeckMeta::default()
    };
    let plain = DeckMeta {
      copyright: Some("C"),
      ..DeckMeta::default()
    };
    assert_eq!(format_deck_copyright(&bom), format_deck_copyright(&plain));
    let nel = DeckMeta {
      copyright: Some("\u{85}"),
      ..DeckMeta::default()
    };
    assert!(format_deck_copyright(&nel).is_some_and(|t| t.contains('\u{85}')));
  }

  #[test]
  fn lyrics_nel_trim_parse() {
    let none = ParseLyricsOptions::default();
    let parsed = parse_lyrics_text("Title: Grace\n\n[\u{85}Verse 1\u{85}]\nHello", &none);
    assert_eq!(parsed.sections.len(), 1);
    assert_eq!(parsed.sections[0].label, "\u{85}Verse 1\u{85}");

    let fb = ParseLyricsOptions {
      title_fallback: Some("\u{85}"),
      ..ParseLyricsOptions::default()
    };
    assert_eq!(parse_lyrics_text("[Verse 1]\nHello", &fb).title, "\u{85}");
    assert_eq!(
      parse_lyrics_text("\u{feff}Title: Grace\n\n[Verse 1]\nHello", &none).title,
      "Grace"
    );
    assert_eq!(
      parse_lyrics_text("\u{85}Title: Grace\n\n[Verse 1]\nHello", &none).title,
      "\u{85}Title: Grace"
    );
  }

  #[test]
  fn lyrics_nel_trim_serialize() {
    let label = "\u{85}V\u{85}".to_string();
    let sections = vec![Section {
      id: "a".to_string(),
      label,
      section_type: "verse".to_string(),
      slides: vec![Slide {
        id: "s".to_string(),
        lines: vec!["Hello".to_string()],
        notes: Some("a\u{85}".to_string()),
        ..Slide::default()
      }],
    }];
    let input = SerializeLyricsInput {
      title: Some("\u{85}"),
      author: None,
      key: None,
      ccli: None,
      copyright: None,
      sections: &sections,
    };
    assert_eq!(
      serialize_lyrics(&input),
      "Title: \u{85}\n\n[\u{85}V\u{85}]\n@note: a\u{85}\nHello\n"
    );

    let sections = vec![Section {
      id: "a".to_string(),
      label: "V".to_string(),
      section_type: "verse".to_string(),
      slides: vec![Slide {
        id: "s".to_string(),
        lines: vec!["\u{85}@x".to_string()],
        notes: None,
        ..Slide::default()
      }],
    }];
    let input = SerializeLyricsInput {
      title: Some("\u{85}"),
      author: None,
      key: None,
      ccli: None,
      copyright: None,
      sections: &sections,
    };
    assert_eq!(serialize_lyrics(&input), "Title: \u{85}\n\n[V]\n\u{85}@x\n");
  }
}
