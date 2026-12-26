//! presenting_core::blank_drafts -- blank template and stage layout drafts for the "New" buttons.
//! Layer: core  Rank: 1 (pure; core::types and js_text only)
//! Invariant: same ids and names as presenting-app `createBlankTemplate` / `createBlankStageLayout`.

use unicode_normalization::UnicodeNormalization;

use crate::js_text::js_trim;
use crate::types::{
  StageLayout, Template, TransitionKind, TransitionSpec, default_stage_layout, default_template,
};

/// React `createBlankTemplate(name)`.
#[must_use]
pub fn create_blank_template(name: &str) -> Template {
  Template {
    schema_version: 1,
    id: String::new(),
    name: name.to_string(),
    tags: None,
    category: None,
    transition: TransitionSpec {
      transition_type: TransitionKind::Fade,
      duration_ms: 300.0,
    },
    show_verse_numbers: None,
    elements: default_template().elements,
  }
}

/// React `createBlankStageLayout(name)`; `now_ms` is `Date.now()`.
#[must_use]
pub fn create_blank_stage_layout(name: &str, now_ms: i64) -> StageLayout {
  let trimmed = js_trim(name);
  let final_name = if trimmed.is_empty() {
    "Custom Stage"
  } else {
    trimmed
  };

  let mut slug = String::new();
  for c in final_name
    .nfkd()
    .filter(|c| !('\u{300}'..='\u{36f}').contains(c))
    .flat_map(char::to_lowercase)
  {
    if c.is_ascii_lowercase() || c.is_ascii_digit() {
      slug.push(c);
    } else if !slug.ends_with('-') {
      slug.push('-');
    }
  }
  let trimmed_slug = slug.trim_matches('-');
  let base_slug = if trimmed_slug.is_empty() {
    "custom-stage"
  } else {
    trimmed_slug
  };

  let millis = u64::try_from(now_ms).unwrap_or(0);
  let b36 = to_base36(millis);
  let suffix = if b36.len() > 4 {
    &b36[b36.len() - 4..]
  } else {
    b36.as_str()
  };

  StageLayout {
    id: format!("{base_slug}-{suffix}"),
    name: final_name.to_string(),
    ..default_stage_layout()
  }
}

fn to_base36(mut n: u64) -> String {
  const DIGITS: &[u8; 36] = b"0123456789abcdefghijklmnopqrstuvwxyz";
  if n == 0 {
    return String::from("0");
  }
  let mut chars = Vec::new();
  while n > 0 {
    let idx = usize::try_from(n % 36).unwrap_or(0);
    chars.push(char::from(DIGITS[idx]));
    n /= 36;
  }
  chars.into_iter().rev().collect()
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
  use super::*;

  #[test]
  fn template() {
    let actual = create_blank_template("N");
    let expected = Template {
      schema_version: 1,
      id: String::new(),
      name: "N".to_string(),
      tags: None,
      category: None,
      transition: TransitionSpec {
        transition_type: TransitionKind::Fade,
        duration_ms: 300.0,
      },
      show_verse_numbers: None,
      elements: default_template().elements,
    };
    assert_eq!(actual, expected);
  }

  #[test]
  fn stage_layout_ids() {
    let cases = [
      (
        "Sunday Stage",
        1_766_400_000_000_i64,
        "sunday-stage-yayo",
        "Sunday Stage",
      ),
      (
        "  Sunday Stage  ",
        1_766_400_000_000,
        "sunday-stage-yayo",
        "Sunday Stage",
      ),
      ("", 1_766_400_000_000, "custom-stage-yayo", "Custom Stage"),
      (
        "   ",
        1_766_400_000_000,
        "custom-stage-yayo",
        "Custom Stage",
      ),
      (
        "Caf\u{e9} \u{dc}n\u{ef}!!",
        1_766_400_000_000,
        "cafe-uni-yayo",
        "Caf\u{e9} \u{dc}n\u{ef}!!",
      ),
      ("!!!", 1_766_400_000_000, "custom-stage-yayo", "!!!"),
      ("Stage 2 -- Main", 0, "stage-2-main-0", "Stage 2 -- Main"),
      ("Stage", 46_656, "stage-1000", "Stage"),
      ("Stage", 1_679_616, "stage-0000", "Stage"),
      ("Stage", 1_679_617, "stage-0001", "Stage"),
      ("---a---", 35, "a-z", "---a---"),
      (
        "\u{65e5}\u{672c}\u{8a9e}",
        1_766_400_000_000,
        "custom-stage-yayo",
        "\u{65e5}\u{672c}\u{8a9e}",
      ),
      (
        "\u{ff21}\u{ff42}\u{ff43}\u{ff11}",
        1_766_400_000_000,
        "abc1-yayo",
        "\u{ff21}\u{ff42}\u{ff43}\u{ff11}",
      ),
      ("\u{1c5} x", 1_766_400_000_000, "dz-x-yayo", "\u{1c5} x"),
      ("\u{a0}Tab\u{a0}", 1_766_400_000_000, "tab-yayo", "Tab"),
    ];
    let default_items = default_stage_layout().items;
    assert_eq!(default_items.len(), 6);
    for (name, now_ms, expected_id, expected_name) in cases {
      let actual = create_blank_stage_layout(name, now_ms);
      assert_eq!(actual.schema_version, 1);
      assert_eq!(actual.id, expected_id);
      assert_eq!(actual.name, expected_name);
      assert_eq!(actual.items, default_items);
    }
  }
}
