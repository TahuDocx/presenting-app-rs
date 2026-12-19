# Card 032: presentation tags, collections, filters
Milestone: M23.2 (Presentations: tag and collection lists, list filter)
Tier: small
Size: large
Crate: presenting-core
Filter: presentations::tests::filter_
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\core\src\presentations.rs

Needs card 031 done (it created `presentations.rs`) and card 144 (`content::PresentationSummary`). Do not
change anything card 031 wrote. Read `content.rs` for the exact `PresentationSummary` field names; the
tests build summaries from JSON, so they do not depend on those names.

## Goal

`collect_presentation_tags`, `collect_presentation_collections`, `filter_presentations` return the same
lists as the React functions.

## Read (React, read only, only these lines)

- C:\Users\yahuariel\Documents\Code\presenting-app\src\renderer\model\data\presentations.ts lines 19-28: the two input types
- C:\Users\yahuariel\Documents\Code\presenting-app\src\renderer\model\data\presentations.ts lines 99-176: the three functions
- C:\Users\yahuariel\Documents\Code\presenting-app\tests\renderer\lib\presentations.test.ts lines 63-92: the third test

## Rust shape (copy exactly; you write only the function bodies)

Add after `build_quick_slide_content` (and its private helper), before `#[cfg(test)]`; add
`PresentationSummary` to the existing `use crate::content::{...}` line:

    /// Distinct collection name with how many presentations hold it.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct PresentationCollectionCount {
      /// First-seen spelling, trimmed.
      pub name: String,
      /// Number of non-corrupt presentations holding the collection.
      pub count: usize,
    }

    /// Library filter for the Presentations list; `None` or blank means no restriction.
    #[derive(Debug, Clone, Default)]
    pub struct PresentationFilterInput {
      /// Exact collection name (case-insensitive).
      pub collection: Option<String>,
      /// Exact tag (case-insensitive).
      pub tag: Option<String>,
      /// Free-text search over title, tags, collections, and preview lines.
      pub search: String,
    }

    /// Distinct tags of non-corrupt presentations (trimmed, blank skipped, first spelling wins), sorted by name.
    #[must_use]
    pub fn collect_presentation_tags(presentations: &[PresentationSummary]) -> Vec<String>

    /// Distinct collections of non-corrupt presentations with counts (a deck counts once per collection), sorted by name.
    #[must_use]
    pub fn collect_presentation_collections(
      presentations: &[PresentationSummary],
    ) -> Vec<PresentationCollectionCount>

    /// Keep the presentations matching the optional collection, tag, and search text (input order kept).
    /// Corrupt decks are not removed here.
    #[must_use]
    pub fn filter_presentations(
      presentations: &[PresentationSummary],
      filter: &PresentationFilterInput,
    ) -> Vec<PresentationSummary>

## Tests

Write first, in the existing `mod tests` (do not touch other tests); every test name starts with `filter_`.
Helper `fn decks() -> Vec<PresentationSummary>` = `serde_json::from_value(json!([...])).unwrap()` of these four
objects (each also has `"slideCount":1` and `"updatedAt":"2026-12-13T08:00:00.000Z"`; `title`, `tags`, `collections` below):

1. slug `"Sermon 1"`, title `"Sunday Sermon — John 3"`, tags `["Sermon","Sunday AM"]`, collections `["Sermons"]`, `"previewLines":["For God so loved"]`
2. slug `"welcome"`, title `"Welcome Announcements"`, tags `["Announcements","Sunday AM"]`, collections `["Announcements"]`
3. slug `"bad"`, title `"Broken Deck"`, tags `["Zebra"]`, collections `["Ghost"]`, `"corrupt":true`
4. slug `"dup"`, title `"Duplicate"`, tags `["sermon"," Sunday am ",""," "]` (the last is two spaces),
   collections `["sermons"," Sermons ","Youth","youth",""]`

Helper `fn kept(collection: Option<&str>, tag: Option<&str>, search: &str) -> String`: slugs of
`filter_presentations(&decks(), ..)` joined with `","`.

- `filter_collects_tags_and_collections`: tags == `["Announcements","Sermon","Sunday AM"]`; collections as
  (name, count) pairs == `[("Announcements",1),("Sermons",2),("Youth",1)]`
- `filter_by_collection_tag_and_search` (collection, tag, search -> kept):
  (none, none, `""`) -> `"Sermon 1,welcome,bad,dup"`; (`"Sermons"`, none, `""`) -> `"Sermon 1,dup"`;
  (`"  YOUTH "`, none, `""`) -> `"dup"`; (none, `"sermon"`, `""`) -> `"Sermon 1,dup"`;
  (none, `"Sunday AM"`, `""`) -> `"Sermon 1,welcome"`; (none, `"  SUNDAY AM "`, `""`) -> `"Sermon 1,welcome"`;
  (none, `"Sunday AM"`, `"welcome"`) -> `"welcome"`; (`"Sermons"`, `"Sermon"`, `""`) -> `"Sermon 1,dup"`;
  (`"Nope"`, none, `""`) -> `""`; (`""`, none, `""`) -> `"Sermon 1,welcome,bad,dup"`;
  (none, `"   "`, `""`) -> `"Sermon 1,welcome,bad,dup"`
- `filter_search_matches_title_tags_collections_and_preview` (search -> kept, no collection or tag):
  `"JOHN"` -> `"Sermon 1"`; `"loved"` -> `"Sermon 1"`; `"zeb"` -> `"bad"`; `"ghost"` -> `"bad"`;
  `"   "` -> `"Sermon 1,welcome,bad,dup"`

Vectors verified: `& "$env:APPDATA\fnm\node-versions\v26.13.1\installation\node.exe" node_modules/vitest/vitest.mjs run tests/renderer/lib/presentations.test.ts`
-> `Tests  3 passed (3)`; every value above comes from `presentations.ts` bundled with esbuild
(`node.exe node_modules/esbuild/bin/esbuild src/renderer/model/data/presentations.ts --bundle --platform=node --format=cjs --outfile=<scratch>.js`)
called on the four decks, 2026-12-18; reference Rust bodies gave 0 mismatches.
Dry run: shapes + tests compile (cargo test --no-run), 2026-12-18.

## Port notes

- Corrupt means `corrupt == Some(true)`; `collect_*` skip those decks, `filter_presentations` does not.
- The deck-side strings are NOT trimmed when filtering (`" Sunday am "` does not match tag `"sunday am"`), but the
  filter-side `collection` and `tag` ARE trimmed and lower-cased; a blank filter value means no restriction.
- A deck counts once per collection even when it lists it twice (`"Youth"` and `"youth"`); the name keeps the first spelling.
- `localeCompare` sort: compare `to_lowercase()` of the names (`sort_by_key`); the values here are ASCII letters, digits and spaces.
- `a?.trim().toLowerCase() || null`: `Some(trimmed lowercase)` only when not empty.
- Clippy (`collapsible_if`, edition 2024) rejects `if let Some(x) = a { if cond { .. } }`; write `if let Some(x) = a && cond { .. }`.
- Search is a `contains` on lower-cased title, each tag, each collection, and each `preview_lines` entry (absent list = no match).

## Edits outside the new code

- None.

## Out of scope

- Song filters (card 036), sorting by anything but name, Cargo.toml.
