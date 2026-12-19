# Card 027: slide overrides, add, duplicate and delete slides in a presentation
Milestone: M23 (presentation slide CRUD)
Tier: small
Size: large
Crate: presenting-core
Filter: slide_elements::tests::presentation_
Deps: 025 (module, `presentation()` and `slide()` test helpers), 026 (`allocate_unique_id`), 144 (`Presentation`, `Section`, `Slide`)
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\core\src\slide_elements.rs

## Goal

`apply_slide_override_to_presentation`, `add_slide_to_presentation`, `duplicate_slide_in_presentation`
and `delete_slide_from_presentation` return the same presentations and ids as React.

## Read (React, read only, only these lines)

- C:\Users\yahuariel\Documents\Code\presenting-app\src\renderer\render\slide-elements.ts lines 26-44
  (types) and 309-497: `cloneSlide`, `collectPresentationSlideIds`, `applySlideOverrideToPresentation`,
  `addSlideToPresentation`, `duplicateSlideInPresentation`, `deleteSlideFromPresentation`
- C:\Users\yahuariel\Documents\Code\presenting-app\tests\renderer\render\slide-elements.test.ts lines
  152-174

## Rust shape (copy exactly; you write only the function bodies)

Imports of slide_elements.rs must include `use crate::content::{Presentation, Section, Slide};`. Add above
`#[cfg(test)]` (cloning is plain `.clone()`; React's `cloneSlide` gets no function):

    /// How a patch changes a slide's `elements`.
    #[derive(Debug, Clone, Default, PartialEq)]
    pub enum ElementsPatch {
      /// Leave `elements` as they are (field missing in React).
      #[default]
      Keep,
      /// Remove the override so the slide uses the template again (`elements: null` in React).
      Reset,
      /// Replace the override with these elements.
      Set(Vec<LayoutElement>),
    }

    /// Change to apply to one slide (`SlideOverridePatch` in React).
    #[derive(Debug, Clone, Default, PartialEq)]
    pub struct SlideOverridePatch {
      /// Element override change.
      pub elements: ElementsPatch,
      /// New lines; `None` keeps the current lines (`Some(vec![])` sets no lines).
      pub lines: Option<Vec<String>>,
    }

    /// Result of `add_slide_to_presentation` (`AddSlideResult` in React).
    #[derive(Debug, Clone, PartialEq)]
    pub struct AddSlideResult {
      /// Presentation with the new slide.
      pub presentation: Presentation,
      /// Id of the new slide.
      pub new_slide_id: String,
    }

    /// Result of `duplicate_slide_in_presentation` (`DuplicateSlideResult` in React).
    #[derive(Debug, Clone, PartialEq)]
    pub struct DuplicateSlideResult {
      /// Presentation with the copy.
      pub presentation: Presentation,
      /// Id of the copy, `None` when the slide was not found.
      pub duplicated_slide_id: Option<String>,
    }

    /// Result of `delete_slide_from_presentation` (`DeleteSlideResult` in React).
    #[derive(Debug, Clone, PartialEq)]
    pub struct DeleteSlideResult {
      /// Presentation without the slide.
      pub presentation: Presentation,
      /// Slide to select next, `None` when the presentation has no slides.
      pub next_slide_id: Option<String>,
    }

    /// Clone of the presentation where the slide `slide_id` got the patch (`lines` first, then `elements`).
    #[must_use]
    pub fn apply_slide_override_to_presentation(presentation: &Presentation, slide_id: &str,
      patch: &SlideOverridePatch) -> Presentation

    /// Insert a blank slide (`lines` = `["Slide <total + 1>"]`, id `slide-N` with the first free N among all
    /// slide ids) right after `after_slide_id`; an empty, missing or unknown id appends to the last section.
    /// No sections: create `sec-1` / label `Slide 1` / type `intro` holding the new slide.
    #[must_use]
    pub fn add_slide_to_presentation(presentation: &Presentation, after_slide_id: Option<&str>) -> AddSlideResult

    /// Copy slide `slide_id` right after itself with id `<slide_id>-copy-N` (first free N among all slide
    /// ids); unknown id: unchanged clone and `None`. Only the first matching slide is copied.
    #[must_use]
    pub fn duplicate_slide_in_presentation(presentation: &Presentation, slide_id: &str) -> DuplicateSlideResult

    /// Remove the slide and every section left without slides. With at most 1 slide, or an unknown id,
    /// nothing changes (even empty sections stay) and `next_slide_id` is the first slide (`None` if none).
    /// Otherwise `next_slide_id` is the remaining slide at `min(deleted flat index, remaining - 1)`.
    #[must_use]
    pub fn delete_slide_from_presentation(presentation: &Presentation, slide_id: &str) -> DeleteSlideResult

## Tests

Write first, inside the existing `mod tests`. Reuse `presentation()` (sec-1 `Intro`, slides `slide-1`,
`slide-2`; `slide-2` has one element `custom-box`) and `slide(json)` from card 025. Add:

    fn ids(p: &Presentation) -> Vec<Vec<String>> {   // slide ids per section
      p.sections.iter().map(|s| s.slides.iter().map(|sl| sl.id.clone()).collect()).collect()
    }
    fn grid(rows: &[&[&str]]) -> Vec<Vec<String>> {
      rows.iter().map(|r| r.iter().map(|s| s.to_string()).collect()).collect()
    }
    fn two_sections() -> Presentation {   // presentation() + section sec-2 / Body / verse with slide-3 (lines ["B"])
      let mut deck = presentation();
      let body = serde_json::json!({ "id": "sec-2", "label": "Body", "type": "verse",
        "slides": [{ "id": "slide-3", "lines": ["B"] }] });
      deck.sections.push(serde_json::from_value(body).unwrap());
      deck
    }

Below `ids(..)` is written as `[[..],[..]]` (sections of slide ids).

- `presentation_apply_override_sets_resets_and_keeps`: `Set(slide-2's elements)` + lines `["A","B"]` on
  `slide-1` -> its lines `["A","B"]`, elements `Some(those)`; the input still has lines `["Welcome Home",
  "Grace & Peace"]`. `Reset` on `slide-2` -> `elements == None` and `has_slide_element_override` false; the input
  still has 1 element. Default patch -> result equals the input. `lines: Some(vec![])` -> empty lines. Unknown
  slide id -> result equals the input
- `presentation_add_slide_after_given_slide_or_at_end`: `presentation()`: after `slide-1` -> `[[slide-1, slide-3,
  slide-2]]`, id `slide-3`, new slide lines `["Slide 3"]`; after `"nope"`, `None`, `Some("")` -> `[[slide-1, slide-2,
  slide-3]]`, id `slide-3`; input still 2 slides
- `presentation_add_slide_ids_sections_and_empty_deck`: ids `slide-1, slide-2, slide-1-x, slide-3` (push the last
  two as slides of sec-1) + after `slide-3` -> `[[slide-1, slide-2, slide-1-x, slide-3, slide-4]]`, id `slide-4`,
  lines `["Slide 5"]`. `two_sections()` after `slide-2` -> `[[slide-1, slide-2, slide-4],[slide-3]]`; with `None` ->
  `[[slide-1, slide-2],[slide-3, slide-4]]` and the new slide's lines `["Slide 4"]`. No sections + `Some("x")` ->
  id `slide-1`, one section `sec-1` / `Slide 1` / type `intro` with one slide, lines `["Slide 1"]`
- `presentation_duplicate_slide_after_itself`: `slide-2` -> `[[slide-1, slide-2, slide-2-copy-1]]`, id
  `slide-2-copy-1`, copy has lines `["Point 1"]` and the same elements; unknown id -> `None` and result equals the
  input; with an extra slide `slide-2-copy-1` at the end of sec-1 -> `[[slide-1, slide-2, slide-2-copy-2,
  slide-2-copy-1]]`, id `slide-2-copy-2`; `two_sections()` + `slide-3` -> `[[slide-1, slide-2],[slide-3,
  slide-3-copy-1]]`
- `presentation_delete_slide_and_pick_next`: `two_sections()`: delete `slide-1` -> `[[slide-2],[slide-3]]`, next
  `slide-2`; `slide-2` -> `[[slide-1],[slide-3]]`, next `slide-3`; `slide-3` -> `[[slide-1, slide-2]]` (section
  `sec-2` gone, 1 section left), next `slide-2`; input keeps 2 sections
- `presentation_delete_guards_and_drops_empty_sections`: `two_sections()` + `"nope"` -> result equals input, next
  `slide-1`. Presentation with only `slide-1` + delete `slide-1` -> unchanged, next `slide-1`. `presentation()` plus
  an empty section `sec-e` (label `E`, type `tag`, no slides): delete `slide-1` -> `[[slide-2]]`; delete `"nope"`
  -> section ids stay `["sec-1","sec-e"]`. Presentation with no sections + any id -> next `None`

Vectors verified: React test file green (`Tests  5 passed (5)`); all other values computed by bundling
slide-elements.ts with esbuild and running it on node 26 (script `...\scratchpad\writerB\pres_vec.ts`, output
`pres_vec.txt`), 2026-12-18.
Dry run: shapes + tests compile (cargo test --no-run), 2026-12-18; reference bodies passed 6/6.

## Port notes

- Slide-id uniqueness uses ALL slide ids of the presentation, collected before changes; `allocate_unique_id`
  comes from card 026.
- `after_slide_id` is falsy for `None` and `Some("")`; the first section holding it wins.
- Delete drops every section with no slides after deletion, including ones that were already empty; the guard
  path (<= 1 slide or unknown id) returns the presentation untouched.
- Next slide after delete: `remaining[min(deleted_flat_index, remaining.len() - 1)]`, flat order = sections in order.
- `Section.section_type` is TS `type`; the new section uses `"intro"`.

## Edits outside the new code

- None.

## Out of scope

- Element-level functions (cards 025, 026), UI code, store wiring, `content.rs`.
