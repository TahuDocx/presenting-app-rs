# Card 145: content types SongMeta, Song, SongSummary
Milestone: M3 (`core::content`: song types)
Tier: small
Size: large
Crate: presenting-core
Filter: content::tests::content_song_
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\core\src\content.rs

Needs card 144 done (it created content.rs). Do not change anything it wrote except the `use` lines.

## Goal
`SongMeta`, `Song`, `SongSummary` exist with the exact JSON shape of presenting-app `song.json`,
including `lastBackground` that can be absent, `null`, or a value.

## Read (React, read only, only these lines)
- C:\Users\yahuariel\Documents\Code\presenting-app\src\shared\types.ts lines 555-594: `SongMeta`, `Song`, `SongSummary`
- C:\Users\yahuariel\Documents\Code\presenting-app-rs\docs\wire\cards\145-song-types.tests.rs.txt: this card's tests (all of it)

## Rust shape (copy exactly; types only)
Replace the two `use` lines at the top of content.rs with:

    use std::collections::BTreeMap;
    use serde::{Deserialize, Deserializer, Serialize};

Add after `PresentationSummary`, before `#[cfg(test)]`. Every `pub` item and field needs a `///`
line; write each field on its own line with its own doc (the compact layout below is only to keep
the card short).

    /// Absent keeps `None`; JSON `null` becomes `Some(None)`; a value becomes `Some(Some(v))`.
    ///
    /// # Errors
    /// Returns the inner `T` deserializer error when the value is present but not a valid `T`.
    fn double_option<'de, T, D>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
    where T: Deserialize<'de>, D: Deserializer<'de>

(body: `Option::<T>::deserialize(deserializer).map(Some)`)

Every `Option` field below carries `#[serde(default, skip_serializing_if = "Option::is_none")]`
unless a different attribute is shown.

    /// `song.json` contents (`SongMeta` in TS).
    #[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
    #[serde(rename_all = "camelCase")]
    pub struct SongMeta {
      pub schema_version: u32, pub slug: String, pub title: String,
      pub author: Option<String>, pub ccli: Option<String>, pub key: Option<String>,
      pub copyright: Option<String>, pub transpose: Option<i32>, pub capo: Option<i32>,
      pub tags: Vec<String>, pub collections: Vec<String>,   // no attribute (required)
      pub default_template: Option<String>,
      pub arrangement: Option<Vec<String>>,   // Section labels in play order.
      /// Last background used: absent = never set, `null` = cleared.
      #[serde(default, deserialize_with = "double_option", skip_serializing_if = "Option::is_none")]
      pub last_background: Option<Option<BackgroundSpec>>,
      /// Per-slide backgrounds keyed `"<section label>#<1-based slide index>"`.
      pub slide_backgrounds: Option<BTreeMap<String, BackgroundSpec>>,
      pub last_presented_at: Option<String>,   // ISO time the song last went live.
      pub max_lines_per_slide: Option<u32>,
      pub section_types: Option<BTreeMap<String, String>>,   // Explicit section type per label.
    }

    /// A stored song: every `SongMeta` field (same names, same order, same attributes, no flatten)
    /// followed by the two fields below.
    #[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
    #[serde(rename_all = "camelCase")]
    pub struct Song {
      /* the 18 SongMeta fields, copied */
      pub lyrics_raw: String,        // Raw `lyrics.txt` text.
      pub sections: Vec<Section>,    // Parsed sections.
    }

    /// One row of the song list (`SongSummary` in TS).
    #[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
    #[serde(rename_all = "camelCase")]
    pub struct SongSummary {
      pub slug: String, pub title: String,                       // required
      pub author: Option<String>, pub key: Option<String>, pub ccli: Option<String>,
      pub tags: Vec<String>, pub collections: Vec<String>,       // required
      pub slide_count: u32,                                      // required
      pub last_presented_at: Option<String>, pub corrupt: Option<bool>,
      pub error_message: Option<String>,
    }

## Tests
Write first, inside the existing `mod tests` of content.rs (use its `round_trip` helper from card 144; do
not touch the existing tests). Copy the code from
`C:\Users\yahuariel\Documents\Code\presenting-app-rs\docs\wire\cards\145-song-types.tests.rs.txt`
exactly (it is part of this card). Names:
- `content_song_round_trip_and_last_background_null`: a full song with `lastBackground: null`, two slide backgrounds, `maxLinesPerSlide`
  and `sectionTypes` round-trips (`last_background == Some(None)`); a minimal song has `last_background == None`.
- `content_song_summary_round_trip`: a corrupt `SongSummary` sample round-trips.

Vectors verified: samples built from `types.ts` lines 555-594 (the slideBackgrounds values come from
`tests/renderer/lib/lyrics.test.ts` lines 282-293) and round-tripped through the reference types in a
scratch crate (`cargo test`, 2 tests green), 2026-12-18.
Dry run: shapes + tests compile (cargo test --no-run), 2026-12-18.

## Port notes
- `lastBackground?: BackgroundSpec | null` has three states; use `Option<Option<_>>` with the given `double_option`.
- Output key order follows the Rust field order; JSON equality in the tests ignores order.
- `Record<string, T>` -> `BTreeMap<String, T>` (sorted keys; order is not significant on disk).

## Edits outside the new code
- None (lib.rs already has `pub mod content;` from card 144).

## Out of scope
- `SongListResult`, `SaveSongInput`, `CreateSongInput` and other inputs, any function, Cargo.toml.
