//! presenting_core::js_text -- JS-compatible whitespace (`\s`, `trim`) for 1:1 React parity.
//! Layer: core  Rank: 0 (workspace leaf; no fs, db, gpu, or ui deps)

/// True for the 25 chars JS `\s` matches: Rust `is_whitespace` plus U+FEFF, minus U+0085.
#[must_use]
pub fn is_js_whitespace(c: char) -> bool {
  c == '\u{feff}' || (c != '\u{85}' && c.is_whitespace())
}

/// JS `String.prototype.trim`.
#[must_use]
pub fn js_trim(s: &str) -> &str {
  s.trim_matches(is_js_whitespace)
}

/// JS `String.prototype.trimStart`.
#[must_use]
pub fn js_trim_start(s: &str) -> &str {
  s.trim_start_matches(is_js_whitespace)
}

/// JS `String.prototype.trimEnd`.
#[must_use]
pub fn js_trim_end(s: &str) -> &str {
  s.trim_end_matches(is_js_whitespace)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
  use super::*;

  #[test]
  fn js_text_whitespace_set() {
    let actual: Vec<u32> = (0..=0x10_FFFF_u32)
      .filter_map(char::from_u32)
      .filter(|&c| is_js_whitespace(c))
      .map(u32::from)
      .collect();
    let expected: Vec<u32> = [
      0x9, 0xa, 0xb, 0xc, 0xd, 0x20, 0xa0, 0x1680, 0x2000, 0x2001, 0x2002, 0x2003, 0x2004, 0x2005,
      0x2006, 0x2007, 0x2008, 0x2009, 0x200a, 0x2028, 0x2029, 0x202f, 0x205f, 0x3000, 0xfeff,
    ]
    .to_vec();
    assert_eq!(actual.len(), 25);
    assert_eq!(actual, expected);
    assert!(!is_js_whitespace('\u{85}'));
    assert!(!is_js_whitespace('\u{200b}'));
  }

  #[test]
  fn js_text_trim() {
    assert_eq!(js_trim("\u{feff} x \u{feff}"), "x");
    assert_eq!(js_trim_start("\u{feff} x \u{feff}"), "x \u{feff}");
    assert_eq!(js_trim_end("\u{feff} x \u{feff}"), "\u{feff} x");
    assert_eq!(js_trim("\u{85}x\u{85}"), "\u{85}x\u{85}");
    assert_eq!(js_trim("\u{a0}x\u{3000}"), "x");
    assert_eq!(js_trim("\u{200b}x"), "\u{200b}x");
  }
}
