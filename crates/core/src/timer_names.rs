//! presenting_core::timer_names -- User-chosen names for the four built-in timers.
//! Layer: core  Rank: 0  (pure domain helper; zero fs, db, or ui deps)
//! Invariant: Only overrides are stored; a timer without one keeps its default label.

use crate::js_text::js_trim;
use crate::types::TimerState;
use std::collections::BTreeMap;

/// Longest timer name kept (in Unicode scalar values).
pub const TIMER_NAME_MAX_LENGTH: usize = 40;

/// Trim a typed timer name and cap it at `TIMER_NAME_MAX_LENGTH`; blank input yields `""`.
#[must_use]
pub fn normalize_timer_name(input: &str) -> String {
  let trimmed = js_trim(input);
  let capped: String = trimmed.chars().take(TIMER_NAME_MAX_LENGTH).collect();
  js_trim(&capped).to_string()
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

/// Label each timer with its saved name, else the label of the same id in `defaults`, else its own.
/// A saved name that is an empty string still wins (React `??`, not `||`).
#[must_use]
pub fn apply_timer_names(
  timers: &[TimerState],
  defaults: &[TimerState],
  names: &BTreeMap<String, String>,
) -> Vec<TimerState> {
  timers
    .iter()
    .map(|timer| {
      let new_label = names
        .get(&timer.id)
        .cloned()
        .or_else(|| {
          defaults
            .iter()
            .find(|d| d.id == timer.id)
            .and_then(|d| d.label.clone())
        })
        .or_else(|| timer.label.clone());

      TimerState {
        label: new_label,
        ..timer.clone()
      }
    })
    .collect()
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
  use super::*;
  use crate::timers::create_default_timers;
  use crate::types::TimerState;
  use std::collections::BTreeMap;

  fn labels(timers: &[TimerState]) -> Vec<Option<&str>> {
    timers.iter().map(|t| t.label.as_deref()).collect()
  }

  fn names_of(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs
      .iter()
      .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
      .collect()
  }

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

  #[test]
  fn apply_saved_names_and_restore_defaults_for_the_rest() {
    let defaults = create_default_timers();
    let renamed = apply_timer_names(
      &defaults,
      &defaults,
      &names_of(&[("timer-elapsed", "Message")]),
    );
    assert_eq!(
      labels(&renamed),
      [
        Some("Pre-Service"),
        Some("Start 10:00"),
        Some("Message"),
        Some("System Clock")
      ]
    );
    // only the label changes
    assert_eq!(renamed[0], defaults[0]);
    assert_eq!(renamed[2].kind, defaults[2].kind);

    let doors = apply_timer_names(
      &defaults[1..2],
      &defaults,
      &names_of(&[("timer-countdown-to", "Doors")]),
    );
    assert_eq!(labels(&doors), [Some("Doors")]);
  }

  #[test]
  fn apply_edge_values_match_react() {
    let defaults = create_default_timers();
    // an empty saved name still wins
    let empty = apply_timer_names(&defaults, &defaults, &names_of(&[("timer-elapsed", "")]));
    assert_eq!(
      labels(&empty),
      [
        Some("Pre-Service"),
        Some("Start 10:00"),
        Some(""),
        Some("System Clock")
      ]
    );
    // an id with no default keeps its own label; without one it stays unlabelled
    let own = TimerState {
      id: "x".to_string(),
      label: Some("Mine".to_string()),
      ..defaults[0].clone()
    };
    assert_eq!(
      labels(&apply_timer_names(&[own], &defaults, &BTreeMap::new())),
      [Some("Mine")]
    );
    let none = TimerState {
      id: "x".to_string(),
      label: None,
      ..defaults[0].clone()
    };
    assert_eq!(
      labels(&apply_timer_names(&[none], &defaults, &BTreeMap::new())),
      [None]
    );
    // the default label beats the timer's own label
    let custom = TimerState {
      label: Some("Custom".to_string()),
      ..defaults[3].clone()
    };
    assert_eq!(
      labels(&apply_timer_names(&[custom], &defaults, &BTreeMap::new())),
      [Some("System Clock")]
    );
    // a default without a label falls back to the timer's own label
    let unlabelled = TimerState {
      label: None,
      ..defaults[0].clone()
    };
    let own_label = TimerState {
      label: Some("Own".to_string()),
      ..defaults[0].clone()
    };
    assert_eq!(
      labels(&apply_timer_names(
        &[own_label],
        &[unlabelled],
        &BTreeMap::new()
      )),
      [Some("Own")]
    );
  }

  #[test]
  fn trim232_timer_name_like_js() {
    assert_eq!(normalize_timer_name("\u{feff}Sermon\u{feff}"), "Sermon");
    assert_eq!(normalize_timer_name("\u{85}"), "\u{85}");
    let long = format!("{}\u{feff}bc", "a".repeat(39));
    assert_eq!(normalize_timer_name(&long), "a".repeat(39));
  }
}
