# Card 031: presentation to deck item, Quick Slide content
Milestone: M23.2 (Presentations: deck conversion and Quick Slide builder)
Tier: small
Size: large
Crate: presenting-core
Filter: presentations::tests::deck_
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\core\src\presentations.rs (new)
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\core\src\lib.rs

Needs card 144 done (`crates/core/src/content.rs`: `DeckItem`, `Presentation`, `Section`, `Slide`).
Read `content.rs` first and use its exact field and enum names; the tests below read results as JSON, so
they do not depend on those names.

## Goal

`presentation_to_deck_item` and `build_quick_slide_content` give the same results as the React functions.

## Read (React, read only, only these lines)

- C:\Users\yahuariel\Documents\Code\presenting-app\src\renderer\model\data\presentations.ts lines 24-31: `QuickSlideInput`
- C:\Users\yahuariel\Documents\Code\presenting-app\src\renderer\model\data\presentations.ts lines 53-97: `presentationToDeckItem`, `buildQuickSlideContent`
- C:\Users\yahuariel\Documents\Code\presenting-app\tests\renderer\lib\presentations.test.ts lines 17-61: the first two tests

## Rust shape (copy exactly; you write only the function bodies)

    //! core::presentations -- Pure Presentation helpers: deck conversion, Quick Slide builder, tag/collection filters.
    //! Layer: core  Rank: 2 (imports core::content and core::types)
    //! Invariant: helpers never mutate their input; filtering and tag/collection matching are case-insensitive.

    use crate::content::{DeckItem, Presentation};
    use crate::types::SlideContent;

    /// Title and body typed into the Quick Slide dialog.
    #[derive(Debug, Clone, Copy)]
    pub struct QuickSlideInput<'a> {
      /// Optional title line.
      pub title: &'a str,
      /// Multi-line body text.
      pub body: &'a str,
    }

    /// Convert a stored `Presentation` into a renderable `DeckItem`: id `presentation:<slug>`, the
    /// presentation kind, the same title and sections, every optional field `None`.
    #[must_use]
    pub fn presentation_to_deck_item(presentation: &Presentation) -> DeckItem

    /// Build the `SlideContent` shown by Quick Slide. `now_epoch_ms` is `Date.now()`, passed in so the
    /// function stays pure; the id is `quick-slide-` plus `now_epoch_ms` in lowercase base 36.
    #[must_use]
    pub fn build_quick_slide_content(input: &QuickSlideInput<'_>, now_epoch_ms: u64) -> SlideContent

Private helper you add below them (not `pub`): `fn to_base36(value: u64) -> String` (`0` gives `"0"`).

## Tests

Write first, in `presentations.rs`, inside `#[cfg(test)] mod tests` with
`#[allow(clippy::unwrap_used, clippy::expect_used)]`, `use super::*;`, `use serde_json::json;`.
Helper: `fn quick(title: &str, body: &str, now: u64) -> serde_json::Value` =
`serde_json::to_value(build_quick_slide_content(&QuickSlideInput { title, body }, now)).unwrap()`.

- `deck_converts_presentation_preserving_sections`: `let input = json!({"schemaVersion":1,"slug":"sunday-sermon",
  "title":"Sunday Sermon","tags":["Sermon"],"collections":["Sermons"],"createdAt":"2026-12-13T00:00:00.000Z",
  "updatedAt":"2026-12-13T00:00:00.000Z","sections":[{"id":"sec-1","label":"Title","type":"intro","slides":
  [{"id":"s1","lines":["For God So Loved","John 3:16"]}]}]})`; parse it with `serde_json::from_value::<Presentation>`;
  `deck = serde_json::to_value(presentation_to_deck_item(&p)).unwrap()`; assert `deck["kind"] == "presentation"`,
  `deck["id"] == "presentation:sunday-sermon"`, `deck["title"] == "Sunday Sermon"`, `deck["sections"] == input["sections"]`,
  `deck["sections"][0]["slides"][0]["lines"] == json!(["For God So Loved","John 3:16"])`; for each key in
  `["author","key","ccli","copyright","arrangement"]` `deck.get(key).is_none()`
- `deck_quick_slide_from_title_and_multiline_body`:
  `quick("Welcome Home", "Coffee & fellowship after service\n\nNursery is open in Room 104", 1_766_000_000_000)` ==
  `json!({"id":"quick-slide-mjaeswzk","title":"Welcome Home","sectionLabel":"Quick Slide","sectionType":"other",
  "slideNumber":1,"totalSlides":1,"lines":["Welcome Home","Coffee & fellowship after service","Nursery is open in Room 104"]})`
- `deck_quick_slide_body_only_blank_and_crlf` (field `lines` / `title` / `id` of each result):
  `quick("   ", "Line 1\nLine 2", 0)` -> lines `["Line 1","Line 2"]`, title `"Line 1"`, id `"quick-slide-0"`;
  `quick("", "", 35)` -> lines `[]`, title `"Quick Slide"`, id `"quick-slide-z"`;
  `quick("  T  ", "A\r\n  B  \r\n\r\n", 36)` -> lines `["T","A","B"]`, title `"T"`, id `"quick-slide-10"`;
  `quick("", " \n \n", 1296)` -> lines `[]`, id `"quick-slide-100"`

Vectors verified: `& "$env:APPDATA\fnm\node-versions\v26.13.1\installation\node.exe" node_modules/vitest/vitest.mjs run tests/renderer/lib/presentations.test.ts`
-> `Tests  3 passed (3)`; the extra values (ids from `Date.now` set to 1766000000000, 0, 35, 36, 1296; CRLF and blank cases)
come from `presentations.ts` bundled with esbuild
(`node.exe node_modules/esbuild/bin/esbuild src/renderer/model/data/presentations.ts --bundle --platform=node --format=cjs --outfile=<scratch>.js`)
and called with `Date.now` overridden, 2026-12-18; reference Rust bodies gave 0 mismatches.
Dry run: shapes + tests compile (cargo test --no-run), 2026-12-18 (stand-in `content.rs` written from the naming rule).

## Port notes

- `split(/\r?\n/)` then `trim()`: split on `'\n'` and `trim()` each piece (trim also removes the `\r`).
- `trimmed_title ? [title, ...body] : body`: an empty trimmed title adds no title line.
- Title falls back to the first body line, then to `"Quick Slide"` (JS `||` treats `""` as missing).
- `SlideContent` here is `crate::types::SlideContent` (all its optional fields are `Option`): set `title`,
  `section_label`, `section_type`, `slide_number`, `total_slides` to `Some(..)`, the rest `..SlideContent::default()`.
- `Date.now().toString(36)`: lowercase digits `0-9a-z`; 1766000000000 gives `mjaeswzk`.
- `presentationToDeckItem` deep-copies slides and elements; in Rust `presentation.sections.clone()` is enough.

## Edits outside the new code

- `C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\core\src\lib.rs`: add `pub mod presentations;` keeping the `pub mod` lines in alphabetical order.

## Out of scope

- Tag, collection, and filter helpers (card 032), IPC wrappers in `presentations.ts`, Cargo.toml.
