# Card 013: presenter clicker key rejection and shortcut conflicts
Milestone: M6 (`core::shortcuts`: clicker keys, action labels)
Tier: small
Size: large
Crate: presenting-core
Filter: shortcuts::tests::clicker_
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\core\src\shortcuts.rs

Needs cards 011 and 012 done (012 supplies `ShortcutsConfig`, `ShortcutActionId`,
`SHORTCUT_ACTION_IDS`). Do not change anything they wrote except the `use` lines.

## Goal
Clicker key lists normalize, a key event is rejected when it is one of the enabled clicker keys, and
`find_clicker_shortcut_conflicts` lists app shortcuts that share a clicker key with their action label.

## Read (React, read only, only these lines)
- C:\Users\yahuariel\Documents\Code\presenting-app\src\shared\shortcuts.ts lines 44-76 and 421-493: `ShortcutActionMeta`, `SHORTCUT_ACTION_META`,
  `ClickerConflict`, `normalizeClickerKeys`, `isClickerRejectedEvent`, `findClickerShortcutConflicts`
- C:\Users\yahuariel\Documents\Code\presenting-app\src\shared\types.ts lines 134-137: `ClickerRejectionSettings` (Rust: existing
  `presenting_core::settings::ClickerRejection { enabled, keys }`; reuse it, do not redefine)
- C:\Users\yahuariel\Documents\Code\presenting-app\tests\renderer\lib\shortcuts.test.ts lines 301-335
- C:\Users\yahuariel\Documents\Code\presenting-app-rs\docs\wire\cards\013-clicker-rejection.tests.rs.txt: this card's tests (all of it)

## Rust shape (copy exactly; you write only the bodies)
Add to the top `use` lines of shortcuts.rs: `use crate::settings::ClickerRejection;`.
Add after `remove_shortcut_binding`, before `#[cfg(test)]`:

    /// Menu group of a shortcut action.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum ShortcutGroup {
      /// Slide and group navigation.
      Navigation,
      /// Black, logo, clear.
      ShowStates,
      /// Windows, panels, new song.
      Workspace,
      /// Countdown controls.
      Countdown,
      /// Jump to section N.
      Sections,
    }

    /// Label and group of one action (React `SHORTCUT_ACTION_META`).
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct ShortcutActionMeta {
      /// Display label.
      pub label: &'static str,
      /// Menu group.
      pub group: ShortcutGroup,
    }

    /// Label and group for `action_id`.
    #[must_use]
    pub fn shortcut_action_meta(action_id: ShortcutActionId) -> ShortcutActionMeta

    /// One shortcut that overlaps a presenter clicker key.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct ClickerConflict {
      /// Canonical binding.
      pub binding: String,
      /// Action that uses it.
      pub action_id: ShortcutActionId,
      /// Label of that action.
      pub action_label: &'static str,
    }

    /// Normalize and de-duplicate clicker keys, dropping invalid entries; the first spelling wins.
    #[must_use]
    pub fn normalize_clicker_keys(raw_keys: &[String]) -> Vec<String>

    /// True when rejection is enabled and `event` matches one of the configured clicker keys.
    #[must_use]
    pub fn is_clicker_rejected_event(config: Option<&ClickerRejection>, event: &ShortcutEventLike<'_>, is_mac: bool) -> bool

    /// Every app shortcut in `shortcuts` whose binding overlaps a clicker key.
    #[must_use]
    pub fn find_clicker_shortcut_conflicts(clicker_keys: &[String], shortcuts: &ShortcutsConfig) -> Vec<ClickerConflict>

## Tests
Write first, inside the existing `mod tests` (reuse `ev`, `evm`, and the `json` import). Copy the code from
`C:\Users\yahuariel\Documents\Code\presenting-app-rs\docs\wire\cards\013-clicker-rejection.tests.rs.txt`
exactly (it is part of this card). Names (all start with `clicker_`): `clicker_normalizes_and_dedupes_keys`,
`clicker_rejects_events_only_when_enabled`, `clicker_finds_shortcut_conflicts`, `clicker_action_meta_matches_react_table`
(all 26 labels and groups, in `SHORTCUT_ACTION_IDS` order). The first three include React lines 301-335; the extra
values were printed by the React functions.

Vectors verified: `& "$env:APPDATA\fnm\node-versions\v26.13.1\installation\node.exe" node_modules/vitest/vitest.mjs run tests/renderer/lib/shortcuts.test.ts` on 2026-12-18: `Tests  18 passed (18)`.
Extra values and the label table: `shortcuts.ts` bundled with esbuild (`node.exe node_modules/esbuild/bin/esbuild src/shared/shortcuts.ts --bundle --platform=node --format=cjs --outfile=<scratch>.cjs`),
`SHORTCUT_ACTION_META`, `findClickerShortcutConflicts`, `isClickerRejectedEvent` called and printed, 2026-12-18.
Dry run: shapes + tests compile (cargo test --no-run), 2026-12-18; a reference implementation passes all 4 tests.

## Port notes
- `normalize_clicker_keys`: for each raw key, `normalize_shortcut_binding`; skip `None`; skip when already in the result; push.
- `is_clicker_rejected_event`: `false` when `config` is `None`, not enabled, or `keys` is empty; parse the event
  (`None` -> `false`); `true` when any configured key, normalized, equals the pressed binding.
- Conflicts: `rejected = normalize_clicker_keys(clicker_keys)`; empty -> empty list. For each action in `SHORTCUT_ACTION_IDS` order and
  each of its bindings in stored order: normalize it; when the result is in `rejected`, push a conflict with the normalized
  binding, the action id and `shortcut_action_meta(action).label`. A binding that is not valid is skipped.
- Labels and groups (React order): Next Slide, Previous Slide, Next Group, Previous Group = Navigation; Toggle Black, Toggle Logo,
  Toggle Clear, Clear All = ShowStates; Toggle Bottom Bin, New Song = Workspace; Countdown Overlay = Countdown; Toggle Output Window,
  Toggle Stage Window, Toggle Confidence Window = Workspace; Countdown Start / Pause, Countdown Reset = Countdown; Quick Text Slide =
  Workspace; Jump to Section 1..9 = Sections. The test holds the full table: copy the strings from it.

## Edits outside the new code
- None.

## Out of scope
- Settings loading, the clicker settings dialog, key capture UI, Cargo.toml, changing `settings::ClickerRejection`.
