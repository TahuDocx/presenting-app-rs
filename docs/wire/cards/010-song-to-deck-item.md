# Card 010: build a render-ready deck from a stored song
Milestone: M3 (`core::lyrics`: `songToDeckItem`)
Tier: small
Size: large
Crate: presenting-core
Filter: lyrics::tests::to_deck_
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\core\src\lyrics.rs

Needs card 008 (`parse_lyrics_text`, used by the tests), 006 (`slide_background_key`), 144 and 145
(`Song`, `DeckItem`, `DeckItemKind` in content.rs) done. Card 009 may come before or after.
Do not change anything already in lyrics.rs except the `use` lines at the top.

## Goal
`song_to_deck_item` maps a `Song` to a `DeckItem`, attaches per-slide backgrounds by
`"<label>#<n>"`, and adds blank slides at the start and/or end, exactly like React.

## Read (React, read only, only these lines)
- C:\Users\yahuariel\Documents\Code\presenting-app\src\shared\lyrics.ts lines 17-19 and 401-460: `SongToDeckOptions`, `songToDeckItem`
- C:\Users\yahuariel\Documents\Code\presenting-app\tests\renderer\lib\lyrics.test.ts lines 188-243 and 278-317
- C:\Users\yahuariel\Documents\Code\presenting-app-rs\docs\wire\cards\010-song-to-deck-item.tests.rs.txt: this card's tests (all of it)

## Rust shape (copy exactly; you write only the bodies)
Add to the top `use` lines of lyrics.rs (merge with the existing `crate::content` line from card 008):

    use crate::content::{DeckItem, DeckItemKind, Section, Slide, Song};
    use crate::settings::SongEmptySlideMode;

Add after the last function above `#[cfg(test)]`:

    /// Options of `song_to_deck_item` (React `SongToDeckOptions`).
    #[derive(Debug, Clone, Copy, Default)]
    pub struct SongToDeckOptions {
      /// Where to put a blank slide; `None` means `SongEmptySlideMode::None`.
      pub empty_slide: Option<SongEmptySlideMode>,
    }

    /// Turn a stored song into a render-ready deck, with optional blank slides and slide backgrounds.
    #[must_use]
    pub fn song_to_deck_item(song: &Song, options: &SongToDeckOptions) -> DeckItem

Private helper: `blank_section(slug: &str, edge: &str) -> Section` (`edge` is `"start"` or `"end"`).

## Tests
Write first, inside the existing `mod tests`. Add the line `use serde_json::json;` first inside
`mod tests` if the module has no such line yet. Then copy the code from
`C:\Users\yahuariel\Documents\Code\presenting-app-rs\docs\wire\cards\010-song-to-deck-item.tests.rs.txt`
exactly (it is part of this card). Names (all start with `to_deck_`, not `deck_`):
- `to_deck_maps_song_and_adds_blank_slides`: React lines 188-243 (start, end, both; arrangement gets `Blank`).
- `to_deck_attaches_slide_backgrounds_by_label_and_index`: React lines 278-317 (reorder, repeated arrangement,
  unused key ignored).
- `to_deck_edge_cases_match_react_json`: empty strings omitted, empty arrangement still gets `Blank`, a new
  background replaces the old one, label trimmed in the key, empty `slideBackgrounds` map.

Vectors verified: `& "$env:APPDATA\fnm\node-versions\v26.13.1\installation\node.exe" node_modules/vitest/vitest.mjs run tests/renderer/lib/lyrics.test.ts` on 2026-12-18: `Tests  7 passed (7)`.
Edge JSON: `lyrics.ts` bundled with esbuild (`node.exe node_modules/esbuild/bin/esbuild src/shared/lyrics.ts --bundle --platform=node --format=cjs --outfile=<scratch>.cjs`),
`songToDeckItem` called on six inputs, `JSON.stringify` printed, 2026-12-18.
Dry run: shapes + tests compile (cargo test --no-run), 2026-12-18; a reference implementation passes all 3 tests.

## Port notes
- Start from a clone of `song.sections`. When `song.slide_backgrounds` is `Some` (even an empty map), for every slide look up
  `slide_background_key(&section.label, slide_index)` (the label is trimmed inside that function) and, when found, set
  `slide.background = Some(bg.clone())` (it replaces an existing background; a missing key keeps the slide as it was).
- Blank section: id `sec-blank-start-{slug}` / `sec-blank-end-{slug}`, label `Blank`, type `other`, one slide with id
  `{slug}-blank-start` / `{slug}-blank-end` and no lines. `start` and `both` insert at index 0; `end` and `both` push.
- `empty_slide` of `None` or `Some(SongEmptySlideMode::None)` adds nothing.
- Arrangement: only when `song.arrangement` is `Some` (an empty list counts); then insert `"Blank"` at the front for
  start and push `"Blank"` for end.
- Output fields: `id` = slug, `kind` = `DeckItemKind::Song`, `title`; `author`, `key`, `ccli`, `copyright` only when the
  string is non-empty (React truthiness; `Some("")` becomes `None`).

## Edits outside the new code
- None (the `use` lines are listed under Rust shape).

## Out of scope
- `parse_lyrics_text`, `serialize_lyrics`, other deck kinds (presentation, bible), Cargo.toml, changing earlier cards' code.
