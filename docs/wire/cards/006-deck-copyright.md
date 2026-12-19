# Card 006: copyright line and slide background key

Milestone: M3 (`core::lyrics`: deck copyright line, per-slide background key)
Crate: presenting-core
Filter: lyrics::tests::deck
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\core\src\lyrics.rs

Needs cards 002 and 003 done (they created lyrics.rs). Do not change anything they wrote.

## Goal

`format_deck_copyright` builds the `Copyright · CCLI #n` line without repeating an embedded CCLI
number; `slide_background_key` builds keys like `Verse 1#1`.

## Read (React, read only, only these lines)

- C:\Users\yahuariel\Documents\Code\presenting-app\src\shared\lyrics.ts lines 313-346:
  `slideBackgroundKey`, `formatDeckCopyright`

## Rust shape (copy exactly; you write only the function bodies)

Add after `infer_section_type_from_label`, before `#[cfg(test)]`:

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
    pub fn format_deck_copyright(meta: &DeckMeta<'_>) -> Option<String>

    /// `"<label trimmed>#<index + 1>"`, e.g. `"Verse 1#1"`.
    #[must_use]
    pub fn slide_background_key(section_label: &str, slide_index_in_section: usize) -> String

## Tests

Write first, inside the existing `mod tests` (do not touch other tests). Every test name starts with
`deck_`. Helper in the test module:
`fn meta<'a>(c: Option<&'a str>, a: Option<&'a str>, k: Option<&'a str>) -> DeckMeta<'a>`.
Format of each line: (copyright, author, ccli) -> result.

- `deck_copyright_joins_parts`:
  (`"Public Domain"`, none, `"22025"`) -> `Some("Public Domain · CCLI #22025")`;
  (none, `"John Newton"`, `"22025"`) -> `Some("John Newton · CCLI #22025")`;
  (`"Public Domain"`, `"Someone"`, none) -> `Some("Public Domain")`;
  (none, `"Someone"`, none) -> `Some("Someone")`; (none, none, `"55"`) -> `Some("CCLI #55")`
- `deck_copyright_skips_embedded_ccli`:
  (`"CCLI #22025 · Public Domain"`, none, `"22025"`) -> `Some("CCLI #22025 · Public Domain")`;
  (`"Copyright 1234 Co"`, `"A"`, `"1234"`) -> `Some("Copyright 1234 Co")`
- `deck_copyright_trims_and_blank_is_missing`:
  (none, none, none) -> `None`; (`"  "`, `"  "`, `"  "`) -> `None`;
  (`"  Hymn  "`, `"A"`, `" 123 "`) -> `Some("Hymn · CCLI #123")`;
  (`""`, `"Auth"`, `""`) -> `Some("Auth")`; (`"PD"`, none, `""`) -> `Some("PD")`
- `deck_background_key`: (`"Verse 1"`, 0) -> `"Verse 1#1"`; (`"Chorus"`, 1) -> `"Chorus#2"`;
  (`"  Bridge  "`, 4) -> `"Bridge#5"`; (`""`, 0) -> `"#1"`

Vectors verified: React functions bundled with esbuild and run on node 26, 2026-12-18; reference Rust
bodies gave 0 mismatches on all values.

## Port notes

- Make a trimmed, non-empty `Option<&str>` with `s.map(str::trim).filter(|t| !t.is_empty())`.
- `copyright.includes(ccli)` -> `copyright.contains(ccli)`.
- `parts.join(' \u00b7 ')` -> `parts.join(" \u{b7} ")`; empty `parts` -> `None`.

## Edits outside the new code

- None.

## Out of scope

- `serializeLyrics`, `songToDeckItem`, `parseLyricsText`, Cargo.toml.
