# Card 011: normalize, match and label keyboard shortcut bindings
Milestone: M6 (`core::shortcuts`: binding strings and keyboard events)
Tier: small
Size: large
Crate: presenting-core
Filter: shortcuts::tests::binding_
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\core\src\shortcuts.rs (new)
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\core\src\lib.rs

## Goal
`normalize_shortcut_binding("ctrl+shift+t")` gives `Mod+Shift+T`; a keyboard event becomes a canonical
binding; bindings match events and print as `Ctrl+B` / `Cmd+B` / arrow glyphs, exactly like React.

## Read (React, read only, only these lines)
- C:\Users\yahuariel\Documents\Code\presenting-app\src\shared\shortcuts.ts lines 78-87 and 110-214: `ShortcutEventLike`, alias and key tables,
  `normalizeKeyToken`, `normalizeShortcutBinding`
- C:\Users\yahuariel\Documents\Code\presenting-app\src\shared\shortcuts.ts lines 216-277 and 299-318: `parseKeyboardEventToShortcut`,
  `matchesShortcutBinding`, `formatShortcutLabel`
- C:\Users\yahuariel\Documents\Code\presenting-app\tests\renderer\lib\shortcuts.test.ts lines 95-165 and 203-214 (the `normalize`, `parse`,
  `matches_exact_binding_only` and `format` cases)
- C:\Users\yahuariel\Documents\Code\presenting-app-rs\docs\wire\cards\011-shortcut-binding.tests.rs.txt: this card's tests (all of it)

## Rust shape (copy exactly; you write only the bodies)
New file, module banner then:

    //! presenting_core::shortcuts -- Pure keymap model ported from presenting-app `shared/shortcuts.ts`.
    //! Layer: core  Rank: 0  (pure; zero DOM, fs, or ui deps)
    //! Invariant: Bindings are canonical strings (`Mod+Alt+Shift+Key`); `Mod` = Ctrl on Windows/Linux, Cmd on macOS.

    /// A keyboard event reduced to the fields the keymap needs (React `ShortcutEventLike`).
    #[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
    pub struct ShortcutEventLike<'a> {
      /// DOM `KeyboardEvent.key`, e.g. `"b"`, `"F5"`, `" "`.
      pub key: &'a str,
      /// DOM `KeyboardEvent.code`, e.g. `"KeyB"`, `"Digit1"`; empty when unknown.
      pub code: &'a str,
      /// Ctrl held.
      pub ctrl_key: bool,
      /// Meta (Cmd / Windows key) held.
      pub meta_key: bool,
      /// Alt / Option held.
      pub alt_key: bool,
      /// Shift held.
      pub shift_key: bool,
    }

    /// Canonical `Mod+Alt+Shift+Key` form of a typed or stored binding, or `None` if invalid.
    #[must_use]
    pub fn normalize_shortcut_binding(raw_binding: &str) -> Option<String>

    /// Canonical binding for a live keyboard event, or `None` for bare modifiers and unsupported keys.
    #[must_use]
    pub fn parse_keyboard_event_to_shortcut(event: &ShortcutEventLike<'_>, is_mac: bool) -> Option<String>

    /// True when `binding` canonicalizes to exactly the shortcut produced by `event`.
    #[must_use]
    pub fn matches_shortcut_binding(binding: &str, event: &ShortcutEventLike<'_>, is_mac: bool) -> bool

    /// Render a canonical binding for menus (`Mod` becomes `Ctrl` or `Cmd`, arrows become glyphs).
    #[must_use]
    pub fn format_shortcut_label(binding: &str, is_mac: bool) -> String

Private: `normalize_key_token(&str) -> Option<String>`, `js_trim(&str) -> &str`, and these tables
(copy exactly):

    const MODIFIER_ALIASES: [(&str, &str); 9] = [("mod","Mod"), ("ctrl","Mod"), ("control","Mod"),
      ("cmd","Mod"), ("command","Mod"), ("meta","Mod"), ("alt","Alt"), ("option","Alt"), ("shift","Shift")];
    const NAMED_KEYS: [(&str, &str); 17] = [("space","Space"), ("enter","Enter"), ("return","Enter"),
      ("escape","Escape"), ("esc","Escape"), ("tab","Tab"), ("backspace","Backspace"), ("delete","Delete"),
      ("insert","Insert"), ("home","Home"), ("end","End"), ("pageup","PageUp"), ("pagedown","PageDown"),
      ("arrowleft","ArrowLeft"), ("arrowright","ArrowRight"), ("arrowup","ArrowUp"), ("arrowdown","ArrowDown")];
    const IGNORED_EVENT_KEYS: [&str; 7] = ["Control","Shift","Alt","Meta","AltGraph","CapsLock","Dead"];
    const PUNCTUATION_KEYS: [char; 11] = [',', '.', '/', ';', '\'', '[', ']', '\\', '-', '=', '`'];

## Tests
Write first, at the end of shortcuts.rs, inside `#[cfg(test)] mod tests` with
`#[allow(clippy::unwrap_used, clippy::expect_used)]` and `use super::*;`. Copy the code from
`C:\Users\yahuariel\Documents\Code\presenting-app-rs\docs\wire\cards\011-shortcut-binding.tests.rs.txt`
exactly (it is part of this card; it also defines the `ev` and `evm` helpers that cards 012 and 013 reuse).
Names (all start with `binding_`): `binding_normalizes_aliases_order_and_names`,
`binding_rejects_empty_modifier_only_and_unknown_keys`, `binding_normalize_edge_values_match_react`,
`binding_parses_events_like_react`, `binding_parse_edge_values_match_react`,
`binding_matches_exact_binding_only`, `binding_formats_platform_labels`. The first, second, fourth and
sixth repeat React shortcuts.test.ts; the others hold edge values printed by the React functions.

Vectors verified: `& "$env:APPDATA\fnm\node-versions\v26.13.1\installation\node.exe" node_modules/vitest/vitest.mjs run tests/renderer/lib/shortcuts.test.ts` on 2026-12-18: `Tests  18 passed (18)`.
Edge values: `shortcuts.ts` bundled with esbuild (`node.exe node_modules/esbuild/bin/esbuild src/shared/shortcuts.ts --bundle --platform=node --format=cjs --outfile=<scratch>.cjs`),
the four functions called on each input, results printed, 2026-12-18.
Dry run: shapes + tests compile (cargo test --no-run), 2026-12-18; a reference implementation passes all 7 tests.

## Port notes
- `normalize_key_token(raw)`: lowercase `raw`; a `NAMED_KEYS` match gives its name; `f1`..`f12` (no leading zero, so `f0`, `f13`,
  `f01` fail) give the uppercase `F1`..`F12`; a single ASCII letter gives its uppercase; a single ASCII digit or a
  `PUNCTUATION_KEYS` char gives itself; anything else (also `"+"`, `"é"`, a space) is `None`.
- `normalize_shortcut_binding`: `js_trim` the input (JS `trim` also removes U+FEFF: `trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}')`);
  empty gives `None`; `split('+')`, `js_trim` each part, any empty part gives `None` (so `"Ctrl++"` is `None`); a part whose
  lowercase is in `MODIFIER_ALIASES` is a modifier (duplicates count once), every other part is a key part; exactly one key part is
  required; output is the modifiers in the order Mod, Alt, Shift, then the key token, joined with `+`.
- `parse_keyboard_event_to_shortcut`: `event.key` in `IGNORED_EVENT_KEYS` gives `None`; the foreign modifier (meta on Windows/Linux, ctrl on
  macOS) held gives `None`; key token: code `Digit` + one digit gives that digit, code `Key` + one `A`-`Z` gives that letter, else `" "` key or
  code `"Space"` gives `Space`, else `normalize_key_token(event.key)` (`None` ends); then prefix `Mod` (ctrl on Windows/Linux, meta on macOS), `Alt`,
  `Shift`, join with `+` and run `normalize_shortcut_binding` on the result.
- `matches_shortcut_binding`: `false` when the binding does not normalize; else the parsed event must equal it.
- `format_shortcut_label`: split on `+`; `Mod` becomes `Cmd` (mac) or `Ctrl`; `ArrowLeft/Right/Up/Down` become `\u{2190}`, `\u{2192}`,
  `\u{2191}`, `\u{2193}`; other parts unchanged; join with `+`. The input is not normalized first (`"mod+b"` stays `"mod+b"`).

## Edits outside the new code
- lib.rs: add `pub mod shortcuts;` after the line `pub mod settings;`

## Out of scope
- `ShortcutsConfig`, action ids, defaults, clicker functions (cards 012, 013), the `repeat` and `target` event fields, focus suppression, Cargo.toml.
