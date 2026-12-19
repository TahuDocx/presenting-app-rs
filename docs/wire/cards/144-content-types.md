# Card 144: content types Slide, Section, DeckItem, Presentation
Milestone: M3 (`core::content`: types shared by lyrics, songs, presentations, decks)
Tier: small
Size: large
Crate: presenting-core
Filter: content::tests::content_core_
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\core\src\content.rs (new)
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\core\src\lib.rs

## Goal
`Slide`, `Section`, `DeckItemKind`, `DeckItem`, `Presentation`, `PresentationSummary` exist with the
exact JSON shape of presenting-app, so a JSON sample reads in and writes back unchanged.

## Read (React, read only, only these lines)
- C:\Users\yahuariel\Documents\Code\presenting-app\src\shared\types.ts lines 514-542: `Slide`, `Section`, `DeckItem`
- C:\Users\yahuariel\Documents\Code\presenting-app\src\shared\types.ts lines 636-659: `Presentation`, `PresentationSummary`
- C:\Users\yahuariel\Documents\Code\presenting-app-rs\docs\wire\cards\144-content-types.tests.rs.txt: this card's tests (all of it)

## Rust shape (copy exactly; types only, there are no function bodies)
Naming rule for every content type: Rust name = TS name; field = snake_case of the TS field; the TS
key `type` becomes `section_type` with `#[serde(rename = "type")]`. Every `pub` item and field needs
a `///` line (the check fails without it); the text below is the doc to use.

    //! presenting_core::content -- Song, Slide, Section, DeckItem and Presentation content types.
    //! Layer: core  Rank: 0  (pure data; serde only)
    //! Invariant: Field names serialize camelCase exactly as presenting-app `shared/types.ts`; Rust field
    //! names are the snake_case of the TS names (TS `type` becomes `section_type`).

    use serde::{Deserialize, Serialize};
    use crate::types::{BackgroundSpec, LayoutElement, VerseSpan};

    /// One slide: lyric lines plus optional notes, dwell time, layout elements and background.
    #[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
    #[serde(rename_all = "camelCase")]
    pub struct Slide {
      pub id: String,           // doc: Stable slide id, e.g. `sec-1-verse-1-s1`.
      pub lines: Vec<String>,   // doc: Audience lines (chords already stripped).
      #[serde(default, skip_serializing_if = "Option::is_none")]
      pub notes: Option<String>,        // Operator notes, lines joined by `\n`.
      #[serde(default, skip_serializing_if = "Option::is_none")]
      pub dwell_ms: Option<u64>,        // Auto-advance dwell time in milliseconds.
      #[serde(default, skip_serializing_if = "Option::is_none")]
      pub elements: Option<Vec<LayoutElement>>,   // Per-slide positioned elements.
      #[serde(default, skip_serializing_if = "Option::is_none")]
      pub background: Option<BackgroundSpec>,     // Per-slide background.
      #[serde(default, skip_serializing_if = "Option::is_none")]
      pub verse_spans: Option<Vec<VerseSpan>>,    // Verse spans (scripture slides).
      #[serde(default, skip_serializing_if = "Option::is_none")]
      pub reference: Option<String>,              // Scripture reference text.
    }

    /// A labelled group of slides (`Verse 1`, `Chorus`, ...).
    #[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
    #[serde(rename_all = "camelCase")]
    pub struct Section {
      pub id: String,      // Stable section id, e.g. `sec-1-verse-1`.
      pub label: String,   // Section label as typed in `lyrics.txt`.
      #[serde(rename = "type")]
      pub section_type: String,   // Section type id (JSON key `type`), e.g. `verse`.
      pub slides: Vec<Slide>,     // Slides in order.
    }

    /// Which kind of content a `DeckItem` holds (`DeckItem.kind` in TS).
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
    #[serde(rename_all = "camelCase")]
    pub enum DeckItemKind { Song, Presentation, Bible }   // each variant: `/// A song.` etc.

    /// A render-ready deck shown in the slides panel and sent to output.
    #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
    #[serde(rename_all = "camelCase")]
    pub struct DeckItem {
      pub id: String,            // Deck id (the song slug for songs).
      pub kind: DeckItemKind,    // Content kind.
      pub title: String,         // Title.
      // the next four: `Option<String>`, each with
      // #[serde(default, skip_serializing_if = "Option::is_none")], in this order:
      pub author: Option<String>,      pub key: Option<String>,
      pub ccli: Option<String>,        pub copyright: Option<String>,
      pub sections: Vec<Section>,      // Sections in stored order.
      #[serde(default, skip_serializing_if = "Option::is_none")]
      pub arrangement: Option<Vec<String>>,   // Section labels in play order.
    }

    /// A stored presentation (`Presentation` in TS).
    #[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
    #[serde(rename_all = "camelCase")]
    pub struct Presentation {
      pub schema_version: u32, pub slug: String, pub title: String,
      pub tags: Vec<String>, pub collections: Vec<String>,
      #[serde(default, skip_serializing_if = "Option::is_none")]
      pub default_template: Option<String>,
      pub sections: Vec<Section>,
      pub created_at: String, pub updated_at: String,        // ISO times
      #[serde(default, skip_serializing_if = "Option::is_none")]
      pub last_presented_at: Option<String>,
    }

    /// One row of the presentation list (`PresentationSummary` in TS).
    #[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
    #[serde(rename_all = "camelCase")]
    pub struct PresentationSummary {
      pub slug: String, pub title: String,
      pub tags: Vec<String>, pub collections: Vec<String>,
      pub slide_count: u32,
      #[serde(default, skip_serializing_if = "Option::is_none")]
      pub preview_lines: Option<Vec<String>>,
      pub updated_at: String,
      // then, each with #[serde(default, skip_serializing_if = "Option::is_none")], in this order:
      pub last_presented_at: Option<String>, pub corrupt: Option<bool>,
      pub error_message: Option<String>,
    }

Write each field on its own line with its own `///` doc in the real file (the compact layout above
is only to keep the card short).

## Tests
Write first, at the end of content.rs, inside `#[cfg(test)] mod tests` with
`#[allow(clippy::unwrap_used, clippy::expect_used)]`, `use super::*;` and `use serde_json::{Value, json};`.
Copy the code from
`C:\Users\yahuariel\Documents\Code\presenting-app-rs\docs\wire\cards\144-content-types.tests.rs.txt`
exactly (it is part of this card; its helper `round_trip` is reused by card 145, keep it). Names:
- `content_core_slide_and_section_round_trip`: a section with two slides (notes, `dwellMs`, background, verse spans, reference) reads in and writes out unchanged.
- `content_core_deck_item_round_trip`: a song deck, and minimal `presentation` and `bible` decks, round-trip.
- `content_core_presentation_round_trip`: `Presentation` and `PresentationSummary` samples round-trip.

Vectors verified: samples built from `types.ts` lines 514-659 and round-tripped through the reference
types in a scratch crate (`cargo test`, 3 tests green), 2026-12-18. No React test file covers types.
Dry run: shapes + tests compile (cargo test --no-run), 2026-12-18. Card text is over the usual length (types are long); run it
with a large-context executor.

## Port notes
- TS `T[] | undefined` and `T | undefined` -> `Option<T>` with `skip_serializing_if`, so absent stays absent.
- TS `number` that is a whole ms or count -> `u64` / `u32` (no fractions occur in stored files).
- `dwellMs`, `slideCount` are plain numbers on disk, never strings.

## Edits outside the new code
- lib.rs: add `pub mod content;` on the line before `pub mod error;` (keeps `pub mod` lines alphabetical).

## Out of scope
- Song, SongMeta, SongSummary (card 145), any function, Cargo.toml, changing `types.rs`.
