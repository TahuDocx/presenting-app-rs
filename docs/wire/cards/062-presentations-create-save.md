# Card 062: create, save, duplicate and delete presentations (services::presentations)
Milestone: M23.2 (presentations library)
Tier: small
Size: large
Crate: presenting-services
Filter: pres_write_
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\services\src\presentations.rs
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\services\tests\pres_write.rs (new)

Needs cards 061 and 160 done.

## Goal
`create_presentation`, `save_presentation`, `duplicate_presentation` and `delete_presentation`
write decks and the search index like React (unique slugs, slug fixed on save, `(Copy)` title).

## Read (React, read only, only these lines)
- C:\Users\yahuariel\Documents\Code\presenting-app\src\main\services\presentations.ts lines 220-359
- C:\Users\yahuariel\Documents\Code\presenting-app\tests\main\services\presentations.test.ts lines 35-82
- Rust: crates\services\src\presentations.rs (card 061); `crate::search::{upsert_presentation_in_index,
  remove_search_item}`; `presenting_core::library_types::{CreatePresentationInput, SavePresentationInput}`

## Rust shape (copy signatures exactly; append to presentations.rs)
    pub fn create_presentation(paths: &DataPaths, input: &CreatePresentationInput) -> AppResult<Presentation>
    pub fn save_presentation(paths: &DataPaths, input: &SavePresentationInput) -> AppResult<Presentation>
    pub fn duplicate_presentation(paths: &DataPaths, slug: &str) -> AppResult<Presentation>
    pub fn delete_presentation(paths: &DataPaths, slug: &str) -> AppResult<()>

## Tests
Write first, in `crates\services\tests\pres_write.rs` (`#![allow(clippy::unwrap_used,
clippy::expect_used)]`, tempdir, `paths = resolve_data_paths(dir, None)`).
- `pres_write_create_save_duplicate_delete` (React lines 35-82, without the collections step):
  create `Sunday Sermon — John 3` with tags `["Sermon","Sunday AM"]`, collections `["Sermons"]`
  and the 2 slides of React lines 40-43 -> slug `sunday-sermon-john-3`, schema 1, 2 sections,
  first slide lines `["For God So Loved","John 3:16","Pastor Agus"]`; create the same title again
  -> `sunday-sermon-john-3-2`; save with title `Sunday Sermon — Updated`, tags `["Sermon"]`,
  collections `["Sermons","Archive"]`, default template `title-card`, sections of the first ->
  slug unchanged, new title, template Some(`title-card`); `read_presentation` has the new title;
  `duplicate_presentation` -> different slug, title contains `(Copy)`; delete the second;
  `list_presentations` does not contain it, corrupt 0.
- `pres_write_create_defaults`: create `Valid Deck` with no slides -> sections == one
  `{sec-1, Slide 1, intro, [{slide-1, ["Valid Deck"]}]}`; second section of a 2-slide create has
  type `other`; a slide input with empty title/body gets lines `[<title>]`; title `"  "` ->
  InvalidInput `Presentation title is required.`
- `pres_write_save_keeps_created_and_presented`: create `Keep`, then edit its file to add
  `"lastPresentedAt":"2026-12-11T09:00:00.000Z"`; save -> created_at equals the original,
  last_presented_at kept; duplicate -> last_presented_at None.
- `pres_write_delete_guard_and_index`: `delete_presentation("../outside")` -> InvalidInput;
  after create the `library_hashes` row `presentation:<slug>` exists, after delete it is gone.
Vectors verified: React presentations.test.ts 3 passed (vitest) 2026-12-20.

## Port notes
- Create (React lines 223-283): slide lines = trimmed title (if any) then trimmed non-empty body
  lines (split on `\n`, strip a trailing `\r`); none -> `[title]`; section id `sec-{i}`, label =
  trimmed section label or `Slide {i}`, type `intro` for the first else `other`, slide id
  `slide-{i}`. Tags/collections via `normalize_string_list`; default template trimmed if non-empty.
- Save (React lines 288-322): sections through `normalize_sections(&serde_json::to_value(&input.sections)?, title)`;
  created_at / last_presented_at from the existing deck when it reads, else now.
- Duplicate: `"{title} (Copy)"`, new slug, now times, no last_presented_at.
- Delete: guard, `remove_dir_all` ignoring NotFound, then `remove_search_item(Presentation, slug)`.
- Every write: `write_json_atomic(resolve_presentation_file_path(..)?, &deck, SELF_WRITE_TTL)`
  then `upsert_presentation_in_index`.

## Edits outside the new code
- None.

## Out of scope
- Collections and song conversion (card 063).
