//! core::tags -- Pure comma-separated tag input helper.
//! Layer: core  Rank: 0 (std only)
//! Invariant: existing tags keep their order and spelling; new tags are trimmed and unique ignoring case.

use std::collections::HashSet;

/// Split `raw_input` on commas and append each trimmed, non-empty part to a copy of `existing`
/// unless a tag with the same lowercase text is already there (or was just added).
#[must_use]
pub fn append_unique_tags(existing: &[String], raw_input: &str) -> Vec<String> {
  let mut next = existing.to_vec();
  let mut seen: HashSet<String> = existing.iter().map(|tag| tag.to_lowercase()).collect();
  for part in raw_input.split(',') {
    let candidate = crate::js_text::js_trim(part);
    if candidate.is_empty() {
      continue;
    }
    if seen.insert(candidate.to_lowercase()) {
      next.push(candidate.to_string());
    }
  }
  next
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
  use super::*;

  fn tags(list: &[&str]) -> Vec<String> {
    list.iter().map(|tag| tag.to_string()).collect()
  }

  #[test]
  fn misc_append_adds_trimmed_unique_tags_in_order() {
    assert_eq!(
      append_unique_tags(
        &tags(&["Hymn", "Sunday"]),
        "sunday, Easter ,, easter,  New  "
      ),
      tags(&["Hymn", "Sunday", "Easter", "New"])
    );
    assert_eq!(append_unique_tags(&tags(&[]), "a,b,A"), tags(&["a", "b"]));
    assert_eq!(append_unique_tags(&tags(&["x"]), " , ,"), tags(&["x"]));
    assert_eq!(append_unique_tags(&tags(&["x"]), ""), tags(&["x"]));
    assert_eq!(
      append_unique_tags(&tags(&["A", "a"]), "a"),
      tags(&["A", "a"])
    );
  }

  #[test]
  fn misc_append_compares_lowercase_unicode() {
    assert_eq!(
      append_unique_tags(&tags(&["Éclair"]), "éclair, ÉCLAIR, straße, STRASSE"),
      tags(&["Éclair", "straße", "STRASSE"])
    );
  }

  #[test]
  fn trim232_tags_like_js() {
    assert_eq!(
      append_unique_tags(&tags(&["a"]), "\u{feff}A,\u{feff}b\u{feff},\u{feff},\u{85}"),
      tags(&["a", "b", "\u{85}"])
    );
  }
}
