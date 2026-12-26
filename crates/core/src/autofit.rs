//! presenting_core::autofit -- Binary-search text auto-shrink-to-fit solver.
//! Layer: core  Rank: 0  (pure; text measuring is injected through `TextWidthMeasurer`)
//! Invariant: returns the largest whole font size in [min, max] whose wrapped lines fit the box.

/// Measures the width in pixels of `text` drawn at `font_size_px` (React `TextWidthMeasurer`).
/// Any `Fn(&str, f64) -> f64` is a measurer.
pub trait TextWidthMeasurer {
  /// Width of `text` in pixels at `font_size_px`.
  fn measure(&self, text: &str, font_size_px: f64) -> f64;
}

impl<F: Fn(&str, f64) -> f64> TextWidthMeasurer for F {
  /// Width of `text` in pixels at `font_size_px`, delegating to the closure.
  fn measure(&self, text: &str, font_size_px: f64) -> f64 {
    self(text, font_size_px)
  }
}

/// Fallback measurer without a font: width = UTF-16 length * size * 0.6 when `bold`, else 0.56;
/// measures the upper-cased text when `uppercase`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct HeuristicMeasurer {
  /// True when the font weight is >= 700 or `bold`.
  pub bold: bool,
  /// Measure the upper-cased text.
  pub uppercase: bool,
}

impl TextWidthMeasurer for HeuristicMeasurer {
  /// Heuristic width of `text` at `font_size_px` (UTF-16 length times a weight factor).
  fn measure(&self, text: &str, font_size_px: f64) -> f64 {
    let source = if self.uppercase {
      text.to_uppercase()
    } else {
      text.to_string()
    };
    let units = source.encode_utf16().count() as f64;
    let weight_factor = if self.bold { 0.6 } else { 0.56 };
    units * font_size_px * weight_factor
  }
}

/// Input of the solver (`AutoFitInput` in React).
#[derive(Clone, Copy)]
pub struct AutoFitInput<'a> {
  /// Text lines (each may wrap).
  pub lines: &'a [String],
  /// Box width in pixels.
  pub box_width_px: f64,
  /// Box height in pixels.
  pub box_height_px: f64,
  /// Largest font size to try.
  pub max_font_size_px: f64,
  /// Smallest font size to try.
  pub min_font_size_px: f64,
  /// Line-height multiplier.
  pub line_height: f64,
  /// Padding on each side; `None` counts as 0.
  pub padding_px: Option<f64>,
  /// Gap between lines; `None` counts as 0.
  pub gap_px: Option<f64>,
  /// Height reserved for other content; `None` counts as 0.
  pub extra_height_px: Option<f64>,
  /// Text measurer.
  pub measurer: &'a dyn TextWidthMeasurer,
}

/// Visual lines `line` takes in `avail_width_px` at `font_size_px`: at least 1; a blank line is 1;
/// words wrap greedily; a word wider than the box counts `ceil(word_width / width)` lines (width is
/// at least 1).
#[must_use]
pub fn estimate_wrapped_line_count(
  line: &str,
  font_size_px: f64,
  avail_width_px: f64,
  measurer: &dyn TextWidthMeasurer,
) -> u32 {
  let trimmed = crate::js_text::js_trim(line);
  if trimmed.is_empty() {
    return 1;
  }
  let safe_width = avail_width_px.max(1.0);
  let mut line_count: u32 = 0;
  let mut current = String::new();

  for word in trimmed
    .split(crate::js_text::is_js_whitespace)
    .filter(|word| !word.is_empty())
  {
    let word_width = measurer.measure(word, font_size_px);
    if current.is_empty() {
      if word_width > safe_width {
        line_count += (word_width / safe_width).ceil() as u32;
      } else {
        current = word.to_string();
      }
      continue;
    }

    let candidate = format!("{current} {word}");
    if measurer.measure(&candidate, font_size_px) <= safe_width {
      current = candidate;
    } else {
      line_count += 1;
      if word_width > safe_width {
        line_count += (word_width / safe_width).ceil() as u32;
        current.clear();
      } else {
        current = word.to_string();
      }
    }
  }

  if !current.is_empty() {
    line_count += 1;
  }

  line_count.max(1)
}

/// True when all lines fit the box height at `font_size_px`.
#[must_use]
pub fn does_text_fit_at_size(input: &AutoFitInput<'_>, font_size_px: f64) -> bool {
  let padding = input.padding_px.unwrap_or(0.0).max(0.0);
  let gap = input.gap_px.unwrap_or(0.0).max(0.0);
  let extra_h = input.extra_height_px.unwrap_or(0.0).max(0.0);
  let avail_w = (input.box_width_px - padding * 2.0).max(1.0);
  let avail_h = (input.box_height_px - padding * 2.0 - extra_h).max(1.0);
  let line_height = if input.line_height.is_finite() && input.line_height > 0.0 {
    input.line_height
  } else {
    1.25
  };

  let total_wrapped: u32 = input
    .lines
    .iter()
    .map(|line| estimate_wrapped_line_count(line, font_size_px, avail_w, input.measurer))
    .sum();

  let gap_count = input.lines.len().saturating_sub(1) as f64;
  let total_height = f64::from(total_wrapped) * font_size_px * line_height + gap_count * gap;
  total_height <= avail_h
}

/// Largest whole font size in `[min, max]` that fits: `min` = `max(8, floor(min_font_size_px))`,
/// `max` = `max(min, floor(max_font_size_px))`. No lines or a box with width or height <= 0 gives
/// `max`; if `max` fits give `max`; if `min` does not fit give `min`; else binary search.
#[must_use]
pub fn compute_auto_fit_font_size(input: &AutoFitInput<'_>) -> f64 {
  let min_size = 8.0_f64.max(input.min_font_size_px.floor());
  let max_size = min_size.max(input.max_font_size_px.floor());

  if input.lines.is_empty() || input.box_width_px <= 0.0 || input.box_height_px <= 0.0 {
    return max_size;
  }
  if does_text_fit_at_size(input, max_size) {
    return max_size;
  }
  if !does_text_fit_at_size(input, min_size) {
    return min_size;
  }

  let mut lo = min_size;
  let mut hi = max_size;
  let mut best = min_size;

  while lo <= hi {
    let mid = ((lo + hi) / 2.0).floor();
    if does_text_fit_at_size(input, mid) {
      best = mid;
      lo = mid + 1.0;
    } else {
      hi = mid - 1.0;
    }
  }

  best
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
  use super::*;

  /// React `monoMeasure`: each character is `0.6 * size` wide.
  fn mono(text: &str, size: f64) -> f64 {
    text.chars().count() as f64 * size * 0.6
  }

  /// Wrapped line count at size 100 with the mono measurer.
  fn wraps(line: &str, width: f64) -> u32 {
    estimate_wrapped_line_count(line, 100.0, width, &mono)
  }

  #[test]
  fn jsws_autofit_words() {
    assert_eq!(wraps("aaaaaa\u{85}b", 300.0), 2);
    assert_eq!(wraps("aaaaaa\u{feff}b", 300.0), 3);
    assert_eq!(wraps("aaaaaa b", 300.0), 3);
  }

  fn lines(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| s.to_string()).collect()
  }

  fn input<'a>(lines: &'a [String]) -> AutoFitInput<'a> {
    AutoFitInput {
      lines,
      box_width_px: 400.0,
      box_height_px: 200.0,
      max_font_size_px: 64.0,
      min_font_size_px: 16.0,
      line_height: 1.25,
      padding_px: None,
      gap_px: None,
      extra_height_px: None,
      measurer: &mono,
    }
  }

  #[test]
  fn fit_wraps_by_word_boundaries_and_long_words() {
    assert_eq!(wraps("hello world", 300.0), 2);
    assert_eq!(wraps("a b c d", 300.0), 2);
    assert_eq!(wraps("abcdefghijkl", 300.0), 3);
    assert_eq!(wraps("", 300.0), 1);
    assert_eq!(wraps("   ", 300.0), 1);
    assert_eq!(wraps("  hello   world  ", 300.0), 2);
    assert_eq!(wraps("abcdefghijkl ab", 300.0), 4);
    assert_eq!(wraps("ab abcdefghijkl cd", 300.0), 5);
    assert_eq!(wraps("ab cd", 300.0), 1);
    assert_eq!(wraps("abc de", 300.0), 2);
    assert_eq!(wraps("abcde", 300.0), 1);
    assert_eq!(wraps("ab", 0.0), 120);
  }

  #[test]
  fn fit_keeps_max_when_text_fits_and_shrinks_when_overflowing() {
    let short = lines(&["Amazing Grace"]);
    let fits_full = compute_auto_fit_font_size(&AutoFitInput {
      box_width_px: 1000.0,
      box_height_px: 400.0,
      ..input(&short)
    });
    assert_eq!(fits_full, 64.0);

    let long_lines = lines(&[
      "For God so loved the whole world",
      "For God so loved the whole world",
      "For God so loved the whole world",
      "For God so loved the whole world",
      "For God so loved the whole world",
      "For God so loved the whole world",
    ]);
    let long_input = AutoFitInput {
      box_width_px: 600.0,
      box_height_px: 260.0,
      ..input(&long_lines)
    };
    let fitted = compute_auto_fit_font_size(&long_input);
    assert_eq!(fitted, 31.0);

    let total_height_at = |size: f64| -> f64 {
      long_lines
        .iter()
        .map(|line| f64::from(estimate_wrapped_line_count(line, size, 600.0, &mono)))
        .sum::<f64>()
        * size
        * 1.25
    };
    assert!(total_height_at(fitted) <= 260.0);
    assert!(total_height_at(fitted + 1.0) > 260.0);
  }

  #[test]
  fn fit_clamps_to_min_when_even_min_overflows() {
    let huge = lines(&[
      "Very long scripture passage that overflows",
      "Very long scripture passage that overflows",
      "Very long scripture passage that overflows",
      "Very long scripture passage that overflows",
      "Very long scripture passage that overflows",
      "Very long scripture passage that overflows",
      "Very long scripture passage that overflows",
      "Very long scripture passage that overflows",
      "Very long scripture passage that overflows",
      "Very long scripture passage that overflows",
      "Very long scripture passage that overflows",
      "Very long scripture passage that overflows",
      "Very long scripture passage that overflows",
      "Very long scripture passage that overflows",
      "Very long scripture passage that overflows",
      "Very long scripture passage that overflows",
      "Very long scripture passage that overflows",
      "Very long scripture passage that overflows",
      "Very long scripture passage that overflows",
      "Very long scripture passage that overflows",
    ]);
    let clamped = compute_auto_fit_font_size(&AutoFitInput {
      box_width_px: 240.0,
      box_height_px: 100.0,
      min_font_size_px: 18.0,
      ..input(&huge)
    });
    assert_eq!(clamped, 18.0);
  }

  #[test]
  fn fit_padding_gap_extra_and_line_height() {
    let l = lines(&["Amazing Grace", "How sweet the sound"]);
    assert_eq!(compute_auto_fit_font_size(&input(&l)), 51.0);
    assert_eq!(
      compute_auto_fit_font_size(&AutoFitInput {
        padding_px: Some(20.0),
        ..input(&l)
      }),
      42.0
    );
    assert_eq!(
      compute_auto_fit_font_size(&AutoFitInput {
        gap_px: Some(30.0),
        ..input(&l)
      }),
      45.0
    );
    assert_eq!(
      compute_auto_fit_font_size(&AutoFitInput {
        extra_height_px: Some(80.0),
        ..input(&l)
      }),
      35.0
    );
    assert_eq!(
      compute_auto_fit_font_size(&AutoFitInput {
        line_height: 0.0,
        ..input(&l)
      }),
      51.0
    );
    assert_eq!(
      compute_auto_fit_font_size(&AutoFitInput {
        line_height: f64::NAN,
        ..input(&l)
      }),
      51.0
    );
    assert_eq!(
      compute_auto_fit_font_size(&AutoFitInput {
        line_height: 2.0,
        ..input(&l)
      }),
      35.0
    );
    assert!(does_text_fit_at_size(&input(&l), 40.0));
    assert!(!does_text_fit_at_size(&input(&l), 64.0));
    assert!(!does_text_fit_at_size(
      &AutoFitInput {
        padding_px: Some(150.0),
        ..input(&l)
      },
      10.0
    ));
  }

  #[test]
  fn fit_size_limits_and_empty_input() {
    let l = lines(&["Amazing Grace", "How sweet the sound"]);
    let empty: Vec<String> = Vec::new();
    assert_eq!(
      compute_auto_fit_font_size(&AutoFitInput {
        lines: &empty,
        ..input(&l)
      }),
      64.0
    );
    assert_eq!(
      compute_auto_fit_font_size(&AutoFitInput {
        box_width_px: 0.0,
        ..input(&l)
      }),
      64.0
    );
    assert_eq!(
      compute_auto_fit_font_size(&AutoFitInput {
        min_font_size_px: 80.0,
        max_font_size_px: 40.0,
        ..input(&l)
      }),
      80.0
    );
    assert_eq!(
      compute_auto_fit_font_size(&AutoFitInput {
        min_font_size_px: 2.0,
        box_height_px: 1.0,
        ..input(&l)
      }),
      8.0
    );
    assert_eq!(
      compute_auto_fit_font_size(&AutoFitInput {
        min_font_size_px: 16.9,
        max_font_size_px: 63.9,
        ..input(&l)
      }),
      51.0
    );
  }

  #[test]
  fn fit_heuristic_measurer_widths() {
    let default = HeuristicMeasurer::default();
    let bold = HeuristicMeasurer {
      bold: true,
      ..Default::default()
    };
    let upper = HeuristicMeasurer {
      uppercase: true,
      ..Default::default()
    };
    assert!((default.measure("ab", 100.0) - 112.0).abs() < 1e-9);
    assert!((bold.measure("ab", 100.0) - 120.0).abs() < 1e-9);
    assert!((bold.measure("abc", 10.0) - 18.0).abs() < 1e-9);
    assert!((upper.measure("ab", 100.0) - 112.0).abs() < 1e-9);
    assert!((default.measure("\u{1F600}", 100.0) - 112.0).abs() < 1e-9);
  }
}
