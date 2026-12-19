# Card 025: which layout elements a slide shows (own override or template)
Milestone: M23 (per-slide element override)
Tier: small
Size: large
Crate: presenting-core
Filter: slide_elements::tests::resolve_
Deps: 144 (`crate::content::{Slide, Presentation}`; `Slide.elements: Option<Vec<LayoutElement>>`; derives Debug, Clone, PartialEq, Serialize, Deserialize)
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\core\src\slide_elements.rs (new)
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\core\src\lib.rs

## Goal

`has_slide_element_override` and `resolve_slide_elements` return what React returns; the clone helpers
`cloneLayoutElement(s)` are just `.clone()` / `.to_vec()` in Rust and get no function.

## Read (React, read only, only these lines)

- C:\Users\yahuariel\Documents\Code\presenting-app\src\renderer\render\slide-elements.ts lines 62-98:
  `cloneLayoutElement(s)`, `hasSlideElementOverride`, `resolveSlideElements`
- C:\Users\yahuariel\Documents\Code\presenting-app\tests\renderer\render\slide-elements.test.ts lines
  22-91 (fixture and the two resolve tests)

## Rust shape (copy exactly; you write only the function bodies)

    //! presenting_core::slide_elements -- Per-slide layout element resolution, editing and slide CRUD.
    //! Layer: core  Rank: 1  (uses content, types, geometry; pure, immutable helpers)
    //! Invariant: helpers never mutate their inputs; fractional coordinates stay inside [0, 1].

    use crate::content::Slide;
    use crate::types::{LayoutElement, Template};

    /// True when the slide has a non-empty `elements` list (`hasSlideElementOverride`).
    #[must_use]
    pub fn has_slide_element_override(slide: Option<&Slide>) -> bool

    /// Editable elements of a slide: a clone of its own `elements` when it has an override, otherwise a
    /// clone of `template.elements` (`resolveSlideElements`).
    #[must_use]
    pub fn resolve_slide_elements(slide: Option<&Slide>, template: &Template) -> Vec<LayoutElement>

## Tests

Write first, at the end of slide_elements.rs, inside `#[cfg(test)] mod tests` with
`#[allow(clippy::unwrap_used, clippy::expect_used)]`, `use super::*;` and
`use crate::types::default_template;`. Helpers (cards 026 and 027 reuse them):

    fn presentation() -> Presentation {   // add `Presentation` to the `use crate::content::...` line
      serde_json::from_value(serde_json::json!({
        "schemaVersion": 1, "slug": "sunday-sermon", "title": "Sunday Sermon",
        "tags": ["Sermon"], "collections": ["Teaching"],
        "createdAt": "2026-12-14T00:00:00.000Z", "updatedAt": "2026-12-14T00:00:00.000Z",
        "sections": [{ "id": "sec-1", "label": "Intro", "type": "intro", "slides": [
          { "id": "slide-1", "lines": ["Welcome Home", "Grace & Peace"] },
          { "id": "slide-2", "lines": ["Point 1"], "elements": [
            { "id": "custom-box", "type": "shape", "x": 0.1, "y": 0.2, "w": 0.8, "h": 0.6, "z": 1,
              "fill": "rgba(13, 11, 8, 0.72)", "radius": 16, "style": {} } ] } ] }]
      }))
      .unwrap()
    }
    fn slide(json: serde_json::Value) -> Slide { serde_json::from_value(json).unwrap() }

- `resolve_template_elements_when_slide_has_no_override`: `plain = slide(json!({"id":"slide-1","lines":["Hello"]}))`;
  `has_slide_element_override(Some(&plain))` false and `(None)` false; `resolved =
  resolve_slide_elements(Some(&plain), &default_template())` has `template.elements.len()` items and
  `resolved[0].id == template.elements[0].id`; after `resolved[0].x = 0.42` and `resolved[0].style.font_size =
  Some(99.0)` the template still has `elements[0].x == 0.08` and `style.font_size == Some(64.0)`;
  `resolve_slide_elements(None, &template) == template.elements`
- `resolve_per_slide_override_when_present`: `presentation().sections[0].slides[1]` has an override
  (true); resolved has 1 element with id `custom-box`, equal to the slide's own `elements`
- `resolve_empty_override_list_counts_as_no_override`: `slide(json!({"id":"s","lines":[],"elements":[]}))` ->
  has override false, resolves to `template.elements`

Vectors verified: `& "$env:APPDATA\fnm\node-versions\v26.13.1\installation\node.exe" node_modules/vitest/vitest.mjs run tests/renderer/render/slide-elements.test.ts`
(`Tests  5 passed (5)`), 2026-12-18; the empty-list case follows `Array.isArray(...) && length > 0`.
Dry run: shapes + tests compile (cargo test --no-run), 2026-12-18; reference bodies passed 3/3.

## Port notes

- `Boolean(slide && Array.isArray(slide.elements) && slide.elements.length > 0)` ->
  `slide.is_some_and(|s| s.elements.as_ref().is_some_and(|e| !e.is_empty()))`.
- The React tests also call `applySlideOverrideToPresentation` here; that is card 027, not this card.
- `LayoutElement` and `Template` already exist in `crate::types` (derive `Clone`): do not redefine them.

## Edits outside the new code

- lib.rs: add `pub mod slide_elements;` before the line `pub mod slug;` (alphabetical order).

## Out of scope

- Element creation, duplication, lock, visibility (card 026), presentation slide CRUD (card 027).
