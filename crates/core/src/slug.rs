//! presenting_core::slug -- ASCII folder slugs for songs and presentations.
//! Layer: core  Rank: 0  (pure; zero fs, db, or ui deps)
//! Invariant: same output as presenting-app `slugifyAscii` / `allocateUniqueSlug`.

use std::collections::HashSet;
use unicode_normalization::UnicodeNormalization;

/// Slug used when the title has no ASCII letter or digit.
pub const UNTITLED_SLUG: &str = "untitled-song";

/// Fold `input` to a lowercase ASCII slug with `-` separators (NFKD, accents dropped).
/// Returns [`UNTITLED_SLUG`] when no ASCII letter or digit is left.
#[must_use]
pub fn slugify_ascii(input: &str) -> String {
  let mut chars: Vec<char> = input
    .nfkd()
    .filter(|c| !('\u{300}'..='\u{36f}').contains(c))
    .collect();

  chars = chars.into_iter().flat_map(char::to_lowercase).collect();

  let mut result = String::new();
  for c in chars {
    if c.is_ascii_lowercase() || c.is_ascii_digit() {
      result.push(c);
    } else if !result.ends_with('-') {
      result.push('-');
    }
  }

  let slug = result.trim_matches('-').to_string();
  if slug.is_empty() {
    UNTITLED_SLUG.to_string()
  } else {
    slug
  }
}

/// Slug of `base_title`, with `-2`, `-3`, ... appended until it is not in `existing_slugs`.
#[must_use]
pub fn allocate_unique_slug(base_title: &str, existing_slugs: &HashSet<String>) -> String {
  let base_slug = slugify_ascii(base_title);
  if !existing_slugs.contains(&base_slug) {
    return base_slug;
  }
  let mut suffix: u32 = 2;
  while existing_slugs.contains(&format!("{base_slug}-{suffix}")) {
    suffix += 1;
  }
  format!("{base_slug}-{suffix}")
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
  use super::*;

  #[test]
  fn slugify_strips_punctuation() {
    assert_eq!(slugify_ascii("Amazing Grace!"), "amazing-grace");
  }

  #[test]
  fn slugify_folds_accents_and_dashes() {
    assert_eq!(
      slugify_ascii("Kásih Bapa — (Live 2026)"),
      "kasih-bapa-live-2026"
    );
  }

  #[test]
  fn slugify_blank_gives_untitled() {
    assert_eq!(slugify_ascii("   ...   "), "untitled-song");
  }

  #[test]
  fn allocate_appends_next_free_suffix() {
    let mut existing = HashSet::new();
    existing.insert("amazing-grace".to_string());
    existing.insert("amazing-grace-2".to_string());
    assert_eq!(
      allocate_unique_slug("Amazing Grace", &existing),
      "amazing-grace-3"
    );
  }

  #[test]
  fn allocate_keeps_free_slug() {
    let mut existing = HashSet::new();
    existing.insert("amazing-grace".to_string());
    existing.insert("amazing-grace-2".to_string());
    assert_eq!(allocate_unique_slug("How Great", &existing), "how-great");
  }
}
