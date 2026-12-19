# Card 012: shortcut action ids, default keymap, resolve, assign, remove, arrow preset
Milestone: M6 (`core::shortcuts`: keymap model)
Tier: small
Size: large
Crate: presenting-core
Filter: shortcuts::tests::config_
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\core\src\shortcuts.rs

Needs card 011 done (it created shortcuts.rs and the test helpers `ev` and `evm`). Do not change
anything it wrote except the `use` lines.

## Goal
`create_default_shortcuts_config`, `resolve_shortcut_action`, `assign_shortcut_binding`,
`remove_shortcut_binding` and `apply_arrow_preset_to_shortcuts` behave like React, on a `ShortcutsConfig`
that reads and writes the same `shortcuts.json` as presenting-app.

## Read (React, read only, only these lines)
- C:\Users\yahuariel\Documents\Code\presenting-app\src\shared\types.ts lines 205-235 and 269-272: `ShortcutArrowPreset`, `ShortcutActionId`, `ShortcutsConfig`
- C:\Users\yahuariel\Documents\Code\presenting-app\src\shared\shortcuts.ts lines 13-42, 89-108, 279-297 and 321-419: ids, arrow tables, `resolveShortcutAction`,
  `buildBaseBindings`, `applyArrowPresetToShortcuts`, `assignShortcutBinding`, `removeShortcutBinding`, `createDefaultShortcutsConfig`
- C:\Users\yahuariel\Documents\Code\presenting-app\tests\renderer\lib\shortcuts.test.ts lines 38-93, 166-201 and 264-281
- C:\Users\yahuariel\Documents\Code\presenting-app-rs\docs\wire\cards\012-shortcut-config.tests.rs.txt: this card's tests (all of it)

## Rust shape (copy exactly; you write only the bodies)
Add to the top `use` lines of shortcuts.rs: `use std::collections::BTreeMap;` and `use serde::{Deserialize, Serialize};`.
Add after `format_shortcut_label`, before `#[cfg(test)]`:

    /// Schema version written to `shortcuts.json`.
    pub const CURRENT_SHORTCUTS_VERSION: u32 = 1;

    /// Every shortcut action, in React `SHORTCUT_ACTION_IDS` order. Each variant needs a `///` line.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
    #[serde(rename_all = "camelCase")]
    pub enum ShortcutActionId {
      NextSlide, PrevSlide, NextGroup, PrevGroup, ToggleBlack, ToggleLogo, ToggleClear, ClearAll,
      ToggleBottomBin, NewSong, ToggleCountdownOverlay, ToggleOutputWindow, ToggleStageWindow,
      ToggleConfidenceWindow, CountdownStartPause, CountdownReset, QuickTextSlide,
      JumpSection1, JumpSection2, JumpSection3, JumpSection4, JumpSection5, JumpSection6,
      JumpSection7, JumpSection8, JumpSection9,   // write one variant per line, with a doc line each
    }

    /// All actions in React order (`SHORTCUT_ACTION_IDS`): the 26 variants above, same order.
    pub const SHORTCUT_ACTION_IDS: [ShortcutActionId; 26] = [ /* all 26, in order */ ];

    /// Which pair of arrow keys moves slides (`ShortcutArrowPreset` in TS).
    #[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
    #[serde(rename_all = "camelCase")]
    pub enum ShortcutArrowPreset {
      /// Right/Left move slides, Down/Up move groups.
      #[default]
      LeftRight,
      /// Down/Up move slides, Right/Left move groups.
      UpDown,
    }

    /// The keymap stored in `shortcuts.json` (`ShortcutsConfig` in TS).
    #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
    #[serde(rename_all = "camelCase")]
    pub struct ShortcutsConfig {
      /// Schema version of the file.
      pub schema_version: u32,
      /// Chosen arrow preset.
      pub arrow_preset: ShortcutArrowPreset,
      /// Bindings per action, canonical strings.
      pub bindings: BTreeMap<ShortcutActionId, Vec<String>>,
    }

    /// Default keymap for `preset`.
    #[must_use]
    pub fn create_default_shortcuts_config(preset: ShortcutArrowPreset) -> ShortcutsConfig

    /// Re-point the four navigation actions at `preset`, keeping every non-arrow binding.
    #[must_use]
    pub fn apply_arrow_preset_to_shortcuts(config: &ShortcutsConfig, preset: ShortcutArrowPreset) -> ShortcutsConfig

    /// The first action (in `SHORTCUT_ACTION_IDS` order) whose bindings match `event`.
    #[must_use]
    pub fn resolve_shortcut_action(config: &ShortcutsConfig, event: &ShortcutEventLike<'_>, is_mac: bool) -> Option<ShortcutActionId>

    /// Add `raw_binding` to `action_id` and remove it from every other action; unchanged when invalid.
    #[must_use]
    pub fn assign_shortcut_binding(config: &ShortcutsConfig, action_id: ShortcutActionId, raw_binding: &str) -> ShortcutsConfig

    /// Remove one binding from `action_id` (exact string match).
    #[must_use]
    pub fn remove_shortcut_binding(config: &ShortcutsConfig, action_id: ShortcutActionId, binding: &str) -> ShortcutsConfig

Private helpers (yours to name): `base_bindings(ShortcutActionId) -> Vec<&'static str>`,
`navigation_arrow(preset, action_id) -> Option<&'static str>`.

## Tests
Write first, inside the existing `mod tests` (reuse `ev`, `evm` from card 011). Copy the code from
`C:\Users\yahuariel\Documents\Code\presenting-app-rs\docs\wire\cards\012-shortcut-config.tests.rs.txt`
exactly (it is part of this card; its first line is `use serde_json::json;`). Names (all start with `config_`):
`config_default_left_right_matches_react_json` (whole default keymap as React's JSON, plus a serde round trip),
`config_default_up_down_swaps_directional_arrows`, `config_apply_preset_keeps_custom_non_arrow_bindings`,
`config_resolves_actions_and_leaves_bare_f5_unbound`, `config_assign_adds_normalized_binding_and_steals_it`,
`config_remove_drops_only_the_named_binding`. Most repeat React shortcuts.test.ts; the JSON, the swap-back
and the `Mod+K` steal were printed by the React functions.

Vectors verified: `& "$env:APPDATA\fnm\node-versions\v26.13.1\installation\node.exe" node_modules/vitest/vitest.mjs run tests/renderer/lib/shortcuts.test.ts` on 2026-12-18: `Tests  18 passed (18)`.
Extra values: `shortcuts.ts` bundled with esbuild (`node.exe node_modules/esbuild/bin/esbuild src/shared/shortcuts.ts --bundle --platform=node --format=cjs --outfile=<scratch>.cjs`),
the functions called and `JSON.stringify` printed, 2026-12-18.
Dry run: shapes + tests compile (cargo test --no-run), 2026-12-18; a reference implementation passes all 6 tests.

## Port notes
- Default bindings (before the preset): nextSlide `Space`,`ArrowRight`; prevSlide `ArrowLeft`; nextGroup `ArrowDown`; prevGroup `ArrowUp`;
  toggleBlack `Mod+B`; toggleLogo `Mod+L`; toggleClear none; clearAll `Mod+K`; toggleBottomBin `Mod+J`; newSong `Mod+N`;
  toggleCountdownOverlay `F1`; toggleOutputWindow `F2`; toggleStageWindow `F3`; toggleConfidenceWindow `F4`;
  countdownStartPause `Mod+F5`; countdownReset `Mod+Shift+F5`; quickTextSlide `Mod+Shift+T`; jumpSection1..9 `1`..`9`.
  Build it with `arrow_preset` `LeftRight`, then call `apply_arrow_preset_to_shortcuts(.., preset)`.
- Arrow keys per preset: LeftRight = next slide `ArrowRight`, prev slide `ArrowLeft`, next group `ArrowDown`, prev group `ArrowUp`;
  UpDown = next slide `ArrowDown`, prev slide `ArrowUp`, next group `ArrowRight`, prev group `ArrowLeft`.
- Apply preset: for the four navigation actions only: keep the existing bindings that are not exactly one of the four bare arrow
  strings (plain string compare, not normalized), then push the preset's arrow last. Set `arrow_preset`; other fields unchanged.
- Resolve: parse the event with `parse_keyboard_event_to_shortcut` (`None` -> `None`); loop `SHORTCUT_ACTION_IDS` in order; an action
  matches when any of its bindings, run through `normalize_shortcut_binding`, equals the pressed binding. A missing key counts as no bindings.
- Assign: `normalize_shortcut_binding(raw)` is `None` -> return a clone of `config`. Otherwise remove the binding from every action's
  list (exact equality), then push it on `action_id`. Remove: filter only `action_id`'s list by exact string.
- `BTreeMap` iterates in enum order, which is React's key order; JSON object order is not significant.

## Edits outside the new code
- None.

## Out of scope
- Clicker functions and `shortcut_action_meta` (card 013), loading or saving `shortcuts.json`, focus suppression, Cargo.toml.
