# Card 008: parse lyrics.txt text into sections and slides
Milestone: M3 (`core::lyrics`: `parseLyricsText`)
Tier: small
Size: large
Crate: presenting-core
Filter: lyrics::tests::parse_
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\core\src\lyrics.rs

Needs cards 002, 003, 006 (lyrics.rs) and 144 (content.rs: `Section`, `Slide`) done. Do not change
anything already in lyrics.rs except the `use` lines at the top.

## Goal
`parse_lyrics_text` turns canonical `lyrics.txt` text into title/author/key/ccli/copyright plus
sections and slides (blank-line splits, `max_lines_per_slide`, `@note:`, `@dwell:`, `\@` escapes,
chord stripping, section-type inference), exactly like React.

## Read (React, read only, only these lines)
- C:\Users\yahuariel\Documents\Code\presenting-app\src\shared\lyrics.ts lines 21-41: options, result, regexes
- C:\Users\yahuariel\Documents\Code\presenting-app\src\shared\lyrics.ts lines 130-308: `flushSlideChunk`, `parseLyricsText`
- C:\Users\yahuariel\Documents\Code\presenting-app\tests\renderer\lib\lyrics.test.ts lines 41-98 and 100-186
- C:\Users\yahuariel\Documents\Code\presenting-app-rs\docs\wire\cards\008-parse-lyrics-text.tests.rs.txt: this card's tests (all of it)

## Rust shape (copy exactly; you write only the bodies)
Add to the top `use` lines of lyrics.rs:

    use crate::content::{Section, Slide};
    use crate::slug::slugify_ascii;
    use serde::{Deserialize, Serialize};
    use std::collections::BTreeMap;

Add after `slide_background_key`, before `#[cfg(test)]`:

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
    pub fn parse_lyrics_text(raw_text: &str, options: &ParseLyricsOptions<'_>) -> ParsedLyrics

Private helpers (names are yours to pick; one per React function): `js_trim(&str) -> &str`,
`flush_slide_chunk(chunk_raw_lines, section_id, &mut Vec<Slide>, max_lines_per_slide)`,
`ensure_section(&mut Vec<Section>, label, options) -> usize`. Regexes as
`static X: LazyLock<Option<Regex>>` with `.ok()` (no `unwrap`), like the existing ones.

## Tests
Write first, inside the existing `mod tests`. Copy the code from
`C:\Users\yahuariel\Documents\Code\presenting-app-rs\docs\wire\cards\008-parse-lyrics-text.tests.rs.txt`
exactly (it is part of this card). Do not touch other tests. Names (all start with `parse_`):
- `parse_reads_headers_splits_slides_and_directives`: React lyrics.test.ts lines 41-98 (headers, 2-line
  slides, `@note:`, `@dwell: 4500`, `\@` escape, chords stripped).
- `parse_infers_section_types_and_title`: React lines 100-186 (10 types, overrides, title `Line 0`, fallback).
- `parse_edge_inputs_match_react_json`: 17 inputs; expected JSON is React's `JSON.stringify` of the result.
- `parse_title_fallback_and_blank_type_override`: blank fallback ignored, trimmed fallback, blank type override
  ignored, padded override trimmed.

Vectors verified: `& "$env:APPDATA\fnm\node-versions\v26.13.1\installation\node.exe" node_modules/vitest/vitest.mjs run tests/renderer/lib/lyrics.test.ts` on 2026-12-18: `Tests  7 passed (7)`.
Edge JSON: `lyrics.ts` bundled with `node.exe node_modules/esbuild/bin/esbuild src/shared/lyrics.ts --bundle --platform=node --format=cjs --outfile=<scratch>.cjs`
and `parseLyricsText` called on each input, `JSON.stringify` printed, 2026-12-18.
Dry run: shapes + tests compile (cargo test --no-run), 2026-12-18; a reference implementation passes all 4 tests.

## Port notes
- Regexes (use exactly): header `(?i)^(Title|Author|Key|CCLI|Copyright)\s*:\s*(.*)$`; section `^\[([^\]]+)\]$`;
  note `(?i)^@note\s*:\s*(.*)$`; dwell `(?i)^@dwell\s*:\s*([0-9]+)$` (`[0-9]`, JS `\d` is ASCII only).
- A line is a section header only if it matches the section regex AND the file's existing chord regex
  (`CHORD_MARKER_RE`) finds no match anywhere in the trimmed line (`[G]` alone is a lyric line, not a section).
- `trim()` in JS also removes U+FEFF: use `text.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}')`.
- Line breaks: replace `"\r\n"` with `"\n"`, then `'\r'` with `'\n'`, then `split('\n')`.
- Header block: skip blank lines; then while the trimmed line is non-empty, is not a section line and matches the
  header regex: set the field only when the trimmed value is non-empty (later wins; name compared lowercase);
  stop at the first line that fails any of those.
- Section label: trimmed text between the brackets; if empty use `format!("Section {}", sections.len() + 1)`.
  Section id `sec-{n}-{slugify_ascii(label)}` with `n = sections.len() + 1` before the push.
- Section type: the `section_types` entry for the exact label, trimmed; if empty or missing use
  `infer_section_type_from_label(label)` (JS `||`).
- Text before any section header goes to a section labelled `Verse 1`, created when the first chunk is flushed
  even if the chunk produces no slide (`parse_edge_inputs_match_react_json` shows it).
- Chunk = consecutive non-blank raw lines; a blank line or a section header flushes it.
- Per chunk line: trimmed `@note:` -> push trimmed text if non-empty, never a lyric; trimmed `@dwell:` ->
  `parse::<u64>().ok()` and `> 0` sets dwell (later wins), never a lyric; otherwise if the trimmed line starts
  with `\@` use the trimmed line without its first char, else the untouched raw line; then
  `strip_inline_chords`; keep if non-empty. No lyric lines left: no slide at all (notes are dropped).
- Slide size: `max_lines_per_slide` of `Some(n)` with `n >= 1` else the whole chunk; `chunks(size)`.
- Slide id `{section_id}-s{k}` with `k = slides already in this section + 1`; notes (joined with `"\n"`) and dwell go on
  the first slide of the chunk only.
- Title: header title, else trimmed `title_fallback` if non-empty, else the first lyric line of the first slide
  of any section, else `"Untitled Song"`.

## Edits outside the new code
- None (top `use` lines are listed under Rust shape).

## Out of scope
- `serialize_lyrics`, `song_to_deck_item`, `SongMeta`/`Song`, file reading, Cargo.toml, changing earlier cards' code.
