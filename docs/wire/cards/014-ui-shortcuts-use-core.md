# Card 014: ui shortcut router resolves chords through core::shortcuts
Milestone: M6 (`ui::shortcuts` reads the user keymap and prints labels with core)
Tier: small
Size: large
Crate: presenting-ui
Filter: shortcuts::tests::core_
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\ui\src\shortcuts.rs

Needs cards 011 and 012 done (`presenting_core::shortcuts`). presenting-ui already depends on
presenting-core; do not touch Cargo.toml.

## Goal
`resolve_chord_action(chord, config, is_macos)` gives the action the user keymap binds to a `KeyChord`,
and `format_shortcut` prints core labels (arrow glyphs, `Cmd`/`Ctrl`) for chords the keymap understands.
`route_key` and every existing test stay exactly as they are.

## Read (React, read only, only these lines)
- C:\Users\yahuariel\Documents\Code\presenting-app\src\shared\shortcuts.ts lines 279-297 and 299-318: `resolveShortcutAction`, `formatShortcutLabel`
  (behaviour already in `presenting_core::shortcuts`; read it there: `C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\core\src\shortcuts.rs`)
- Rust file to edit, all of it: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\ui\src\shortcuts.rs
- C:\Users\yahuariel\Documents\Code\presenting-app-rs\docs\wire\cards\014-ui-shortcuts-use-core.tests.rs.txt: this card's tests (all of it)

## Rust shape (copy exactly; you write only the bodies)
Add after the module banner (before `/// A key press with its modifier state`), and change the banner
line `//! Layer: ui  Rank: 0 (no Slint types; depends only on std)` to
`//! Layer: ui  Rank: 0 (no Slint types; depends only on std and presenting_core)`:

    use presenting_core::shortcuts::{
      ShortcutActionId, ShortcutEventLike, ShortcutsConfig, format_shortcut_label,
      parse_keyboard_event_to_shortcut, resolve_shortcut_action,
    };

Add these two functions right after `route_key`:

    /// The chord as a core keyboard event. `code` is empty: the event layer gives no physical key.
    #[must_use]
    pub fn chord_to_event(chord: &KeyChord) -> ShortcutEventLike<'_>

    /// The action the keymap `config` binds to `chord`, or `None`.
    #[must_use]
    pub fn resolve_chord_action(chord: &KeyChord, config: &ShortcutsConfig, is_macos: bool) -> Option<ShortcutActionId>

Replace only the body of `format_shortcut` (same signature, same `# Side Effects` doc, add a line
to the doc: "Chords the core keymap understands use `format_shortcut_label`; any other chord keeps the
older label with `Win`."). New body: `parse_keyboard_event_to_shortcut(&chord_to_event(chord), is_macos)`;
when it is `Some(binding)` return `format_shortcut_label(&binding, is_macos)`; otherwise run the old body
unchanged.

## Existing tests that must stay green (do not edit them)
`reload_chords_are_blocked_on_windows_and_linux`, `reload_chords_are_blocked_on_macos_with_cmd`,
`print_and_zoom_chords_are_blocked`, `bare_f5_dispatches_plain_label`, `accel_f5_dispatches_with_platform_label`,
`accel_shift_f5_dispatches_with_platform_label`, `accel_f_dispatches_find_label`, `other_keys_are_unhandled`,
`foreign_accelerator_is_unhandled`, `format_shortcut_orders_modifiers_and_uppercases_letters`.

## Tests
Write first, inside the existing `mod tests` (reuse its `chord`, `accel`, `accel_shift` helpers; do not
touch the existing tests). Copy the code from
`C:\Users\yahuariel\Documents\Code\presenting-app-rs\docs\wire\cards\014-ui-shortcuts-use-core.tests.rs.txt`
exactly (it is part of this card). Names (all start with `core_`): `core_chord_resolves_default_actions`
(13 chords on the default keymap, Windows and macOS), `core_chord_to_event_copies_key_and_modifiers`,
`core_format_uses_core_labels_and_keeps_win_fallback`.

Vectors verified: the keymap values repeat React `shortcuts.test.ts` lines 166-201 (`& "$env:APPDATA\fnm\node-versions\v26.13.1\installation\node.exe" node_modules/vitest/vitest.mjs run tests/renderer/lib/shortcuts.test.ts`
on 2026-12-18: `Tests  18 passed (18)`); the label values follow `formatShortcutLabel` (React test lines 204-214).
Dry run: shapes + tests compile (cargo test --no-run), 2026-12-18, with `ui::shortcuts` copied into a scratch crate next to `core::shortcuts`
(Slint is not used by this module); the 10 existing tests and the 3 new ones pass there.

## Port notes
- `KeyChord.key` is the event text (`"r"`, `"F5"`, `" "`, `"ArrowRight"`), so `code` stays `""` and core falls back to the key text.
  Shifted digits and symbols (`"!"` on Shift+1) therefore resolve to `None` here; that is a known gap, not a bug to fix in this card.
- `chord_to_event` borrows `chord.key` (`key: &chord.key`), flags map `ctrl` -> `ctrl_key`, `meta` -> `meta_key`, `alt` -> `alt_key`,
  `shift` -> `shift_key`.
- Do not change `route_key`: it still dispatches only F5 and Ctrl/Cmd+F (its tests); wiring it to the full keymap is card 119/135.

## Edits outside the new code
- None.

## Out of scope
- `route_key` behaviour, loading the keymap, Slint key-event conversion, focus suppression, Cargo.toml.
