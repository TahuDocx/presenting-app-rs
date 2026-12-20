# Card 055: validate, merge and save machine / library settings patches (services)
Milestone: M11 (settings dialog)
Tier: small
Size: large
Crate: presenting-services
Filter: settings_patch_
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\services\src\settings.rs (new)
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\services\src\lib.rs
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\services\tests\settings.rs (new)

## Goal
`update_machine_settings` and `update_library_settings` validate a partial patch, merge it
(deep for `remote`, `workspaceLayout`, `defaultTemplates`, rebuilt `clickerRejection`) and save,
with the same messages and results as React's `services/settings.ts`.

## Read (React, read only, only these lines)
- C:\Users\yahuariel\Documents\Code\presenting-app\src\main\services\settings.ts lines 22-236
- C:\Users\yahuariel\Documents\Code\presenting-app\tests\main\services\settings.test.ts lines 19-272
- Rust: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\infra\src\config.rs (load/save
  machine + library settings); crates\core\src\settings.rs (types); `presenting_core::shortcuts::
  normalize_clicker_keys`; `presenting_core::timer_names::{normalize_timer_name, TIMER_NAME_MAX_LENGTH}`

## Rust shape (copy signatures exactly)
    /// React `MachinePatchResult`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct MachinePatchResult { pub machine: MachineSettings, pub paths: DataPaths }
    /// `patch` is a JSON object holding only the changed keys (camelCase, like React's `Partial`).
    pub fn update_machine_settings(app_data_dir: &Path, current: &MachineSettings, patch: &serde_json::Value) -> AppResult<MachinePatchResult>
    pub fn update_library_settings(paths: &DataPaths, current: &LibrarySettings, patch: &serde_json::Value) -> AppResult<LibrarySettings>

## Tests
Write first, in `crates\services\tests\settings.rs` (`#![allow(clippy::unwrap_used,
clippy::expect_used)]`, tempdir; machine tests load with `load_machine_settings(dir)`, library
tests with `paths = resolve_data_paths(dir, Some(dir/lib))` + `load_library_settings(&paths, false)`).
One Rust test per React `it`, same patches (as `json!`) and the same expected values:
- `settings_patch_machine_deep_merge` (React lines 30-60): remote `{enabled:true, port:7777}`,
  workspaceLayout = defaults + `bottomBinCollapsed: true`, `activeBottomTab: "bible"`; file JSON
  equals the result; second patch `{"remote":{"port":8080}}` -> `{enabled:true, port:8080}`.
- `settings_patch_library_folder_paths` (lines 62-85): `libraryFolder` = `dir/custom-church-library`
  -> `paths.library_dir` == that path, `settings_library` == it `/settings.library.json`; reload
  keeps it; patch `{"libraryFolder": null}` -> `library_dir` == the app data dir.
- `settings_patch_machine_rejects_ranges` (lines 87-125): ports `0, -1, 65536, 8080.5`, pins
  `3, 9, 4.5`, safe area `-0.1, 15.1` -> each `InvalidInput`; boundary `port 65535, pinLength 8,
  safeAreaPct 15` saves. (React's NaN/Infinity cases cannot be written in JSON: left out.)
- `settings_patch_library_theme_background` (lines 127-150): theme `light`, backgroundPriority
  `media`, emptyBackground `{mode:"media", media:{kind:"image", src:"media://backgrounds/sanctuary.jpg", fit:"cover"}}`;
  reload equals the result.
- `settings_patch_library_rejects_ranges` (lines 152-226): lines `0, 17, 2.5`; verses `0, 11, 1.5`;
  minPt `7.9, 72.1`; autosave `249, 60001, 1500.5` -> `InvalidInput`; boundary set saves;
  `defaultSongEmptySlide: "invalid-mode"` and `mediaClickBehavior: "invalid-click"` -> `InvalidInput`.
- `settings_patch_library_clicker_and_backup` (lines 228-250): clicker `{enabled:true,
  keys:["pagedown","PageDown","f5"]}` + backupKeepN 15 -> clicker keys `["PageDown","F5"]`; reload
  same; backupKeepN 0 -> `InvalidInput`.
- `settings_patch_library_timer_names` (lines 252-271): `""`, `"   "`, 41 × `x` -> `InvalidInput`;
  `{"timer-elapsed":"Message"}` saves and reloads.
- `settings_patch_messages`: port 0 -> `Remote port must be between 1 and 65535.`; backupKeepN 0 ->
  `Backup retention count must be between 1 and 100.`; timer `""` ->
  `Name for timer-elapsed must be 1 to 40 characters.`; `defaultTemplates: {"song": " "}` ->
  `Default template for song must be a non-empty id.`
Vectors verified: React settings.test.ts 7 passed (vitest) 2026-12-20; messages copied from React
lines 57-201.

## Port notes
- Range checks on the patch JSON before any write: integer = `as_f64()` with `fract() == 0`; a
  non-number value fails the same check. Messages exactly as React.
- Enum checks (React lines 128-183) on the string value; any other JSON type also fails.
- Merge on JSON: `current` -> `serde_json::to_value`, overwrite each top-level key of `patch`,
  but merge objects key-by-key for `remote`, `workspaceLayout` (machine) and `defaultTemplates`
  (library); set `schemaVersion` back to the current one; library `clickerRejection` built as
  React lines 208-221 (`enabled` = truthy, keys normalized). Then `serde_json::from_value` into the
  typed struct; a failure -> `InvalidInput` "Invalid settings patch." (detail = serde text).
- Machine: `resolve_data_paths(app_data_dir, machine.library_folder.as_deref())`, then
  `save_machine_settings(app_data_dir, &machine)`. Library: `save_library_settings(paths, &lib)`.
- Timer name valid = non-empty and `normalize_timer_name(name) == name`.

## Edits outside the new code
- crates\services\src\lib.rs: add `pub mod settings;` (alphabetical).

## Out of scope
- Loading settings (infra::config is done); the settings UI; Cargo.toml.
