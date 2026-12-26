//! presenting_core::shortcuts -- Pure keymap model ported from presenting-app `shared/shortcuts.ts`.
//! Layer: core  Rank: 0  (pure; zero DOM, fs, or ui deps)
//! Invariant: Bindings are canonical strings (`Mod+Alt+Shift+Key`); `Mod` = Ctrl on Windows/Linux, Cmd on macOS.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::collections::HashSet;

use crate::js_text::js_trim;
use crate::settings::ClickerRejection;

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
pub fn normalize_shortcut_binding(raw_binding: &str) -> Option<String> {
  let trimmed = js_trim(raw_binding);
  if trimmed.is_empty() {
    return None;
  }

  let parts: Vec<&str> = trimmed.split('+').collect();
  if parts.is_empty() {
    return None;
  }

  let mut modifiers: HashSet<&str> = HashSet::new();
  let mut key_parts: Vec<&str> = Vec::new();

  for part in &parts {
    let trimmed_part = js_trim(part);
    if trimmed_part.is_empty() {
      return None;
    }

    let lower = trimmed_part.to_lowercase();
    // Check if it's a modifier (case-insensitive)
    if let Some((_, name)) = MODIFIER_ALIASES.iter().find(|(alias, _)| lower == *alias) {
      modifiers.insert(name);
    } else {
      key_parts.push(trimmed_part);
    }
  }

  if key_parts.is_empty() || key_parts.len() > 1 {
    return None;
  }

  let key_token = normalize_key_token(key_parts[0])?;

  // Build result in canonical order: Mod, Alt, Shift, then key
  let mut result = String::new();
  if modifiers.contains("Mod") {
    result.push_str("Mod+");
  }
  if modifiers.contains("Alt") {
    result.push_str("Alt+");
  }
  if modifiers.contains("Shift") {
    result.push_str("Shift+");
  }
  result.push_str(&key_token);

  Some(result)
}

/// Key token from DOM `KeyboardEvent.code` when it is `Digit[0-9]` or `Key[A-Z]` (React regexes).
fn get_key_token_from_code(code: &str) -> Option<String> {
  let single = |rest: &str, ok: fn(&u8) -> bool| -> Option<String> {
    (rest.len() == 1 && rest.as_bytes().first().is_some_and(ok)).then(|| rest.to_string())
  };
  if let Some(rest) = code.strip_prefix("Digit") {
    return single(rest, u8::is_ascii_digit);
  }
  if let Some(rest) = code.strip_prefix("Key") {
    return single(rest, u8::is_ascii_uppercase);
  }
  None
}

/// Canonical binding for a live keyboard event, or `None` for bare modifiers and unsupported keys.
#[must_use]
pub fn parse_keyboard_event_to_shortcut(
  event: &ShortcutEventLike<'_>,
  is_mac: bool,
) -> Option<String> {
  let key = event.key;
  let code = event.code;

  if IGNORED_EVENT_KEYS.contains(&key) {
    return None;
  }

  // Foreign modifier held gives None (meta on Windows/Linux, ctrl on macOS)
  if (is_mac && event.ctrl_key) || (!is_mac && event.meta_key) {
    return None;
  }

  // Physical code first (Digit/Key), then Space, then the typed key.
  let key_token = match get_key_token_from_code(code) {
    Some(token) => token,
    None if key == " " || code == "Space" => "Space".to_string(),
    None => normalize_key_token(key)?,
  };

  // Mod is Meta (Cmd) on macOS, Ctrl elsewhere; the foreign modifier was rejected above.
  let mut binding = String::new();
  if (is_mac && event.meta_key) || (!is_mac && event.ctrl_key) {
    binding.push_str("Mod+");
  }
  if event.alt_key {
    binding.push_str("Alt+");
  }
  if event.shift_key {
    binding.push_str("Shift+");
  }
  binding.push_str(&key_token);

  Some(binding)
}

/// True when `binding` canonicalizes to exactly the shortcut produced by `event`.
#[must_use]
pub fn matches_shortcut_binding(
  binding: &str,
  event: &ShortcutEventLike<'_>,
  is_mac: bool,
) -> bool {
  match normalize_shortcut_binding(binding) {
    Some(normalized) => parse_keyboard_event_to_shortcut(event, is_mac) == Some(normalized),
    None => false,
  }
}

/// Render a canonical binding for menus (`Mod` becomes `Ctrl` or `Cmd`, arrows become glyphs).
#[must_use]
pub fn format_shortcut_label(binding: &str, is_mac: bool) -> String {
  binding
    .split('+')
    .map(|part| match part {
      "Mod" if is_mac => "Cmd",
      "Mod" => "Ctrl",
      "ArrowLeft" => "\u{2190}",
      "ArrowRight" => "\u{2192}",
      "ArrowUp" => "\u{2191}",
      "ArrowDown" => "\u{2193}",
      other => other,
    })
    .collect::<Vec<_>>()
    .join("+")
}

/// Normalize a key token from raw input (React's `normalizeKeyToken`).
fn normalize_key_token(raw: &str) -> Option<String> {
  let lower = raw.to_lowercase();

  // Check for named keys
  if let Some((_, name)) = NAMED_KEYS.iter().find(|(k, _)| lower == *k) {
    return Some(name.to_string());
  }

  // Function keys: React `/^f([1-9]|1[0-2])$/`, so no leading zero and nothing past F12.
  if let Some(num) = lower.strip_prefix('f')
    && !num.starts_with('0')
    && num.bytes().all(|b| b.is_ascii_digit())
    && let Ok(n) = num.parse::<u8>()
    && (1..=12).contains(&n)
  {
    return Some(lower.to_uppercase());
  }

  // One character: ASCII letter (uppercased), digit, or listed punctuation.
  let mut chars = raw.chars();
  if let (Some(c), None) = (chars.next(), chars.next()) {
    if c.is_ascii_alphabetic() {
      return Some(c.to_ascii_uppercase().to_string());
    }
    if c.is_ascii_digit() || PUNCTUATION_KEYS.contains(&c) {
      return Some(c.to_string());
    }
  }

  None
}

// Copy exactly from card spec
const MODIFIER_ALIASES: [(&str, &str); 9] = [
  ("mod", "Mod"),
  ("ctrl", "Mod"),
  ("control", "Mod"),
  ("cmd", "Mod"),
  ("command", "Mod"),
  ("meta", "Mod"),
  ("alt", "Alt"),
  ("option", "Alt"),
  ("shift", "Shift"),
];
const NAMED_KEYS: [(&str, &str); 17] = [
  ("space", "Space"),
  ("enter", "Enter"),
  ("return", "Enter"),
  ("escape", "Escape"),
  ("esc", "Escape"),
  ("tab", "Tab"),
  ("backspace", "Backspace"),
  ("delete", "Delete"),
  ("insert", "Insert"),
  ("home", "Home"),
  ("end", "End"),
  ("pageup", "PageUp"),
  ("pagedown", "PageDown"),
  ("arrowleft", "ArrowLeft"),
  ("arrowright", "ArrowRight"),
  ("arrowup", "ArrowUp"),
  ("arrowdown", "ArrowDown"),
];
const IGNORED_EVENT_KEYS: [&str; 7] = [
  "Control", "Shift", "Alt", "Meta", "AltGraph", "CapsLock", "Dead",
];
const PUNCTUATION_KEYS: [char; 11] = [',', '.', '/', ';', '\'', '[', ']', '\\', '-', '=', '`'];

/// Schema version written to `shortcuts.json`.
pub const CURRENT_SHORTCUTS_VERSION: u32 = 1;

/// Every shortcut action, in React `SHORTCUT_ACTION_IDS` order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ShortcutActionId {
  /// Advance to the next slide.
  NextSlide,
  /// Go back to the previous slide.
  PrevSlide,
  /// Advance to the next group.
  NextGroup,
  /// Go back to the previous group.
  PrevGroup,
  /// Toggle the black screen.
  ToggleBlack,
  /// Toggle the logo screen.
  ToggleLogo,
  /// Toggle the clear screen.
  ToggleClear,
  /// Clear all output.
  ClearAll,
  /// Toggle the bottom bin.
  ToggleBottomBin,
  /// Create a new song.
  NewSong,
  /// Toggle the countdown overlay.
  ToggleCountdownOverlay,
  /// Toggle the output window.
  ToggleOutputWindow,
  /// Toggle the stage window.
  ToggleStageWindow,
  /// Toggle the confidence window.
  ToggleConfidenceWindow,
  /// Start or pause the countdown.
  CountdownStartPause,
  /// Reset the countdown.
  CountdownReset,
  /// Insert a quick text slide.
  QuickTextSlide,
  /// Jump to section 1.
  JumpSection1,
  /// Jump to section 2.
  JumpSection2,
  /// Jump to section 3.
  JumpSection3,
  /// Jump to section 4.
  JumpSection4,
  /// Jump to section 5.
  JumpSection5,
  /// Jump to section 6.
  JumpSection6,
  /// Jump to section 7.
  JumpSection7,
  /// Jump to section 8.
  JumpSection8,
  /// Jump to section 9.
  JumpSection9,
}

/// All actions in React order (`SHORTCUT_ACTION_IDS`): the 26 variants above, same order.
pub const SHORTCUT_ACTION_IDS: [ShortcutActionId; 26] = [
  ShortcutActionId::NextSlide,
  ShortcutActionId::PrevSlide,
  ShortcutActionId::NextGroup,
  ShortcutActionId::PrevGroup,
  ShortcutActionId::ToggleBlack,
  ShortcutActionId::ToggleLogo,
  ShortcutActionId::ToggleClear,
  ShortcutActionId::ClearAll,
  ShortcutActionId::ToggleBottomBin,
  ShortcutActionId::NewSong,
  ShortcutActionId::ToggleCountdownOverlay,
  ShortcutActionId::ToggleOutputWindow,
  ShortcutActionId::ToggleStageWindow,
  ShortcutActionId::ToggleConfidenceWindow,
  ShortcutActionId::CountdownStartPause,
  ShortcutActionId::CountdownReset,
  ShortcutActionId::QuickTextSlide,
  ShortcutActionId::JumpSection1,
  ShortcutActionId::JumpSection2,
  ShortcutActionId::JumpSection3,
  ShortcutActionId::JumpSection4,
  ShortcutActionId::JumpSection5,
  ShortcutActionId::JumpSection6,
  ShortcutActionId::JumpSection7,
  ShortcutActionId::JumpSection8,
  ShortcutActionId::JumpSection9,
];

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
pub fn create_default_shortcuts_config(preset: ShortcutArrowPreset) -> ShortcutsConfig {
  let bindings = SHORTCUT_ACTION_IDS
    .into_iter()
    .map(|action_id| {
      let list = base_bindings(action_id)
        .into_iter()
        .map(str::to_string)
        .collect();
      (action_id, list)
    })
    .collect();
  let config = ShortcutsConfig {
    schema_version: CURRENT_SHORTCUTS_VERSION,
    arrow_preset: ShortcutArrowPreset::LeftRight,
    bindings,
  };
  apply_arrow_preset_to_shortcuts(&config, preset)
}

/// Built-in bindings of `action_id` before any arrow preset (React `buildBaseBindings`).
fn base_bindings(action_id: ShortcutActionId) -> Vec<&'static str> {
  match action_id {
    ShortcutActionId::NextSlide => vec!["Space", "ArrowRight"],
    ShortcutActionId::PrevSlide => vec!["ArrowLeft"],
    ShortcutActionId::NextGroup => vec!["ArrowDown"],
    ShortcutActionId::PrevGroup => vec!["ArrowUp"],
    ShortcutActionId::ToggleBlack => vec!["Mod+B"],
    ShortcutActionId::ToggleLogo => vec!["Mod+L"],
    ShortcutActionId::ToggleClear => vec![],
    ShortcutActionId::ClearAll => vec!["Mod+K"],
    ShortcutActionId::ToggleBottomBin => vec!["Mod+J"],
    ShortcutActionId::NewSong => vec!["Mod+N"],
    ShortcutActionId::ToggleCountdownOverlay => vec!["F1"],
    ShortcutActionId::ToggleOutputWindow => vec!["F2"],
    ShortcutActionId::ToggleStageWindow => vec!["F3"],
    ShortcutActionId::ToggleConfidenceWindow => vec!["F4"],
    ShortcutActionId::CountdownStartPause => vec!["Mod+F5"],
    ShortcutActionId::CountdownReset => vec!["Mod+Shift+F5"],
    ShortcutActionId::QuickTextSlide => vec!["Mod+Shift+T"],
    ShortcutActionId::JumpSection1 => vec!["1"],
    ShortcutActionId::JumpSection2 => vec!["2"],
    ShortcutActionId::JumpSection3 => vec!["3"],
    ShortcutActionId::JumpSection4 => vec!["4"],
    ShortcutActionId::JumpSection5 => vec!["5"],
    ShortcutActionId::JumpSection6 => vec!["6"],
    ShortcutActionId::JumpSection7 => vec!["7"],
    ShortcutActionId::JumpSection8 => vec!["8"],
    ShortcutActionId::JumpSection9 => vec!["9"],
  }
}

/// Bare arrow bound to a navigation action under `preset`; `None` for every other action.
fn navigation_arrow(
  preset: ShortcutArrowPreset,
  action_id: ShortcutActionId,
) -> Option<&'static str> {
  match (preset, action_id) {
    (ShortcutArrowPreset::LeftRight, ShortcutActionId::NextSlide) => Some("ArrowRight"),
    (ShortcutArrowPreset::LeftRight, ShortcutActionId::PrevSlide) => Some("ArrowLeft"),
    (ShortcutArrowPreset::LeftRight, ShortcutActionId::NextGroup) => Some("ArrowDown"),
    (ShortcutArrowPreset::LeftRight, ShortcutActionId::PrevGroup) => Some("ArrowUp"),
    (ShortcutArrowPreset::UpDown, ShortcutActionId::NextSlide) => Some("ArrowDown"),
    (ShortcutArrowPreset::UpDown, ShortcutActionId::PrevSlide) => Some("ArrowUp"),
    (ShortcutArrowPreset::UpDown, ShortcutActionId::NextGroup) => Some("ArrowRight"),
    (ShortcutArrowPreset::UpDown, ShortcutActionId::PrevGroup) => Some("ArrowLeft"),
    _ => None,
  }
}

/// True for the four bare arrow strings that the presets own.
fn is_bare_arrow(binding: &str) -> bool {
  matches!(
    binding,
    "ArrowLeft" | "ArrowRight" | "ArrowUp" | "ArrowDown"
  )
}

/// Re-point the four navigation actions at `preset`, keeping every non-arrow binding.
#[must_use]
pub fn apply_arrow_preset_to_shortcuts(
  config: &ShortcutsConfig,
  preset: ShortcutArrowPreset,
) -> ShortcutsConfig {
  let mut next = config.clone();
  for action_id in SHORTCUT_ACTION_IDS {
    if let Some(arrow) = navigation_arrow(preset, action_id) {
      let mut kept: Vec<String> = config
        .bindings
        .get(&action_id)
        .map(|items| {
          items
            .iter()
            .filter(|binding| !is_bare_arrow(binding))
            .cloned()
            .collect()
        })
        .unwrap_or_default();
      kept.push(arrow.to_string());
      next.bindings.insert(action_id, kept);
    }
  }
  next.arrow_preset = preset;
  next
}

/// The first action (in `SHORTCUT_ACTION_IDS` order) whose bindings match `event`.
#[must_use]
pub fn resolve_shortcut_action(
  config: &ShortcutsConfig,
  event: &ShortcutEventLike<'_>,
  is_mac: bool,
) -> Option<ShortcutActionId> {
  let pressed = parse_keyboard_event_to_shortcut(event, is_mac)?;
  SHORTCUT_ACTION_IDS.into_iter().find(|action_id| {
    config.bindings.get(action_id).is_some_and(|bindings| {
      bindings
        .iter()
        .any(|binding| normalize_shortcut_binding(binding).as_deref() == Some(pressed.as_str()))
    })
  })
}

/// Add `raw_binding` to `action_id` and remove it from every other action; unchanged when invalid.
#[must_use]
pub fn assign_shortcut_binding(
  config: &ShortcutsConfig,
  action_id: ShortcutActionId,
  raw_binding: &str,
) -> ShortcutsConfig {
  let Some(normalized) = normalize_shortcut_binding(raw_binding) else {
    return config.clone();
  };
  let mut next = config.clone();
  for bindings in next.bindings.values_mut() {
    bindings.retain(|binding| binding != &normalized);
  }
  next.bindings.entry(action_id).or_default().push(normalized);
  next
}

/// Remove one binding from `action_id` (exact string match).
#[must_use]
pub fn remove_shortcut_binding(
  config: &ShortcutsConfig,
  action_id: ShortcutActionId,
  binding: &str,
) -> ShortcutsConfig {
  let mut next = config.clone();
  if let Some(bindings) = next.bindings.get_mut(&action_id) {
    bindings.retain(|item| item.as_str() != binding);
  }
  next
}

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
pub fn shortcut_action_meta(action_id: ShortcutActionId) -> ShortcutActionMeta {
  let (label, group) = match action_id {
    ShortcutActionId::NextSlide => ("Next Slide", ShortcutGroup::Navigation),
    ShortcutActionId::PrevSlide => ("Previous Slide", ShortcutGroup::Navigation),
    ShortcutActionId::NextGroup => ("Next Group", ShortcutGroup::Navigation),
    ShortcutActionId::PrevGroup => ("Previous Group", ShortcutGroup::Navigation),
    ShortcutActionId::ToggleBlack => ("Toggle Black", ShortcutGroup::ShowStates),
    ShortcutActionId::ToggleLogo => ("Toggle Logo", ShortcutGroup::ShowStates),
    ShortcutActionId::ToggleClear => ("Toggle Clear", ShortcutGroup::ShowStates),
    ShortcutActionId::ClearAll => ("Clear All", ShortcutGroup::ShowStates),
    ShortcutActionId::ToggleBottomBin => ("Toggle Bottom Bin", ShortcutGroup::Workspace),
    ShortcutActionId::NewSong => ("New Song", ShortcutGroup::Workspace),
    ShortcutActionId::ToggleCountdownOverlay => ("Countdown Overlay", ShortcutGroup::Countdown),
    ShortcutActionId::ToggleOutputWindow => ("Toggle Output Window", ShortcutGroup::Workspace),
    ShortcutActionId::ToggleStageWindow => ("Toggle Stage Window", ShortcutGroup::Workspace),
    ShortcutActionId::ToggleConfidenceWindow => {
      ("Toggle Confidence Window", ShortcutGroup::Workspace)
    }
    ShortcutActionId::CountdownStartPause => ("Countdown Start / Pause", ShortcutGroup::Countdown),
    ShortcutActionId::CountdownReset => ("Countdown Reset", ShortcutGroup::Countdown),
    ShortcutActionId::QuickTextSlide => ("Quick Text Slide", ShortcutGroup::Workspace),
    ShortcutActionId::JumpSection1 => ("Jump to Section 1", ShortcutGroup::Sections),
    ShortcutActionId::JumpSection2 => ("Jump to Section 2", ShortcutGroup::Sections),
    ShortcutActionId::JumpSection3 => ("Jump to Section 3", ShortcutGroup::Sections),
    ShortcutActionId::JumpSection4 => ("Jump to Section 4", ShortcutGroup::Sections),
    ShortcutActionId::JumpSection5 => ("Jump to Section 5", ShortcutGroup::Sections),
    ShortcutActionId::JumpSection6 => ("Jump to Section 6", ShortcutGroup::Sections),
    ShortcutActionId::JumpSection7 => ("Jump to Section 7", ShortcutGroup::Sections),
    ShortcutActionId::JumpSection8 => ("Jump to Section 8", ShortcutGroup::Sections),
    ShortcutActionId::JumpSection9 => ("Jump to Section 9", ShortcutGroup::Sections),
  };
  ShortcutActionMeta { label, group }
}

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
pub fn normalize_clicker_keys(raw_keys: &[String]) -> Vec<String> {
  let mut result: Vec<String> = Vec::new();
  for raw_key in raw_keys {
    let Some(normalized) = normalize_shortcut_binding(raw_key) else {
      continue;
    };
    if !result.contains(&normalized) {
      result.push(normalized);
    }
  }
  result
}

/// True when rejection is enabled and `event` matches one of the configured clicker keys.
#[must_use]
pub fn is_clicker_rejected_event(
  config: Option<&ClickerRejection>,
  event: &ShortcutEventLike<'_>,
  is_mac: bool,
) -> bool {
  let Some(config) = config else {
    return false;
  };
  if !config.enabled || config.keys.is_empty() {
    return false;
  }
  let Some(pressed) = parse_keyboard_event_to_shortcut(event, is_mac) else {
    return false;
  };
  config
    .keys
    .iter()
    .any(|raw_key| normalize_shortcut_binding(raw_key).as_deref() == Some(pressed.as_str()))
}

/// Every app shortcut in `shortcuts` whose binding overlaps a clicker key.
#[must_use]
pub fn find_clicker_shortcut_conflicts(
  clicker_keys: &[String],
  shortcuts: &ShortcutsConfig,
) -> Vec<ClickerConflict> {
  let rejected = normalize_clicker_keys(clicker_keys);
  if rejected.is_empty() {
    return Vec::new();
  }
  let mut conflicts = Vec::new();
  for action_id in SHORTCUT_ACTION_IDS {
    let Some(bindings) = shortcuts.bindings.get(&action_id) else {
      continue;
    };
    for raw_binding in bindings {
      if let Some(normalized) = normalize_shortcut_binding(raw_binding)
        && rejected.contains(&normalized)
      {
        conflicts.push(ClickerConflict {
          binding: normalized,
          action_id,
          action_label: shortcut_action_meta(action_id).label,
        });
      }
    }
  }
  conflicts
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
  use super::*;

  fn ev<'a>(key: &'a str, code: &'a str) -> ShortcutEventLike<'a> {
    ShortcutEventLike {
      key,
      code,
      ..ShortcutEventLike::default()
    }
  }

  /// `flags` holds the letters of the held modifiers: c = ctrl, m = meta, a = alt, s = shift.
  fn evm<'a>(key: &'a str, code: &'a str, flags: &str) -> ShortcutEventLike<'a> {
    ShortcutEventLike {
      key,
      code,
      ctrl_key: flags.contains('c'),
      meta_key: flags.contains('m'),
      alt_key: flags.contains('a'),
      shift_key: flags.contains('s'),
    }
  }

  #[test]
  fn binding_normalizes_aliases_order_and_names() {
    let cases = [
      ("ctrl+b", "Mod+B"),
      ("Cmd+Shift+t", "Mod+Shift+T"),
      ("shift+ctrl+t", "Mod+Shift+T"),
      ("alt+b", "Alt+B"),
      (" space ", "Space"),
      ("arrowright", "ArrowRight"),
      ("shift+f5", "Shift+F5"),
      ("f1", "F1"),
      ("1", "1"),
    ];
    for (raw, expected) in cases {
      assert_eq!(
        normalize_shortcut_binding(raw).as_deref(),
        Some(expected),
        "input {raw:?}"
      );
    }
  }

  #[test]
  fn binding_rejects_empty_modifier_only_and_unknown_keys() {
    for raw in ["", "   ", "Ctrl", "Ctrl+Shift", "Mod+Banana", "Ctrl+B+C"] {
      assert_eq!(normalize_shortcut_binding(raw), None, "input {raw:?}");
    }
  }

  #[test]
  fn binding_normalize_edge_values_match_react() {
    let some = [
      (" Ctrl + B ", "Mod+B"),
      ("ALT+shift+ctrl+f12", "Mod+Alt+Shift+F12"),
      ("Cmd+Ctrl+B", "Mod+B"),
      (",", ","),
      ("ctrl+,", "Mod+,"),
      ("Mod+Space", "Mod+Space"),
      ("pageup", "PageUp"),
      ("esc", "Escape"),
      ("Ctrl+Shift+Alt+Meta+x", "Mod+Alt+Shift+X"),
      ("Delete", "Delete"),
      ("Ctrl+\\", "Mod+\\"),
      ("f10", "F10"),
      ("F12", "F12"),
      ("Option+Return", "Alt+Enter"),
      ("`", "`"),
      ("ctrl+-", "Mod+-"),
      ("shift+=", "Shift+="),
      ("Tab", "Tab"),
      ("9", "9"),
      ("z", "Z"),
    ];
    for (raw, expected) in some {
      assert_eq!(
        normalize_shortcut_binding(raw).as_deref(),
        Some(expected),
        "input {raw:?}"
      );
    }
    let none = [
      "F13",
      "f0",
      "+",
      "Ctrl++",
      "PgUp",
      "\u{df}",
      "\u{e9}",
      "ctrl+\u{e9}",
      "a+",
      "+a",
      "Ctrl+ +",
      "Mod+Banana",
      " ",
    ];
    for raw in none {
      assert_eq!(normalize_shortcut_binding(raw), None, "input {raw:?}");
    }
  }

  #[test]
  fn binding_parses_events_like_react() {
    assert_eq!(
      parse_keyboard_event_to_shortcut(&evm("b", "", "c"), false).as_deref(),
      Some("Mod+B")
    );
    assert_eq!(
      parse_keyboard_event_to_shortcut(&evm("b", "", "m"), true).as_deref(),
      Some("Mod+B")
    );
    assert_eq!(
      parse_keyboard_event_to_shortcut(&evm("b", "", "m"), false),
      None
    );
    assert_eq!(
      parse_keyboard_event_to_shortcut(&evm("b", "", "c"), true),
      None
    );
    assert_eq!(
      parse_keyboard_event_to_shortcut(&ev(" ", "Space"), false).as_deref(),
      Some("Space")
    );
    assert_eq!(
      parse_keyboard_event_to_shortcut(&evm("!", "Digit1", "s"), false).as_deref(),
      Some("Shift+1")
    );
    assert_eq!(
      parse_keyboard_event_to_shortcut(&ev("1", "Digit1"), false).as_deref(),
      Some("1")
    );
    assert_eq!(
      parse_keyboard_event_to_shortcut(&evm("F5", "F5", "s"), false).as_deref(),
      Some("Shift+F5")
    );
    assert_eq!(
      parse_keyboard_event_to_shortcut(&ev("ArrowRight", ""), false).as_deref(),
      Some("ArrowRight")
    );
    assert_eq!(
      parse_keyboard_event_to_shortcut(&evm("T", "", "cs"), false).as_deref(),
      Some("Mod+Shift+T")
    );
    for modifier in ["Control", "Shift", "Alt", "Meta"] {
      assert_eq!(
        parse_keyboard_event_to_shortcut(&ev(modifier, ""), false),
        None
      );
    }
  }

  #[test]
  fn binding_parse_edge_values_match_react() {
    // (event, is_mac, expected)
    let cases = [
      (ev("Dead", ""), false, None),
      (ev("Unidentified", ""), false, None),
      (ev("AltGraph", ""), false, None),
      (ev("F12", "F12"), false, Some("F12")),
      (ev(",", "Comma"), false, Some(",")),
      (ev("Enter", "NumpadEnter"), false, Some("Enter")),
      (evm("x", "KeyX", "ca"), false, Some("Mod+Alt+X")),
      (evm("x", "KeyX", "ma"), true, Some("Mod+Alt+X")),
      (ev("\u{e9}", "KeyE"), false, Some("E")),
      (ev("A", ""), false, Some("A")),
      (ev("+", ""), false, None),
      (evm("-", "", "c"), false, Some("Mod+-")),
      (evm("?", "Slash", "s"), false, None),
      (ev(" ", ""), false, Some("Space")),
      (ev("Unidentified", "Space"), false, Some("Space")),
      (evm("ArrowUp", "ArrowUp", "s"), false, Some("Shift+ArrowUp")),
      (evm("1", "Digit1", "c"), false, Some("Mod+1")),
      (evm("b", "KeyB", "cm"), false, None),
      (ev("F13", "F13"), false, None),
      (ev("CapsLock", "CapsLock"), false, None),
      (evm("Tab", "Tab", "s"), false, Some("Shift+Tab")),
    ];
    for (event, is_mac, expected) in cases {
      assert_eq!(
        parse_keyboard_event_to_shortcut(&event, is_mac).as_deref(),
        expected,
        "event {event:?} mac {is_mac}"
      );
    }
  }

  #[test]
  fn binding_matches_exact_binding_only() {
    assert!(matches_shortcut_binding("Mod+B", &evm("b", "", "c"), false));
    assert!(!matches_shortcut_binding("Mod+B", &ev("b", ""), false));
    assert!(!matches_shortcut_binding(
      "F5",
      &evm("F5", "F5", "s"),
      false
    ));
    assert!(matches_shortcut_binding(
      "Shift+F5",
      &evm("F5", "F5", "s"),
      false
    ));
    assert!(matches_shortcut_binding(
      "ctrl+shift+t",
      &evm("T", "KeyT", "cs"),
      false
    ));
    assert!(!matches_shortcut_binding("Banana", &ev("b", "KeyB"), false));
    assert!(matches_shortcut_binding(
      "cmd+b",
      &evm("b", "KeyB", "m"),
      true
    ));
  }

  #[test]
  fn binding_formats_platform_labels() {
    let cases = [
      ("Mod+B", false, "Ctrl+B"),
      ("Mod+B", true, "Cmd+B"),
      ("ArrowRight", false, "\u{2192}"),
      ("ArrowLeft", false, "\u{2190}"),
      ("ArrowUp", false, "\u{2191}"),
      ("ArrowDown", false, "\u{2193}"),
      ("Shift+F5", false, "Shift+F5"),
      ("Mod+Shift+T", true, "Cmd+Shift+T"),
      ("Mod+Shift+ArrowLeft", false, "Ctrl+Shift+\u{2190}"),
      ("Alt+ArrowDown", true, "Alt+\u{2193}"),
      ("Mod", false, "Ctrl"),
      ("", false, ""),
      ("mod+b", false, "mod+b"),
      ("Mod+Alt+Shift+F12", true, "Cmd+Alt+Shift+F12"),
    ];
    for (binding, is_mac, expected) in cases {
      assert_eq!(
        format_shortcut_label(binding, is_mac),
        expected,
        "binding {binding:?}"
      );
    }
  }

  /// Lead review of card 011: edge values computed from React `shared/shortcuts.ts` with node.
  #[test]
  fn binding_edge_values_from_react_review() {
    assert_eq!(
      parse_keyboard_event_to_shortcut(&evm(")", "Digit0", "s"), false).as_deref(),
      Some("Shift+0")
    );
    assert_eq!(
      parse_keyboard_event_to_shortcut(&ev("0", "Digit0"), false).as_deref(),
      Some("0")
    );
    assert_eq!(
      parse_keyboard_event_to_shortcut(&ev("x", "KeyAB"), false).as_deref(),
      Some("X")
    );
    assert_eq!(normalize_shortcut_binding("f01"), None);
    assert_eq!(normalize_shortcut_binding("F12").as_deref(), Some("F12"));
    assert_eq!(normalize_shortcut_binding("f13"), None);
    assert_eq!(
      normalize_shortcut_binding("space").as_deref(),
      Some("Space")
    );
    assert_eq!(format_shortcut_label("Mod++", false), "Ctrl++");
    assert_eq!(format_shortcut_label(" Mod+B", false), " Mod+B");
    assert_eq!(format_shortcut_label("", true), "");
  }

  use serde_json::json;

  fn list(config: &ShortcutsConfig, id: ShortcutActionId) -> Vec<&str> {
    config
      .bindings
      .get(&id)
      .map(|items| items.iter().map(String::as_str).collect())
      .unwrap_or_default()
  }

  #[test]
  fn config_default_left_right_matches_react_json() {
    let config = create_default_shortcuts_config(ShortcutArrowPreset::LeftRight);
    let expected = json!({"schemaVersion":1,"arrowPreset":"leftRight","bindings":{"nextSlide":["Space","ArrowRight"],"prevSlide":["ArrowLeft"],"nextGroup":["ArrowDown"],"prevGroup":["ArrowUp"],"toggleBlack":["Mod+B"],"toggleLogo":["Mod+L"],"toggleClear":[],"clearAll":["Mod+K"],"toggleBottomBin":["Mod+J"],"newSong":["Mod+N"],"toggleCountdownOverlay":["F1"],"toggleOutputWindow":["F2"],"toggleStageWindow":["F3"],"toggleConfidenceWindow":["F4"],"countdownStartPause":["Mod+F5"],"countdownReset":["Mod+Shift+F5"],"quickTextSlide":["Mod+Shift+T"],"jumpSection1":["1"],"jumpSection2":["2"],"jumpSection3":["3"],"jumpSection4":["4"],"jumpSection5":["5"],"jumpSection6":["6"],"jumpSection7":["7"],"jumpSection8":["8"],"jumpSection9":["9"]}});
    assert_eq!(serde_json::to_value(&config).unwrap(), expected);
    let parsed: ShortcutsConfig = serde_json::from_value(expected).unwrap();
    assert_eq!(parsed, config);
    assert_eq!(config.bindings.len(), SHORTCUT_ACTION_IDS.len());
  }

  #[test]
  fn config_default_up_down_swaps_directional_arrows() {
    let config = create_default_shortcuts_config(ShortcutArrowPreset::UpDown);
    assert_eq!(config.arrow_preset, ShortcutArrowPreset::UpDown);
    assert_eq!(
      list(&config, ShortcutActionId::NextSlide),
      ["Space", "ArrowDown"]
    );
    assert_eq!(list(&config, ShortcutActionId::PrevSlide), ["ArrowUp"]);
    assert_eq!(list(&config, ShortcutActionId::NextGroup), ["ArrowRight"]);
    assert_eq!(list(&config, ShortcutActionId::PrevGroup), ["ArrowLeft"]);
  }

  #[test]
  fn config_apply_preset_keeps_custom_non_arrow_bindings() {
    let base = create_default_shortcuts_config(ShortcutArrowPreset::LeftRight);
    let mut custom = base.clone();
    custom.bindings.insert(
      ShortcutActionId::NextSlide,
      vec![
        "Space".to_string(),
        "ArrowRight".to_string(),
        "PageDown".to_string(),
      ],
    );
    let swapped = apply_arrow_preset_to_shortcuts(&custom, ShortcutArrowPreset::UpDown);
    assert_eq!(swapped.arrow_preset, ShortcutArrowPreset::UpDown);
    assert_eq!(
      list(&swapped, ShortcutActionId::NextSlide),
      ["Space", "PageDown", "ArrowDown"]
    );
    assert_eq!(list(&swapped, ShortcutActionId::PrevSlide), ["ArrowUp"]);
    assert_eq!(list(&swapped, ShortcutActionId::NextGroup), ["ArrowRight"]);
    assert_eq!(list(&swapped, ShortcutActionId::PrevGroup), ["ArrowLeft"]);
    assert_eq!(list(&swapped, ShortcutActionId::ToggleBlack), ["Mod+B"]);
    let back = apply_arrow_preset_to_shortcuts(&swapped, ShortcutArrowPreset::LeftRight);
    assert_eq!(
      list(&back, ShortcutActionId::NextSlide),
      ["Space", "PageDown", "ArrowRight"]
    );
  }

  #[test]
  fn config_resolves_actions_and_leaves_bare_f5_unbound() {
    let config = create_default_shortcuts_config(ShortcutArrowPreset::LeftRight);
    let resolve = |event: ShortcutEventLike<'_>| resolve_shortcut_action(&config, &event, false);
    assert_eq!(resolve(ev(" ", "Space")), Some(ShortcutActionId::NextSlide));
    assert_eq!(
      resolve(ev("ArrowRight", "")),
      Some(ShortcutActionId::NextSlide)
    );
    assert_eq!(
      resolve(ev("ArrowLeft", "")),
      Some(ShortcutActionId::PrevSlide)
    );
    assert_eq!(
      resolve(evm("F5", "F5", "c")),
      Some(ShortcutActionId::CountdownStartPause)
    );
    assert_eq!(
      resolve(evm("F5", "F5", "cs")),
      Some(ShortcutActionId::CountdownReset)
    );
    assert_eq!(resolve(ev("F5", "F5")), None);
    assert_eq!(resolve(evm("F5", "F5", "s")), None);
    assert_eq!(
      resolve(ev("3", "Digit3")),
      Some(ShortcutActionId::JumpSection3)
    );
    assert_eq!(resolve(ev("q", "")), None);

    let mut extra = config.clone();
    extra.bindings.insert(
      ShortcutActionId::ToggleBlack,
      vec!["Mod+B".to_string(), "Alt+B".to_string()],
    );
    let alt_b = evm("b", "", "a");
    assert_eq!(
      resolve_shortcut_action(&extra, &alt_b, false),
      Some(ShortcutActionId::ToggleBlack)
    );
  }

  #[test]
  fn config_assign_adds_normalized_binding_and_steals_it() {
    let base = create_default_shortcuts_config(ShortcutArrowPreset::LeftRight);
    let next = assign_shortcut_binding(&base, ShortcutActionId::ToggleClear, "ctrl+b");
    assert_eq!(list(&next, ShortcutActionId::ToggleClear), ["Mod+B"]);
    assert!(list(&next, ShortcutActionId::ToggleBlack).is_empty());
    assert_eq!(list(&base, ShortcutActionId::ToggleBlack), ["Mod+B"]);

    let again = assign_shortcut_binding(&next, ShortcutActionId::ToggleClear, "Mod+B");
    assert_eq!(list(&again, ShortcutActionId::ToggleClear), ["Mod+B"]);
    assert_eq!(
      assign_shortcut_binding(&base, ShortcutActionId::ToggleClear, "Mod+"),
      base
    );

    let stolen = assign_shortcut_binding(&base, ShortcutActionId::NewSong, "Mod+K");
    assert!(list(&stolen, ShortcutActionId::ClearAll).is_empty());
    assert_eq!(list(&stolen, ShortcutActionId::NewSong), ["Mod+N", "Mod+K"]);
    let moved = assign_shortcut_binding(&base, ShortcutActionId::ClearAll, "Mod+B");
    assert_eq!(
      resolve_shortcut_action(&moved, &evm("b", "KeyB", "c"), false),
      Some(ShortcutActionId::ClearAll)
    );
  }

  #[test]
  fn config_remove_drops_only_the_named_binding() {
    let base = create_default_shortcuts_config(ShortcutArrowPreset::LeftRight);
    let next = remove_shortcut_binding(&base, ShortcutActionId::NextSlide, "Space");
    assert_eq!(list(&next, ShortcutActionId::NextSlide), ["ArrowRight"]);
    assert_eq!(
      list(&base, ShortcutActionId::NextSlide),
      ["Space", "ArrowRight"]
    );
    let same = remove_shortcut_binding(&base, ShortcutActionId::NextSlide, "Nope");
    assert_eq!(
      list(&same, ShortcutActionId::NextSlide),
      ["Space", "ArrowRight"]
    );
  }

  fn keys(items: &[&str]) -> Vec<String> {
    items.iter().map(|item| (*item).to_string()).collect()
  }

  fn conflicts_json(conflicts: &[ClickerConflict]) -> serde_json::Value {
    serde_json::Value::Array(
      conflicts
        .iter()
        .map(|c| {
          json!({
            "binding": c.binding,
            "actionId": serde_json::to_value(c.action_id).unwrap(),
            "actionLabel": c.action_label
          })
        })
        .collect(),
    )
  }

  #[test]
  fn clicker_normalizes_and_dedupes_keys() {
    assert_eq!(
      normalize_clicker_keys(&keys(&["pagedown", "PageDown", "  ", "arrowright", "f5"])),
      ["PageDown", "ArrowRight", "F5"]
    );
    assert_eq!(
      normalize_clicker_keys(&keys(&["ctrl+b", "Mod+B", "bad+", "F1", " f1 "])),
      ["Mod+B", "F1"]
    );
  }

  #[test]
  fn clicker_rejects_events_only_when_enabled() {
    let page_down = ev("PageDown", "PageDown");
    let disabled = ClickerRejection {
      enabled: false,
      keys: keys(&["PageDown", "ArrowRight"]),
    };
    assert!(!is_clicker_rejected_event(
      Some(&disabled),
      &page_down,
      false
    ));

    let enabled = ClickerRejection {
      enabled: true,
      keys: keys(&["PageDown", "ArrowRight", "F5"]),
    };
    assert!(is_clicker_rejected_event(Some(&enabled), &page_down, false));
    assert!(is_clicker_rejected_event(
      Some(&enabled),
      &ev("ArrowRight", ""),
      false
    ));
    assert!(!is_clicker_rejected_event(
      Some(&enabled),
      &ev("ArrowLeft", ""),
      false
    ));

    // edge values computed from the React function
    let empty = ClickerRejection {
      enabled: true,
      keys: Vec::new(),
    };
    assert!(!is_clicker_rejected_event(None, &ev("b", "KeyB"), false));
    assert!(!is_clicker_rejected_event(
      Some(&empty),
      &ev("b", "KeyB"),
      false
    ));
    let ctrl_b = ClickerRejection {
      enabled: true,
      keys: keys(&["ctrl+b", "bad"]),
    };
    assert!(is_clicker_rejected_event(
      Some(&ctrl_b),
      &evm("b", "KeyB", "c"),
      false
    ));
    let plain_b = ClickerRejection {
      enabled: true,
      keys: keys(&["b"]),
    };
    assert!(!is_clicker_rejected_event(
      Some(&plain_b),
      &ev("Shift", "ShiftLeft"),
      false
    ));
    let mod_b = ClickerRejection {
      enabled: true,
      keys: keys(&["Mod+B"]),
    };
    assert!(is_clicker_rejected_event(
      Some(&mod_b),
      &evm("b", "KeyB", "m"),
      true
    ));
  }

  #[test]
  fn clicker_finds_shortcut_conflicts() {
    let config = create_default_shortcuts_config(ShortcutArrowPreset::LeftRight);
    let found = find_clicker_shortcut_conflicts(&keys(&["PageDown", "ArrowRight", "F5"]), &config);
    assert_eq!(
      conflicts_json(&found),
      json!([{ "binding": "ArrowRight", "actionId": "nextSlide", "actionLabel": "Next Slide" }])
    );

    let several = find_clicker_shortcut_conflicts(
      &keys(&["ArrowRight", "pagedown", "Mod+B", "ctrl+b", "f1", "zzz"]),
      &config,
    );
    assert_eq!(
      conflicts_json(&several),
      json!([
        { "binding": "ArrowRight", "actionId": "nextSlide", "actionLabel": "Next Slide" },
        { "binding": "Mod+B", "actionId": "toggleBlack", "actionLabel": "Toggle Black" },
        { "binding": "F1", "actionId": "toggleCountdownOverlay", "actionLabel": "Countdown Overlay" }
      ])
    );
    let space = find_clicker_shortcut_conflicts(&keys(&["Space"]), &config);
    assert_eq!(
      conflicts_json(&space),
      json!([{ "binding": "Space", "actionId": "nextSlide", "actionLabel": "Next Slide" }])
    );
    assert!(find_clicker_shortcut_conflicts(&[], &config).is_empty());
    assert!(find_clicker_shortcut_conflicts(&keys(&["zzz", ""]), &config).is_empty());
  }

  #[test]
  fn clicker_action_meta_matches_react_table() {
    use ShortcutGroup::{Countdown, Navigation, Sections, ShowStates, Workspace};
    let table = [
      ("Next Slide", Navigation),
      ("Previous Slide", Navigation),
      ("Next Group", Navigation),
      ("Previous Group", Navigation),
      ("Toggle Black", ShowStates),
      ("Toggle Logo", ShowStates),
      ("Toggle Clear", ShowStates),
      ("Clear All", ShowStates),
      ("Toggle Bottom Bin", Workspace),
      ("New Song", Workspace),
      ("Countdown Overlay", Countdown),
      ("Toggle Output Window", Workspace),
      ("Toggle Stage Window", Workspace),
      ("Toggle Confidence Window", Workspace),
      ("Countdown Start / Pause", Countdown),
      ("Countdown Reset", Countdown),
      ("Quick Text Slide", Workspace),
      ("Jump to Section 1", Sections),
      ("Jump to Section 2", Sections),
      ("Jump to Section 3", Sections),
      ("Jump to Section 4", Sections),
      ("Jump to Section 5", Sections),
      ("Jump to Section 6", Sections),
      ("Jump to Section 7", Sections),
      ("Jump to Section 8", Sections),
      ("Jump to Section 9", Sections),
    ];
    assert_eq!(table.len(), SHORTCUT_ACTION_IDS.len());
    for (id, (label, group)) in SHORTCUT_ACTION_IDS.iter().zip(table) {
      let meta = shortcut_action_meta(*id);
      assert_eq!((meta.label, meta.group), (label, group), "action {id:?}");
    }
  }

  #[test]
  fn trimc_shortcuts_binding() {
    assert_eq!(normalize_shortcut_binding("\u{85}ctrl+b").as_deref(), None);
    assert_eq!(normalize_shortcut_binding("ctrl+b\u{85}").as_deref(), None);
    assert_eq!(
      normalize_shortcut_binding("\u{feff}ctrl+b").as_deref(),
      Some("Mod+B")
    );
    assert_eq!(normalize_shortcut_binding("ctrl+\u{85}b").as_deref(), None);
    assert_eq!(
      normalize_shortcut_binding("ctrl+\u{feff}b").as_deref(),
      Some("Mod+B")
    );
    assert_eq!(normalize_shortcut_binding("\u{85}").as_deref(), None);
    assert_eq!(normalize_shortcut_binding("ctrl+\u{85}").as_deref(), None);
  }
}
