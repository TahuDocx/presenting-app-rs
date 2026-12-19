# Card 019: ordered sections, deck jump targets, arrangement metadata
Milestone: M2 (group-colors: section ordering and remote metadata)
Tier: small
Size: large
Crate: presenting-core
Filter: group_colors::tests::ordered_
Deps: 144 and 145 (`crate::content::{DeckItem, Section}` from 144, `Song` from 145); field names follow the snake_case rule, `Section.section_type` has `#[serde(rename = "type")]`
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\core\src\group_colors.rs

## Goal

`resolve_ordered_sections`, `build_output_deck_sections`, `build_output_deck_arrangement` and
`section_color_css` give the same results as React `group-colors.ts`.

## Read (React, read only, only these lines)

- C:\Users\yahuariel\Documents\Code\presenting-app\src\renderer\render\group-colors.ts lines 75-174:
  `getSectionColorVar`, `resolveOrderedSections`, `buildOutputDeckSections`, `buildOutputDeckArrangement`
- C:\Users\yahuariel\Documents\Code\presenting-app\tests\renderer\render\group-colors.test.ts lines 250-301:
  the three `buildOutputDeckArrangement` tests

## Rust shape (copy exactly; you write only the function bodies)

Add to the top of group_colors.rs (after `use serde::...`):

    use crate::content::{DeckItem, Section, Song};
    use crate::types::{OutputArrangementSection, OutputDeckArrangement, OutputDeckSection};

Add above `#[cfg(test)]`:

    /// CSS colour of a section type (`getSectionColorVar`): the trimmed custom colour, else `var(<token>)`.
    #[must_use]
    pub fn section_color_css(type_id: &str, registry: &[SectionTypeDef]) -> String

    /// Sections in arrangement order. No or empty `deck.arrangement`: every section in deck order.
    /// Else each entry picks the first section whose id equals the entry exactly, otherwise the first
    /// whose label lowercased equals the entry trimmed and lowercased; unmatched entries are skipped;
    /// one section may appear several times.
    #[must_use]
    pub fn resolve_ordered_sections(deck: &DeckItem) -> Vec<&Section>

    /// One jump target per non-empty section of the ordered deck. `index` is the flat index of the
    /// section's first slide, `active` is true when `active_slide_index` is inside the section's slide
    /// range. `None` deck gives an empty list.
    #[must_use]
    pub fn build_output_deck_sections(
      deck: Option<&DeckItem>,
      section_types: &[SectionTypeDef],
      active_slide_index: Option<usize>,
    ) -> Vec<OutputDeckSection>

    /// Arrangement metadata for remotes; `None` for no song or a song without sections.
    /// `read_only` true gives `read_only: Some(true)`, false gives `None`.
    #[must_use]
    pub fn build_output_deck_arrangement(
      song: Option<&Song>,
      section_types: &[SectionTypeDef],
      read_only: bool,
    ) -> Option<OutputDeckArrangement>

## Tests

Write first, inside the existing `mod tests` of group_colors.rs (it already has
`#[allow(clippy::unwrap_used, clippy::expect_used)]`, `use super::*;` and a helper
`def(id, label, token, custom)`). Add these helpers (they are reused by cards 020 and 021):

    fn sample_deck() -> DeckItem {
      serde_json::from_value(serde_json::json!({
        "id": "deck-1", "kind": "song", "title": "Sample Song", "copyright": "Public Domain",
        "sections": [
          { "id": "sec-v1", "label": "Verse 1", "type": "verse", "slides": [
            { "id": "s1", "lines": ["Line 1", "Line 2"] },
            { "id": "s2", "lines": ["Line 3", "Line 4"] } ] },
          { "id": "sec-c", "label": "Chorus", "type": "chorus", "slides": [
            { "id": "s3", "lines": ["Chorus line"] } ] },
          { "id": "sec-b", "label": "Bridge", "type": "bridge", "slides": [
            { "id": "s4", "lines": ["Bridge line"] } ] }
        ]
      }))
      .unwrap()
    }
    /// `sample_deck` plus an empty section `sec-e` inserted at position 2.
    fn gappy_deck() -> DeckItem {
      let mut deck = sample_deck();
      let empty = serde_json::json!({ "id": "sec-e", "label": "Empty", "type": "tag", "slides": [] });
      deck.sections.insert(2, serde_json::from_value(empty).unwrap());
      deck
    }
    fn jump_types() -> Vec<SectionTypeDef> {   // verse has a custom colour
      vec![def("verse", "Verse", "--section-verse", Some("#112233")),
           def("other", "Other", "--section-other", None)]
    }
    fn sample_song() -> Song {
      serde_json::from_value(serde_json::json!({
        "schemaVersion": 1, "slug": "amazing-grace", "title": "Amazing Grace",
        "tags": [], "collections": [], "lyricsRaw": "",
        "sections": [
          { "id": "sec-1", "label": "Verse 1", "type": "verse", "slides": [{ "id": "s1", "lines": ["Line 1"] }] },
          { "id": "sec-2", "label": "Chorus", "type": "chorus", "slides": [{ "id": "s2", "lines": ["Line 2"] }] }
        ]
      }))
      .unwrap()
    }

Set `deck.arrangement = Some(vec![...String])` in tests that need one. Tests (ids = `section.id`):

- `ordered_css_uses_custom_or_var`: with `jump_types()`: `"verse"` -> `"#112233"`, `"chorus"` ->
  `"var(--section-other)"`; with `&[]`: `"verse"` -> `"var(--section-verse)"`
- `ordered_sections_follow_deck_order_without_arrangement`: `gappy_deck()` ids ==
  `["sec-v1","sec-c","sec-e","sec-b"]`; same after `arrangement = Some(vec![])`
- `ordered_sections_follow_arrangement_by_id_or_label`: arrangement
  `["sec-c"," verse 1 ","sec-c","nope"]` -> ids `["sec-c","sec-v1","sec-c"]`
- `ordered_jump_targets_empty_without_deck`: `None` deck -> empty vec
- `ordered_jump_targets_skip_empty_sections_and_mark_active`: `gappy_deck()`, `jump_types()`. Three
  entries, `(index, label, type, colorCss)`: `(0,"Verse 1","verse","#112233")`,
  `(2,"Chorus","chorus","var(--section-other)")`, `(3,"Bridge","bridge","var(--section-other)")`.
  `active` flags: slide `Some(0)` -> `[true,false,false]`; `Some(2)` -> `[false,true,false]`;
  `None` -> all false
- `ordered_jump_targets_follow_arrangement_repeats`: `gappy_deck()`, arrangement
  `["sec-c","Verse 1","sec-c"]`, `jump_types()`: entries `(0,"Chorus")`, `(1,"Verse 1")`,
  `(3,"Chorus")` with colours `var(--section-other)`, `#112233`, `var(--section-other)`; active
  `Some(3)` -> `[false,false,true]`; active `Some(0)` -> `[true,false,false]`
- `ordered_deck_arrangement_none_for_missing_or_empty_song`: `None` -> `None`; `sample_song()` with
  `sections.clear()` -> `None` (types = `default_section_types()`)
- `ordered_deck_arrangement_canonical_order_without_custom`: `sample_song()`, read_only false ->
  slug `amazing-grace`, title `Amazing Grace`, available `[("Verse 1","verse","var(--section-verse)"),
  ("Chorus","chorus","var(--section-chorus)")]`, order `["Verse 1","Chorus"]`,
  `has_custom_arrangement` false, `read_only` `None`
- `ordered_deck_arrangement_custom_order_and_read_only`: `song.arrangement =
  Some(["Chorus","Verse 1","Chorus"])`, read_only true -> order is that list, `has_custom_arrangement`
  true, `read_only == Some(true)`, 2 available sections; with `Some(vec![])` and false -> order
  `["Verse 1","Chorus"]`, `has_custom_arrangement` false

Vectors verified: React test file green (`Tests  16 passed (16)`) and the `resolveOrderedSections` /
`buildOutputDeckSections` values computed by bundling group-colors.ts with esbuild and running it on
node 26 (script `...\scratchpad\writerB\gc_vec.ts`), 2026-12-18.
Dry run: shapes + tests compile (cargo test --no-run), 2026-12-18; reference bodies passed 9/9.

## Port notes

- Id match is exact and untrimmed; label match is `entry.trim().to_lowercase()` against
  `label.to_lowercase()`; the id search runs over all sections before the label search.
- `index`/range math in `usize`; convert with `u32::try_from(start).unwrap_or(u32::MAX)` (no `as`).
- Empty sections add no entry but still advance the running start index (by 0).
- JS `deck.arrangement.length === 0` and a missing arrangement both mean "use deck order".
- `Section.section_type` is TS `type`; copy it as is into `OutputDeckSection.section_type`.

## Edits outside the new code

- None (group_colors.rs already is `pub mod group_colors;`).

## Out of scope

- `buildFlatDeckSlides` (card 020), `computeNextSlideAction` (card 021), editing `content.rs`,
  `types.rs` or `lib.rs`.
