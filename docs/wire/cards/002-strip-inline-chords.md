# Card 002: strip ChordPro chord markers from lyric lines
Milestone: M3 (`core::lyrics`: strip inline `[Chord]` on audience output)
Crate: presenting-core
Filter: lyrics::tests::strip
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\core\src\lyrics.rs (new)
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\core\src\lib.rs

## Goal

`strip_inline_chords` removes `[G]`, `[D7sus4]`, `[C/E]`, `[N.C.]` markers exactly like React and keeps
other brackets such as `[all together]`.

## Read (React, read only, only these lines)

- C:\Users\yahuariel\Documents\Code\presenting-app\src\shared\lyrics.ts lines 36-37: `CHORD_MARKER_RE`
- C:\Users\yahuariel\Documents\Code\presenting-app\src\shared\lyrics.ts lines 126-129: `stripInlineChords`

## Rust shape (copy exactly; you write only the function body)

    //! presenting_core::lyrics -- Pure lyrics helpers ported from presenting-app `shared/lyrics.ts`.
    //! Layer: core  Rank: 0  (pure; zero fs, db, or ui deps)
    //! Invariant: same output as presenting-app for every input.

    use regex::Regex;
    use std::sync::LazyLock;

    /// ChordPro chord marker: `[G]`, `[D7sus4]`, `[C/E]`, `[N.C.]` (React `CHORD_MARKER_RE`).
    static CHORD_MARKER_RE: LazyLock<Option<Regex>> = LazyLock::new(|| {
      Regex::new(r"\[([A-G][#b]?(?:(?:maj|min|m|dim|aug|sus|add|no|M)[0-9]*|[0-9]+|b[0-9]+|#[0-9]+)*(?:/[A-G][#b]?)?|N\.C\.)\]").ok()
    });

    /// Two or more whitespace characters in a row.
    static MULTI_SPACE_RE: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(r"\s{2,}").ok());

    /// Remove inline chord markers, collapse runs of 2+ whitespace to one space, and trim.
    #[must_use]
    pub fn strip_inline_chords(line: &str) -> String

## Tests

Write first, at the end of lyrics.rs, inside `#[cfg(test)] mod tests` with
`#[allow(clippy::unwrap_used, clippy::expect_used)]` on the module and `use super::*;` inside it.
Every test name starts with `strip_`.

- `strip_removes_chords_in_a_line`:
  `"[G]Amazing [C/E]grace how [D7sus4]sweet the [Em7]sound"` -> `"Amazing grace how sweet the sound"`;
  `"q[G]r"` -> `"qr"`; `"[Cadd9] a"` -> `"a"`
- `strip_line_of_only_chords_is_empty`: `"[G]  [D/F#]  [N.C.]"` -> `""`; `"[Dmaj7] [F#m]"` -> `""`
- `strip_keeps_non_chord_brackets`: `"Sing [all together] in [Am7]harmony"` -> `"Sing [all together] in harmony"`;
  `"Text [Verse] text"` unchanged; `"[H]b"`, `"[g]c"`, `"[X]h"`, `"[]i"`, `"[Bbb]m"`, `"[N.C]p"` unchanged
- `strip_handles_extended_chords`: `"[Gm7b5]x"` -> `"x"`; `"[Bb/D]y"` -> `"y"`; `"[C#/E]n"` -> `"n"`;
  `"[Asus4add9]o"` -> `"o"`; `"[Gno3]j"` -> `"j"`; `"[CM7]l"` -> `"l"`; `"[Emin]k"` -> `"k"`
- `strip_collapses_whitespace_runs_only`: `"  a   b  "` -> `"a b"`; `"a\t\tb"` -> `"a b"`; `"a\tb"` -> `"a\tb"`

Vectors verified: React `stripInlineChords` bundled with esbuild and run on node 26, 2026-12-18
(includes React test `strips_inline_ChordPro_markers_without_touching_non_chord_brackets`).

## Port notes

- `line.replace(CHORD_MARKER_RE, '')` -> `chord.replace_all(line, "")`.
- `.replace(/\s{2,}/g, ' ')` -> `space.replace_all(&no_chords, " ")`.
- `.trim()` -> `.trim().to_string()`.
- Get both regexes with `let (Some(chord), Some(space)) = (CHORD_MARKER_RE.as_ref(), MULTI_SPACE_RE.as_ref())
  else { return line.trim().to_string(); };` (no `unwrap`; the patterns are fixed, so `else` never runs).

## Edits outside the new code

- lib.rs: add `pub mod lyrics;` after the line `pub mod error;`

## Out of scope

- Section parsing, `parseLyricsText`, section types, serializer, Cargo.toml (`regex` is already a
  dependency of presenting-core).
