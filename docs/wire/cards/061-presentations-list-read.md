# Card 061: presentation folder list / read with normalization and slug guard (services::presentations)
Milestone: M23.2 (presentations library)
Tier: small
Size: large
Crate: presenting-services
Filter: pres_read_
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\services\src\presentations.rs (new)
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\services\src\lib.rs
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\services\tests\pres_read.rs (new)

Needs card 162 done (`PresentationListResult`).

## Goal
`list_presentations`, `read_presentation` and `resolve_presentation_file_path` read
`presentations/<slug>/presentation.json` like React: migrate, fill defaults, normalize sections,
flag corrupt decks, sort by title.

## Read (React, read only, only these lines)
- C:\Users\yahuariel\Documents\Code\presenting-app\src\main\services\presentations.ts lines 26-218
- C:\Users\yahuariel\Documents\Code\presenting-app\tests\main\services\presentations.test.ts lines 84-99
- Rust: crates\core\src\content.rs (`Presentation`, `PresentationSummary`, `Section`, `Slide`);
  crates\infra\src\json.rs lines 160-200 (`read_json`)

## Rust shape (copy signatures exactly)
    pub const CURRENT_PRESENTATION_SCHEMA_VERSION: u32 = 1;
    /// Like storage's guard; message `Invalid presentation slug: "<slug>".`
    pub fn assert_safe_presentation_slug(slug: &str) -> AppResult<String>
    pub fn resolve_presentation_file_path(paths: &DataPaths, slug: &str) -> AppResult<PathBuf>
    /// Trim, drop non-strings and empty, case-insensitive dedupe (React `normalizeStringList`).
    #[must_use] pub fn normalize_string_list(values: &[serde_json::Value]) -> Vec<String>
    /// React `normalizeSections` over the raw `sections` JSON; returns typed sections.
    pub fn normalize_sections(raw_sections: &serde_json::Value, fallback_title: &str) -> AppResult<Vec<Section>>
    /// Sub-folder names of `presentations_dir` (missing folder -> empty).
    pub fn list_existing_presentation_slugs(paths: &DataPaths) -> AppResult<HashSet<String>>
    #[must_use] pub fn presentation_summary(deck: &Presentation) -> PresentationSummary
    pub fn list_presentations(paths: &DataPaths) -> AppResult<PresentationListResult>
    pub fn read_presentation(paths: &DataPaths, slug: &str) -> AppResult<Presentation>

## Tests
Write first, in `crates\services\tests\pres_read.rs` (`#![allow(clippy::unwrap_used,
clippy::expect_used)]`, tempdir, `paths = resolve_data_paths(dir, None)`). Helper
`write_deck(paths, slug, text)` writes `presentations/<slug>/presentation.json`.
- `pres_read_flags_corrupt_and_guards` (React lines 84-99): deck `valid-deck` =
  `{"schemaVersion":1,"slug":"valid-deck","title":"Valid Deck","tags":[],"collections":[],"sections":[{"id":"sec-1","label":"Slide 1","type":"intro","slides":[{"id":"slide-1","lines":["Valid Deck"]}]}],"createdAt":"2026-12-13T10:00:00.000Z","updatedAt":"2026-12-13T10:00:00.000Z"}`;
  `broken-deck` = `{not-json` -> corrupt_count 1; broken summary corrupt Some(true), title
  `broken-deck`, updated_at `1970-01-01T00:00:00.000Z`, error_message Some; valid summary corrupt
  None, slide_count 1, preview_lines Some(`["Valid Deck"]`); `read_presentation("../outside")` Err
  InvalidInput.
- `pres_read_fills_defaults`: deck `bare` = `{"schemaVersion":0,"title":"  "}` -> title `bare`
  (the slug), tags `[]`, sections = one `{id "sec-1", label "Slide 1", type "intro", slides
  [{id "slide-1", lines ["bare"]}]}`, created_at and updated_at non-empty.
- `pres_read_normalizes_sections`: deck `n` with title `N`, tags `[" A ","a",5,""]`,
  `defaultTemplate` `" t "`, sections `[{"label":" ","slides":[{"lines":[1,"x"],"notes":"keep"}]},{"id":" s2 ","type":" verse ","slides":[]}]`
  -> tags `["A"]`, default_template Some(`t`); section 0: id `sec-1`, label `Slide 1`, type
  `other`, slide id `slide-1-1`, lines `["1","x"]`; section 1: id `s2`, label `Slide 2`, type
  `verse`, one slide `{id "slide-2-1", lines []}`. (Unknown slide keys such as `notes` are kept
  only if `Slide` has such a field; do not assert them.)
- `pres_read_list_sorted_and_skips_bad_names`: decks `b` (title `beta`), `a` (title `Alpha`),
  and a folder `Bad_Name` with a valid file -> slugs `["a","b"]` (unsafe folder ignored), corrupt 0.
- `pres_read_empty_library`: no folder -> `{presentations: [], corrupt_count: 0}`.
Vectors verified: React presentations.test.ts 3 passed (vitest) 2026-12-20; defaults from React
lines 86-110, 199-217.

## Port notes
- Read: `read_json::<Value, _>` + `migrate_json(v, 1, &[step0])` (step0: `tags`, `collections`,
  `sections` become `[]` when not arrays). Title = trimmed string or the slug. Build a
  `Presentation` field by field as React lines 202-217 (`createdAt`/`updatedAt` = stored
  non-empty string or now ISO via `format_iso_timestamp`).
- `normalize_sections`: non-array or empty -> the fallback section; else per section index
  `i` (1-based in text): id trimmed or `sec-{i}`, label trimmed or `Slide {i}`, type trimmed or
  `other`; slides non-empty -> each slide JSON with `id` trimmed or `slide-{i}-{j}` and `lines`
  = each item as string (`Value::String(s)` -> s, other -> `v.to_string()`), other slide keys
  kept, then `serde_json::from_value::<Slide>`; empty -> `[{id slide-{i}-1, lines []}]`.
- List: only directories whose name passes the slug regex; corrupt -> summary with title = slug,
  updated_at = `format_iso_timestamp(0)`, corrupt Some(true), error_message = error message.
  Sort `sort_by(|a, b| a.title.cmp(&b.title))` (React uses plain `localeCompare`; titles in tests
  differ by first letter case: use `to_lowercase` keys to match ICU: `Alpha` < `beta`).
- Summary: slide_count = all slides; preview_lines = first slide's first 3 lines when it has lines.

## Edits outside the new code
- crates\services\src\lib.rs: add `pub mod presentations;` (alphabetical).

## Out of scope
- Writes (cards 062, 063).
