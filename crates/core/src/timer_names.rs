//! presenting_core::timer_names -- User-chosen names for the four built-in timers.
//! Layer: core  Rank: 0  (pure domain helper; zero fs, db, or ui deps)
//! Invariant: Only overrides are stored; a timer without one keeps its default label.

use std::collections::BTreeMap;

/// Longest timer name kept (in Unicode scalar values).
pub const TIMER_NAME_MAX_LENGTH: usize = 40;

/// Trim a typed timer name and cap it at `TIMER_NAME_MAX_LENGTH`; blank input yields `""`.
#[must_use]
pub fn normalize_timer_name(input: &str) -> String {
  let trimmed = input.trim();
  let capped: String = trimmed.chars().take(TIMER_NAME_MAX_LENGTH).collect();
  capped.trim().to_string()
}

/// Return an updated override map with `timer_id` set to `input`, or removed when blank.
#[must_use]
pub fn with_timer_name(
  names: &BTreeMap<String, String>,
  timer_id: &str,
  input: &str,
) -> BTreeMap<String, String> {
  let mut next = names.clone();
  let normalized = normalize_timer_name(input);
  if normalized.is_empty() {
    next.remove(timer_id);
  } else {
    next.insert(timer_id.to_string(), normalized);
  }
  next
}

/// Resolve the display label for `timer_id` using `names`, falling back to `default_label`.
#[must_use]
pub fn resolve_timer_label<'a>(
  names: &'a BTreeMap<String, String>,
  timer_id: &str,
  default_label: &'a str,
) -> &'a str {
  names
    .get(timer_id)
    .map(String::as_str)
    .filter(|name| !name.is_empty())
    .unwrap_or(default_label)
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn normalize_trims_and_caps_at_40_chars() {
    assert_eq!(normalize_timer_name("  Sermon  "), "Sermon");
    assert_eq!(normalize_timer_name("   "), "");
    let long = "a".repeat(55);
    assert_eq!(normalize_timer_name(&long).chars().count(), 40);
  }

  #[test]
  fn with_timer_name_inserts_non_empty_and_removes_blank() {
    let empty = BTreeMap::new();
    let added = with_timer_name(&empty, "timer-countdown", "  Worship  ");
    assert_eq!(
      added.get("timer-countdown").map(String::as_str),
      Some("Worship")
    );

    let cleared = with_timer_name(&added, "timer-countdown", "   ");
    assert!(!cleared.contains_key("timer-countdown"));
  }

  #[test]
  fn resolve_timer_label_falls_back_to_default() {
    let mut names = BTreeMap::new();
    names.insert("timer-countdown".to_string(), "Preaching".to_string());
    assert_eq!(
      resolve_timer_label(&names, "timer-countdown", "Countdown"),
      "Preaching"
    );
    assert_eq!(
      resolve_timer_label(&names, "timer-clock", "System Clock"),
      "System Clock"
    );
  }
}
