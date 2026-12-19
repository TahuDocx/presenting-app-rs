# Card 009: serialize song data back to lyrics.txt text
Milestone: M3 (`core::lyrics`: `serializeLyrics`)
Tier: small
Size: large
Crate: presenting-core
Filter: lyrics::tests::serialize_
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\core\src\lyrics.rs

Needs card 008 done (`parse_lyrics_text`, `ParseLyricsOptions`, the `use` lines). Do not change
anything already in lyrics.rs.

## Goal
`serialize_lyrics` writes headers, sections, slides, `@note:`, `@dwell:` and `\@` escapes so that
`parse_lyrics_text(serialize_lyrics(parsed))` gives `parsed` back, with the same text as React.

## Read (React, read only, only these lines)
- C:\Users\yahuariel\Documents\Code\presenting-app\src\shared\lyrics.ts lines 8-15 and 343-399: `SerializeLyricsInput`, `serializeLyrics`
- C:\Users\yahuariel\Documents\Code\presenting-app\tests\renderer\lib\lyrics.test.ts lines 245-276
- C:\Users\yahuariel\Documents\Code\presenting-app-rs\docs\wire\cards\009-serialize-lyrics.tests.rs.txt: this card's tests (all of it)

## Rust shape (copy exactly; you write only the bodies)
Add after `parse_lyrics_text`, before `#[cfg(test)]`:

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
    pub fn serialize_lyrics(input: &SerializeLyricsInput<'_>) -> String

Private helper: `js_trim_start(&str) -> &str` (card 008 made `js_trim`; this is its start-only twin).

## Tests
Write first, inside the existing `mod tests`. Add the line `use serde_json::json;` first inside
`mod tests` if the module has no such line yet. Then copy the code from
`C:\Users\yahuariel\Documents\Code\presenting-app-rs\docs\wire\cards\009-serialize-lyrics.tests.rs.txt`
exactly (it is part of this card). Names (all start with `serialize_`):
- `serialize_round_trips_headers_sections_notes_dwell_and_escaped_at`: React lines 245-276 (`second == first`
  plus four `contains` checks).
- `serialize_headers_and_section_layout_match_react`: empty input -> `""`; headers trimmed, blank skipped; header-only
  section; `sec-blank-` skipped; two sections. Expected texts are React's `serializeLyrics` output.
- `serialize_notes_dwell_and_at_escapes_match_react`: multi-line notes (`\r\n`, `\r`), `dwellMs` 0 gives no line,
  note-only slide, `@`-lines escaped.

Vectors verified: `& "$env:APPDATA\fnm\node-versions\v26.13.1\installation\node.exe" node_modules/vitest/vitest.mjs run tests/renderer/lib/lyrics.test.ts` on 2026-12-18: `Tests  7 passed (7)`.
Edge texts: `lyrics.ts` bundled with esbuild (`node.exe node_modules/esbuild/bin/esbuild src/shared/lyrics.ts --bundle --platform=node --format=cjs --outfile=<scratch>.cjs`),
`serializeLyrics` called on each input, output printed, 2026-12-18.
Dry run: shapes + tests compile (cargo test --no-run), 2026-12-18; a reference implementation passes all 3 tests.

## Port notes
- Header lines in this order: Title, Author, Key, CCLI, Copyright; each written as `Name: value` only when the
  trimmed value is non-empty (`js_trim`, so U+FEFF goes too).
- Skip sections whose id starts with `sec-blank-`. Section header is `[` + `js_trim(label)` + `]`.
- Per slide: first one `@note: <line>` per non-empty trimmed line of `notes` (normalize `\r\n` then `\r` to `\n`,
  split on `\n`); then `@dwell: <n>` when `dwell_ms` is `Some(n)` with `n > 0`; then every line.
- A line is escaped when `js_trim_start(line)` starts with `@` or with `\@`: the written line is a backslash plus
  the trim-started line (so `\@x` becomes `\\@x`). Other lines are written untouched (leading spaces kept).
- A slide with no resulting lines writes nothing (no blank block). Slide blocks are joined with `"\n\n"`; a section
  with no slide blocks is just its header line.
- Output: header block, then all section blocks joined with `"\n\n"`; the two parts joined with `"\n\n"`; one final
  `"\n"`. No headers and no sections gives `""` (no newline).

## Edits outside the new code
- None.

## Out of scope
- `parse_lyrics_text`, `song_to_deck_item`, file writing, Cargo.toml, changing earlier cards' code.
