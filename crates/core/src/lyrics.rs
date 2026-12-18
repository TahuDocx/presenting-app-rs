//! presenting_core::lyrics -- Pure lyrics helpers ported from presenting-app `shared/lyrics.ts`.
//! Layer: core  Rank: 0  (pure; zero fs, db, or ui deps)
//! Invariant: same output as presenting-app for every input.

use regex::Regex;
use std::sync::LazyLock;
use unicode_normalization::UnicodeNormalization;

/// ChordPro chord marker: `[G]`, `[D7sus4]`, `[C/E]`, `[N.C.]` (React `CHORD_MARKER_RE`).
static CHORD_MARKER_RE: LazyLock<Option<Regex>> = LazyLock::new(|| {
  Regex::new(r"\[([A-G][#b]?(?:(?:maj|min|m|dim|aug|sus|add|no|M)[0-9]*|[0-9]+|b[0-9]+|#[0-9]+)*(?:/[A-G][#b]?)?|N\.C\.)\]").ok()
});

/// Two or more whitespace characters in a row.
static MULTI_SPACE_RE: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(r"\s{2,}").ok());

/// Section type id and label pattern, in React's order (first match wins).
/// `(?-u:\b)` and `[0-9]` keep JS's ASCII-only `\b` and `\d`.
const SECTION_TYPE_PATTERNS: [(&str, &str); 7] = [
  (
    "pre-chorus",
    r"^(?:pre[\s-]?chorus|pre[\s-]?ch|pre[\s-]?reff?|pra[\s-]?reff?|pra[\s-]?korus|pre[\s-]?korus|lift)(?:(?-u:\b)|[0-9])",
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
static WHITESPACE_RE: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(r"\s+").ok());

/// Remove inline chord markers, collapse runs of 2+ whitespace to one space, and trim.
#[must_use]
pub fn strip_inline_chords(line: &str) -> String {
  let (Some(chord), Some(space)) = (CHORD_MARKER_RE.as_ref(), MULTI_SPACE_RE.as_ref()) else {
    return line.trim().to_string();
  };
  let no_chords = chord.replace_all(line, "");
  space.replace_all(&no_chords, " ").trim().to_string()
}

/// Built-in section type id for a label (English or Indonesian), or `"other"`.
#[must_use]
pub fn infer_section_type_from_label(label: &str) -> &'static str {
  let mut normalized = label
    .nfkd()
    .filter(|c| !('\u{300}'..='\u{36f}').contains(c))
    .collect::<String>()
    .trim()
    .to_lowercase();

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

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
  use super::*;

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
}
