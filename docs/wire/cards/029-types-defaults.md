# Card 029: default Stage and Confidence layouts
Milestone: M2 (shared defaults; Stage / Confidence displays)
Tier: small
Size: large
Crate: presenting-core
Filter: types::tests::defaults_
Deps: none
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\core\src\types.rs

## Goal

`default_stage_layout()` and `default_confidence_layout()` equal React `DEFAULT_STAGE_LAYOUT` and
`DEFAULT_CONFIDENCE_LAYOUT`, and `ConfidenceLayout` exists as a camelCase JSON struct.

Already in Rust (checked 2026-12-18, nothing to do): `DEFAULT_TEMPLATE` = `types::default_template()`,
`createInitialOutputState` = `types::create_initial_output_state(..)`, `DEFAULT_WORKSPACE_LAYOUT` =
`settings::WorkspaceLayout::default()`, `DEFAULT_TEMPLATES_MAP` = `settings::DefaultTemplates::default()`.

## Read (React, read only, only these lines)

- C:\Users\yahuariel\Documents\Code\presenting-app\src\shared\types.ts lines 709-722 (`StageItem`, exists as
  `types::StageItem`), 735-808 (`StageLayout`, `DEFAULT_STAGE_LAYOUT`, `ConfidenceLayout`,
  `DEFAULT_CONFIDENCE_LAYOUT`)

## Rust shape (copy exactly; you write only the function bodies)

Add above `#[cfg(test)]` in types.rs (`StageLayout`, `StageItem`, `StageItemKind` already exist there):

    /// Confidence Display layout (`ConfidenceLayout` in TS).
    #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
    #[serde(rename_all = "camelCase")]
    pub struct ConfidenceLayout {
      /// On-disk schema version.
      pub schema_version: u32,
      /// Stable layout id.
      pub id: String,
      /// Display name.
      pub name: String,
      /// CSS background colour.
      pub background_color: String,
      /// Show the header row.
      pub show_header: bool,
      /// Show song title and key.
      pub show_song_meta: bool,
      /// Show the slide counter.
      pub show_slide_counter: bool,
      /// Show the timer.
      pub show_timer: bool,
      /// Show the next-slide preview.
      pub show_next: bool,
      /// Font size of the current slide, in pixels.
      pub current_font_size: f64,
      /// Font size of the next slide, in pixels.
      pub next_font_size: f64,
      /// Reserved for ChordPro chords above lyrics.
      pub show_chords: bool,
    }

    /// Default Stage Display layout (`DEFAULT_STAGE_LAYOUT`): id `default-stage`, name `Default Stage`,
    /// schema version 1, 6 items in the order current, next, clock, countdown, timer, message; every
    /// optional `StageItem` field not in the test JSON is `None`.
    #[must_use]
    pub fn default_stage_layout() -> StageLayout

    /// Default Confidence Display layout (`DEFAULT_CONFIDENCE_LAYOUT`), values as in the test JSON.
    #[must_use]
    pub fn default_confidence_layout() -> ConfidenceLayout

## Tests

Write first, inside the existing `mod tests` of types.rs (it has `use serde_json::{Value, json};`). The JSON
contains `"#`, so write it as `r##"..."##`. Build the expectation with `serde_json::from_str` into the typed
struct and compare structs (`assert_eq!(default_x(), want)`), never compare `Value`s (`96` vs `96.0`).

- `defaults_stage_layout_matches_react`: `want: StageLayout` from
  `{"schemaVersion":1,"id":"default-stage","name":"Default Stage","items":[{"id":"stage-current","kind":"current","x":0.025,"y":0.037,"w":0.608,"h":0.563},{"id":"stage-next","kind":"next","x":0.654,"y":0.037,"w":0.321,"h":0.563},{"id":"stage-clock","kind":"clock","x":0.025,"y":0.637,"w":0.296,"h":0.193,"label":"CLOCK"},{"id":"stage-countdown","kind":"countdown","x":0.342,"y":0.637,"w":0.291,"h":0.193,"label":"COUNTDOWN"},{"id":"stage-timer","kind":"timer","x":0.654,"y":0.637,"w":0.321,"h":0.193,"label":"ELAPSED TIMER"},{"id":"stage-message","kind":"message","x":0.025,"y":0.863,"w":0.95,"h":0.1,"label":"SPEAKER CUE"}]}`;
  `default_stage_layout() == want`, 6 items; serialized `items[0].kind == "current"`, `items[0]` has no `label`
  key, `items[5].label == "SPEAKER CUE"`
- `defaults_confidence_layout_matches_react`: `want: ConfidenceLayout` from
  `{"schemaVersion":1,"id":"default","name":"Default Confidence","backgroundColor":"#000000","showHeader":true,"showSongMeta":true,"showSlideCounter":true,"showTimer":true,"showNext":true,"currentFontSize":96,"nextFontSize":48,"showChords":false}`;
  `default_confidence_layout() == want`; serialized `backgroundColor == "#000000"`, `currentFontSize == 96.0`,
  `showChords == false`

Vectors verified: JSON printed by bundling `shared/types.ts` with esbuild and running it on node 26
(script `...\scratchpad\writerB\def_vec.ts`: `JSON.stringify(DEFAULT_STAGE_LAYOUT)` and
`JSON.stringify(DEFAULT_CONFIDENCE_LAYOUT)`), 2026-12-18; `tests/main/services/stage-layouts.test.ts` and
`confidence-layouts.test.ts` use these constants.
Dry run: shapes + tests compile (cargo test --no-run), 2026-12-18; reference bodies passed 2/2.

## Port notes

- TS `number` is `f64` here (font sizes 96 and 48 become `96.0`, `48.0`); `schemaVersion` is `u32`.
- `StageItem` fields `text`, `fill`, `border_color`, `radius`, `style` stay `None`; `label` is `Some(..)` only
  for clock, countdown, timer and message.
- Write the 6 items with a small local closure or helper to avoid 6 long struct literals.

## Edits outside the new code

- None.

## Out of scope

- The defaults that already exist (see Goal), loading or saving layout files, UI code.
