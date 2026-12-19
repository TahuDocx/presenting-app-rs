# Card 039: audit output_diff and settings tests against React
Milestone: M0.1 (test parity of `core::output_diff` and the settings persistence)
Tier: mid
Size: base
Crate: presenting-infra
Filter: audit_
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\infra\tests\config.rs

## Goal

The one React settings case that has no Rust equivalent (a saved library file that changes four more fields
and loads back unchanged) exists as a Rust test, and fails only if the Rust code is wrong.

## Audit result (done by the card writer, 2026-12-18)

- `tests/renderer/render/output-diff.test.ts` (8 tests) against `crates/core/src/output_diff.rs`: every React case has a Rust
  equivalent with the same values (Rust asserts whole results where React uses `toMatchObject`, plus an extra D22 test).
  The only difference is the element in the hidden/shadow test (React `type: 'shape'`, Rust uses a `content` element); the compared
  fields are identical, so nothing to add. `output_diff.rs` also matches the TS comparison rules field by field (background kind/src/fit/muted,
  the ten timer fields, the five message fields, alert text/visible/expiry, prop fields, text style).
- `tests/main/infra/config.test.ts` (5 tests) against `crates/infra/tests/config.rs` and `crates/core/src/settings.rs`: four tests match
  exactly. In `saves_and_reloads_library_settings_and_handles_v0_migration` React also changes `endOfDeckAction: 'advance'`,
  `initialOutput: 'logo'`, `versesPerSlide: 2`, `showVerseNumbers: false`; the Rust test does not. That is the only gap.

## Read (React, read only, only these lines)

- C:\Users\yahuariel\Documents\Code\presenting-app\tests\main\infra\config.test.ts lines 69-88: the first half of the library-settings test
- C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\infra\tests\config.rs lines 1-20 and 87-122: imports and the Rust twin

## Tests

This is an audit card: the new test may already pass. To get a red run, in step 3 write the test body as
`todo!("audit")` first (red = `panicked at`), then in step 4 replace it with the real body below (the only
allowed change after `red`). If the real body then fails, the Rust code is wrong: do not edit any other file; report `result: blocked`
with the failing assert (the reviewer fixes `crates/core/src/settings.rs`).

Add to the `use presenting_core::settings::{...}` list: `EndOfDeckAction`, `InitialOutputMode`.

- `audit_saves_and_reloads_library_settings_all_fields`: temp dir; `paths = resolve_data_paths(temp.path(), Some(temp.path().join("lib").to_str().unwrap())).unwrap()`;
  `updated = LibrarySettings { theme: Theme::Light, max_lines_per_slide: 3, default_song_empty_slide: SongEmptySlideMode::Both,
  end_of_deck_action: EndOfDeckAction::Advance, initial_output: InitialOutputMode::Logo, verses_per_slide: 2, show_verse_numbers: false,
  background_priority: BackgroundPriority::Media, empty_background: EmptyBackground::Media { media: json!({"kind": "image",
  "src": "media://backgrounds/default-worship.jpg", "fit": "cover"}) }, ..LibrarySettings::default() }`;
  `save_library_settings(&paths, &updated).unwrap()`; `load_library_settings(&paths, false).unwrap() == updated`; then read
  `paths.settings_library` as JSON and assert `["theme"] == "light"`, `["endOfDeckAction"] == "advance"`, `["initialOutput"] == "logo"`,
  `["versesPerSlide"] == 2`, `["showVerseNumbers"] == false`, `["backgroundPriority"] == "media"`

Vectors verified: `& "$env:APPDATA\fnm\node-versions\v26.13.1\installation\node.exe" node_modules/vitest/vitest.mjs run tests/renderer/render/output-diff.test.ts`
-> `Tests  8 passed (8)`, and `.../tests/main/infra/config.test.ts` -> `Tests  5 passed (5)`; values are copied from the React test literal
`updated`, 2026-12-18; the test passes against the current Rust code (scratch workspace copy).
Dry run: shapes + tests compile (cargo test --no-run), 2026-12-18.

## Port notes

- `serde_json::Value == &str` compares directly (`assert_eq!(on_disk["theme"], "light")`); numbers compare with `2`, booleans with `false`.
- `EmptyBackground::Media { media }` takes a `serde_json::Value` (see the existing test).
- `InitialOutputMode` here is `presenting_core::settings::InitialOutputMode` (not the one in `core::types`).

## Edits outside the new code

- Add `EndOfDeckAction` and `InitialOutputMode` to the existing `use presenting_core::settings::{...}` list at the top of `config.rs`.

## Out of scope

- Any change to `output_diff.rs`, `config.rs` in `src`, or other tests; Cargo.toml.
