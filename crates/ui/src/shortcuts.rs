//! ui::shortcuts -- pure keyboard shortcut router for the control window.
//! Layer: ui  Rank: 0 (no Slint types; depends only on std)
//! Invariant: Blocked chords never reach the app (no reload, no devtools); Dispatched labels are exact.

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

/// Builds the display label for a chord, such as `"Ctrl+Shift+F5"` or `"Cmd+F"`.
///
/// # Side Effects
/// None. Pure function.
#[must_use]
pub fn format_shortcut(chord: &KeyChord, is_macos: bool) -> String {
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
}
