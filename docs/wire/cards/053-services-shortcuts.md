# Card 053: shortcuts.json load / save / reset with migration and validation (services)
Milestone: M6 (keyboard shortcuts, editable keymap)
Tier: small
Size: large
Crate: presenting-services
Filter: shortcuts_file_
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\services\src\shortcuts.rs (new)
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\services\src\lib.rs
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\services\tests\shortcuts.rs (new)

## Goal
`load_shortcuts`, `save_shortcuts` and `reset_shortcuts` read, migrate, validate and write
`<library>/shortcuts.json` like React's `services/shortcuts.ts` (same keys, same order, same codes).

## Read (React, read only, only these lines)
- C:\Users\yahuariel\Documents\Code\presenting-app\src\main\services\shortcuts.ts lines 23-145
- C:\Users\yahuariel\Documents\Code\presenting-app\tests\main\services\shortcuts.test.ts lines 21-127
- Rust: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\infra\src\config.rs lines 1-125
  (read + migrate + write pattern); `presenting_core::shortcuts::{ShortcutsConfig,
  ShortcutArrowPreset, SHORTCUT_ACTION_IDS, CURRENT_SHORTCUTS_VERSION,
  create_default_shortcuts_config, normalize_shortcut_binding}`

## Rust shape (copy signatures exactly)
    /// React `normalizeShortcutsConfig` over the untyped JSON.
    pub fn normalize_shortcuts_config(raw: &serde_json::Value, error_code: AppErrorCode) -> AppResult<ShortcutsConfig>
    pub fn load_shortcuts(paths: &DataPaths) -> AppResult<ShortcutsConfig>
    pub fn save_shortcuts(paths: &DataPaths, config: &ShortcutsConfig) -> AppResult<ShortcutsConfig>
    pub fn reset_shortcuts(paths: &DataPaths, preset: ShortcutArrowPreset) -> AppResult<ShortcutsConfig>

## Tests
Write first, in `crates\services\tests\shortcuts.rs` (`#![allow(clippy::unwrap_used,
clippy::expect_used)]`, tempdir, `paths = resolve_data_paths(dir, None)`). `id(x)` =
`ShortcutActionId::x`; `def(p)` = `create_default_shortcuts_config(p)`.
- `shortcuts_file_first_load_defaults` (React lines 30-39): == `def(LeftRight)`; file JSON
  `schemaVersion` 1, `arrowPreset` `leftRight`, `bindings.nextSlide` `["Space","ArrowRight"]`.
- `shortcuts_file_save_normalizes_and_round_trips` (lines 41-59): `def(UpDown)` with NextSlide =
  `["space","ArrowDown","pagedown","Space"]`, ToggleBlack = `["ctrl+b","alt+b"]` -> preset UpDown,
  NextSlide `["Space","ArrowDown","PageDown"]`, ToggleBlack `["Mod+B","Alt+B"]`; reload == saved.
- `shortcuts_file_migrates_v0_and_backfills` (lines 61-78): file
  `{"schemaVersion":0,"arrowPreset":"leftRight","bindings":{"toggleBlack":["Alt+B"]}}` -> schema 1,
  ToggleBlack `["Alt+B"]`, NextSlide `["Space","ArrowRight"]`, JumpSection9 `["9"]`; file
  rewritten with schema 1 and NextSlide `["Space","ArrowRight"]`.
- `shortcuts_file_rejects_invalid_without_writing` (lines 80-102): `normalize_shortcuts_config`
  with `InvalidInput` on the JSON of `def(LeftRight)` with `arrowPreset` = `"sideways"`, and with
  `bindings.nextSlide` = `"Space"`: both `Err` `InvalidInput`; `save_shortcuts` of `def(LeftRight)`
  with ToggleBlack `["Mod+Banana"]` -> `Err` `InvalidInput`; the file does not exist.
- `shortcuts_file_rejects_corrupt` (lines 104-113): file
  `{"schemaVersion":1,"arrowPreset":"sideways","bindings":{}}` -> `CorruptData`; `{not json` ->
  `CorruptData`.
- `shortcuts_file_reset` (lines 115-126): save LeftRight with ToggleBlack `["Alt+B"]`;
  `reset_shortcuts(UpDown)` == `def(UpDown)`; `load_shortcuts` == the same.
- `shortcuts_file_messages_and_key_order`: messages for `json!(5)` `Shortcuts config must be an object.`;
  `{"arrowPreset":"x","bindings":{}}` `Shortcuts arrowPreset must be "leftRight" or "upDown".`;
  `{"arrowPreset":"upDown","bindings":[]}` `Shortcuts bindings must be an object.`;
  `{"arrowPreset":"upDown","bindings":{"nextSlide":"x"}}` `Shortcut bindings for "nextSlide" must be an array.`;
  `{"arrowPreset":"upDown","bindings":{"toggleBlack":["Mod+Banana"]}}` `Invalid shortcut "Mod+Banana" for action "toggleBlack".`
  And after the first load the file's `bindings` keys appear in `SHORTCUT_ACTION_IDS` order
  (find each `"<camelName>"` position in the text; strictly increasing).
Vectors verified: React shortcuts.test.ts 6 passed (vitest) 2026-12-20; messages copied from React
lines 43-77.

## Port notes
- Normalize (React lines 41-93): object? preset `leftRight`/`upDown`? `bindings` object? Start
  from `def(preset).bindings`; for each id of `SHORTCUT_ACTION_IDS` (JSON key =
  `serde_json::to_value(id)` string) present in raw: must be an array; each item:
  `normalize_shortcut_binding(item_as_str)`, a non-string item counts as invalid (message uses
  the item's JSON text, string items without quotes); dedupe keeping first; replace.
  `schema_version` = `CURRENT_SHORTCUTS_VERSION`.
- Load: `read_json::<Value, _>` + `migrate_json(v, 1, &[step0])`, step0 sets `arrowPreset` to
  `"leftRight"` when missing or null. Normalize with `CorruptData`; write back if `migrated`.
  `NotFound` -> write `def(LeftRight)` and return it. A non-JSON file is already `CorruptData`
  from `read_json`.
- Save / reset write with `write_json_atomic(&paths.shortcuts_file, &cfg, SELF_WRITE_TTL)`.
- `BTreeMap<ShortcutActionId, _>` serializes in enum order, which equals `SHORTCUT_ACTION_IDS`
  order (React key order): no extra code needed, the order test proves it.

## Edits outside the new code
- crates\services\src\lib.rs: add `pub mod shortcuts;` (alphabetical with the other `pub mod`s).

## Out of scope
- Dispatching actions (ui, card 119); Cargo.toml.
