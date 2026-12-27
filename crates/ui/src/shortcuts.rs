//! ui::shortcuts -- pure keyboard shortcut router for the control window.
//! Layer: ui  Rank: 0 (no Slint types; depends only on std and presenting_core)
//! Invariant: Blocked chords never reach the app (no reload, no devtools); Dispatched labels are exact.

use presenting_core::shortcuts::{
  ShortcutActionId, ShortcutEventLike, ShortcutsConfig, format_shortcut_label,
  parse_keyboard_event_to_shortcut, resolve_shortcut_action,
};

/// A key press with its modifier state, independent of the windowing toolkit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyChord {
  /// Key text as delivered by the event layer, such as `"F5"`, `"r"` or `"R"`.
  pub key: String,
  /// Control key held.
  pub ctrl: bool,
  /// Shift key held.
  pub shift: bool,
  /// Alt / Option key held.
  pub alt: bool,
  /// Meta key held (Cmd on macOS, Windows key elsewhere).
  pub meta: bool,
}

/// Result of routing one key chord.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShortcutOutcome {
  /// The app handles the chord; `label` is the human-readable shortcut name.
  Dispatched {
    /// Display label such as `"Ctrl+F"`.
    label: String,
  },
  /// The chord is swallowed and does nothing (reload, zoom, print, ...).
  Blocked,
  /// The chord is not a shortcut the app knows; it is left to the window.
  Unhandled,
}

/// Decides what a key chord means for the app.
///
/// The accelerator is Cmd (`meta`) on macOS and Ctrl elsewhere.
///
/// # Side Effects
/// None. Pure function.
#[must_use]
pub fn route_key(chord: &KeyChord, is_macos: bool) -> ShortcutOutcome {
  let (accel, other_accel) = if is_macos {
    (chord.meta, chord.ctrl)
  } else {
    (chord.ctrl, chord.meta)
  };
  if other_accel {
    return ShortcutOutcome::Unhandled;
  }
  let key = chord.key.as_str();
  if accel && !chord.alt {
    if is_blocked_accel_key(key) {
      return ShortcutOutcome::Blocked;
    }
    if key == "F5" || (is_letter(key, 'f') && !chord.shift) {
      return ShortcutOutcome::Dispatched {
        label: format_shortcut(chord, is_macos),
      };
    }
    return ShortcutOutcome::Unhandled;
  }
  if !accel && !chord.ctrl && !chord.shift && !chord.alt && !chord.meta && key == "F5" {
    return ShortcutOutcome::Dispatched {
      label: "F5".to_string(),
    };
  }
  ShortcutOutcome::Unhandled
}

/// The signs of Shift with 1 to 9 and 0 on a US keyboard.
const SHIFTED_DIGITS: [(&str, &str); 10] = [
  ("!", "Digit1"),
  ("@", "Digit2"),
  ("#", "Digit3"),
  ("$", "Digit4"),
  ("%", "Digit5"),
  ("^", "Digit6"),
  ("&", "Digit7"),
  ("*", "Digit8"),
  ("(", "Digit9"),
  (")", "Digit0"),
];

/// The chord as a core keyboard event. The event layer gives no physical key, so `code` is only known for
/// Shift with a number.
///
/// shortcut: US keyboards only; other layouts need the scan code from winit.
#[must_use]
pub fn chord_to_event(chord: &KeyChord) -> ShortcutEventLike<'_> {
  let mut digits = SHIFTED_DIGITS.into_iter();
  let digit = digits.find(|(sign, _)| chord.shift && chord.key == *sign);
  ShortcutEventLike {
    key: &chord.key,
    code: digit.map_or("", |(_, code)| code),
    ctrl_key: chord.ctrl,
    meta_key: chord.meta,
    alt_key: chord.alt,
    shift_key: chord.shift,
  }
}

/// The action the keymap `config` binds to `chord`, or `None`.
#[must_use]
pub fn resolve_chord_action(
  chord: &KeyChord,
  config: &ShortcutsConfig,
  is_macos: bool,
) -> Option<ShortcutActionId> {
  resolve_shortcut_action(config, &chord_to_event(chord), is_macos)
}

/// Builds the display label for a chord, such as `"Ctrl+Shift+F5"` or `"Cmd+F"`.
///
/// Chords the core keymap understands use `format_shortcut_label`; any other chord keeps the
/// older label with `Win`.
///
/// # Side Effects
/// None. Pure function.
#[must_use]
pub fn format_shortcut(chord: &KeyChord, is_macos: bool) -> String {
  if let Some(binding) = parse_keyboard_event_to_shortcut(&chord_to_event(chord), is_macos) {
    return format_shortcut_label(&binding, is_macos);
  }
  let mut parts: Vec<&str> = Vec::new();
  if chord.meta {
    parts.push(if is_macos { "Cmd" } else { "Win" });
  }
  if chord.ctrl {
    parts.push("Ctrl");
  }
  if chord.alt {
    parts.push("Alt");
  }
  if chord.shift {
    parts.push("Shift");
  }
  let key = normalize_key_name(&chord.key);
  let mut label = parts.join("+");
  if !label.is_empty() {
    label.push('+');
  }
  label.push_str(&key);
  label
}

/// Accelerator + key pairs that must never reach the window (reload, zoom, debug).
fn is_blocked_accel_key(key: &str) -> bool {
  is_letter(key, 'r') || is_letter(key, 'p') || matches!(key, "+" | "=" | "-" | "0")
}

/// True when `key` is the single ASCII letter `letter`, in either case.
fn is_letter(key: &str, letter: char) -> bool {
  let mut chars = key.chars();
  match (chars.next(), chars.next()) {
    (Some(c), None) => c.eq_ignore_ascii_case(&letter),
    _ => false,
  }
}

/// Upper-cases single letters so labels read `F`, not `f`; other names pass through.
fn normalize_key_name(key: &str) -> String {
  if key.chars().count() == 1 {
    key.to_ascii_uppercase()
  } else {
    key.to_string()
  }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
  use super::*;

  fn chord(key: &str, ctrl: bool, shift: bool, alt: bool, meta: bool) -> KeyChord {
    KeyChord {
      key: key.to_string(),
      ctrl,
      shift,
      alt,
      meta,
    }
  }

  fn accel(key: &str, is_macos: bool) -> KeyChord {
    if is_macos {
      chord(key, false, false, false, true)
    } else {
      chord(key, true, false, false, false)
    }
  }

  fn accel_shift(key: &str, is_macos: bool) -> KeyChord {
    if is_macos {
      chord(key, false, true, false, true)
    } else {
      chord(key, true, true, false, false)
    }
  }

  fn dispatched(label: &str) -> ShortcutOutcome {
    ShortcutOutcome::Dispatched {
      label: label.to_string(),
    }
  }

  #[test]
  fn reload_chords_are_blocked_on_windows_and_linux() {
    assert_eq!(
      route_key(&accel("r", false), false),
      ShortcutOutcome::Blocked
    );
    assert_eq!(
      route_key(&accel("R", false), false),
      ShortcutOutcome::Blocked
    );
    assert_eq!(
      route_key(&accel_shift("r", false), false),
      ShortcutOutcome::Blocked
    );
    assert_eq!(
      route_key(&accel_shift("R", false), false),
      ShortcutOutcome::Blocked
    );
  }

  #[test]
  fn reload_chords_are_blocked_on_macos_with_cmd() {
    assert_eq!(route_key(&accel("r", true), true), ShortcutOutcome::Blocked);
    assert_eq!(
      route_key(&accel_shift("R", true), true),
      ShortcutOutcome::Blocked
    );
  }

  #[test]
  fn print_and_zoom_chords_are_blocked() {
    for is_macos in [false, true] {
      assert_eq!(
        route_key(&accel("p", is_macos), is_macos),
        ShortcutOutcome::Blocked
      );
      for key in ["+", "=", "-", "0"] {
        assert_eq!(
          route_key(&accel(key, is_macos), is_macos),
          ShortcutOutcome::Blocked
        );
      }
    }
  }

  #[test]
  fn bare_f5_dispatches_plain_label() {
    let bare = chord("F5", false, false, false, false);
    assert_eq!(route_key(&bare, false), dispatched("F5"));
    assert_eq!(route_key(&bare, true), dispatched("F5"));
  }

  #[test]
  fn accel_f5_dispatches_with_platform_label() {
    assert_eq!(route_key(&accel("F5", false), false), dispatched("Ctrl+F5"));
    assert_eq!(route_key(&accel("F5", true), true), dispatched("Cmd+F5"));
  }

  #[test]
  fn accel_shift_f5_dispatches_with_platform_label() {
    assert_eq!(
      route_key(&accel_shift("F5", false), false),
      dispatched("Ctrl+Shift+F5")
    );
    assert_eq!(
      route_key(&accel_shift("F5", true), true),
      dispatched("Cmd+Shift+F5")
    );
  }

  #[test]
  fn accel_f_dispatches_find_label() {
    assert_eq!(route_key(&accel("f", false), false), dispatched("Ctrl+F"));
    assert_eq!(route_key(&accel("F", false), false), dispatched("Ctrl+F"));
    assert_eq!(route_key(&accel("f", true), true), dispatched("Cmd+F"));
  }

  #[test]
  fn other_keys_are_unhandled() {
    assert_eq!(
      route_key(&chord("a", false, false, false, false), false),
      ShortcutOutcome::Unhandled
    );
    assert_eq!(
      route_key(&chord("F6", false, false, false, false), false),
      ShortcutOutcome::Unhandled
    );
    assert_eq!(
      route_key(&chord("F5", false, true, false, false), false),
      ShortcutOutcome::Unhandled
    );
    assert_eq!(
      route_key(&chord("F5", false, false, true, false), false),
      ShortcutOutcome::Unhandled
    );
    assert_eq!(
      route_key(&accel("a", false), false),
      ShortcutOutcome::Unhandled
    );
    assert_eq!(
      route_key(&accel_shift("f", false), false),
      ShortcutOutcome::Unhandled
    );
  }

  #[test]
  fn foreign_accelerator_is_unhandled() {
    // Ctrl+R on macOS is not the accelerator; Cmd+R on Windows is not either.
    assert_eq!(
      route_key(&chord("r", true, false, false, false), true),
      ShortcutOutcome::Unhandled
    );
    assert_eq!(
      route_key(&chord("r", false, false, false, true), false),
      ShortcutOutcome::Unhandled
    );
    assert_eq!(
      route_key(&chord("F5", false, false, false, true), false),
      ShortcutOutcome::Unhandled
    );
  }

  #[test]
  fn format_shortcut_orders_modifiers_and_uppercases_letters() {
    assert_eq!(format_shortcut(&accel("f", false), false), "Ctrl+F");
    assert_eq!(
      format_shortcut(&accel_shift("F5", false), false),
      "Ctrl+Shift+F5"
    );
    assert_eq!(format_shortcut(&accel("F5", true), true), "Cmd+F5");
    assert_eq!(
      format_shortcut(&chord("F5", false, false, false, false), false),
      "F5"
    );
  }

  use presenting_core::shortcuts::{ShortcutArrowPreset, create_default_shortcuts_config};

  fn action_of(chord: &KeyChord, is_macos: bool) -> Option<ShortcutActionId> {
    let config = create_default_shortcuts_config(ShortcutArrowPreset::LeftRight);
    resolve_chord_action(chord, &config, is_macos)
  }

  #[test]
  fn core_chord_resolves_default_actions() {
    // (chord, is_macos, expected); same keymap values as React's resolveShortcutAction tests
    let cases = [
      (
        accel("b", false),
        false,
        Some(ShortcutActionId::ToggleBlack),
      ),
      (accel("b", true), true, Some(ShortcutActionId::ToggleBlack)),
      (accel("b", false), true, None),
      (
        chord(" ", false, false, false, false),
        false,
        Some(ShortcutActionId::NextSlide),
      ),
      (
        chord("ArrowRight", false, false, false, false),
        false,
        Some(ShortcutActionId::NextSlide),
      ),
      (
        chord("ArrowLeft", false, false, false, false),
        false,
        Some(ShortcutActionId::PrevSlide),
      ),
      (
        accel("F5", false),
        false,
        Some(ShortcutActionId::CountdownStartPause),
      ),
      (
        accel_shift("F5", false),
        false,
        Some(ShortcutActionId::CountdownReset),
      ),
      (chord("F5", false, false, false, false), false, None),
      (chord("F5", false, true, false, false), false, None),
      (
        chord("3", false, false, false, false),
        false,
        Some(ShortcutActionId::JumpSection3),
      ),
      (
        accel_shift("T", false),
        false,
        Some(ShortcutActionId::QuickTextSlide),
      ),
      (chord("q", false, false, false, false), false, None),
    ];
    for (key_chord, is_macos, expected) in cases {
      assert_eq!(
        action_of(&key_chord, is_macos),
        expected,
        "chord {key_chord:?} mac {is_macos}"
      );
    }
  }

  #[test]
  fn core_chord_to_event_copies_key_and_modifiers() {
    let held = chord("x", true, false, true, false);
    let event = chord_to_event(&held);
    assert_eq!(event.key, "x");
    assert_eq!(event.code, "");
    assert!(event.ctrl_key && event.alt_key && !event.shift_key && !event.meta_key);
  }

  #[test]
  fn core_format_uses_core_labels_and_keeps_win_fallback() {
    assert_eq!(
      format_shortcut(&chord("ArrowRight", false, false, false, false), false),
      "\u{2192}"
    );
    assert_eq!(
      format_shortcut(&chord("ArrowLeft", false, false, true, false), false),
      "Alt+\u{2190}"
    );
    assert_eq!(
      format_shortcut(&accel_shift("t", true), true),
      "Cmd+Shift+T"
    );
    // Windows key on Windows is not a core binding: the older label stays
    assert_eq!(
      format_shortcut(&chord("f", false, false, false, true), false),
      "Win+F"
    );
    // Ctrl on macOS is not the accelerator: the older label stays
    assert_eq!(
      format_shortcut(&chord("f", true, false, false, false), true),
      "Ctrl+F"
    );
  }
}
