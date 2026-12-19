# Card 024: auto-shrink text to fit a box
Milestone: M9 (template elements: autoShrink / minSize)
Tier: small
Size: large
Crate: presenting-core
Filter: autofit::tests::fit_
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\core\src\autofit.rs (new)
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\core\src\lib.rs

## Goal

`compute_auto_fit_font_size` returns the largest whole font size that fits, with the text measuring
injected through a `TextWidthMeasurer` trait (React passes a function), same results as React.

## Read (React, read only, only these lines)

- C:\Users\yahuariel\Documents\Code\presenting-app\src\renderer\render\autofit.ts lines 7-127 (solver)
  and 170-173 (the no-canvas fallback width formula; skip the Canvas code at 129-169)
- C:\Users\yahuariel\Documents\Code\presenting-app\tests\renderer\render\autofit.test.ts lines 1-73

## Rust shape (copy exactly; you write only the function bodies)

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
      fn measure(&self, text: &str, font_size_px: f64) -> f64   // body: self(text, font_size_px)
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
    impl TextWidthMeasurer for HeuristicMeasurer { fn measure(&self, text: &str, font_size_px: f64) -> f64 }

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
    pub fn estimate_wrapped_line_count(line: &str, font_size_px: f64, avail_width_px: f64,
      measurer: &dyn TextWidthMeasurer) -> u32

    /// True when all lines fit the box height at `font_size_px`.
    #[must_use]
    pub fn does_text_fit_at_size(input: &AutoFitInput<'_>, font_size_px: f64) -> bool

    /// Largest whole font size in `[min, max]` that fits: `min` = `max(8, floor(min_font_size_px))`,
    /// `max` = `max(min, floor(max_font_size_px))`. No lines or a box with width or height <= 0 gives
    /// `max`; if `max` fits give `max`; if `min` does not fit give `min`; else binary search.
    #[must_use]
    pub fn compute_auto_fit_font_size(input: &AutoFitInput<'_>) -> f64

## Tests

Write first, at the end of autofit.rs, inside `#[cfg(test)] mod tests` with
`#[allow(clippy::unwrap_used, clippy::expect_used)]` and `use super::*;`. Helpers:
`fn mono(text: &str, size: f64) -> f64` = `text.chars().count() as f64 * size * 0.6` (React's
`monoMeasure`); `fn wraps(line, width) -> u32` = `estimate_wrapped_line_count(line, 100.0, width, &mono)`;
`fn lines(items: &[&str]) -> Vec<String>`; `fn input<'a>(lines: &'a [String]) -> AutoFitInput<'a>` with
`box_width_px 400, box_height_px 200, max 64, min 16, line_height 1.25`, the three options `None`,
`measurer: &mono`. Override fields with struct update: `AutoFitInput { box_width_px: 1000.0, ..input(&l) }`.

- `fit_wraps_by_word_boundaries_and_long_words` (`wraps`, width 300 unless noted): `"hello world"` 2;
  `"a b c d"` 2; `"abcdefghijkl"` 3; `""` 1; `"   "` 1; `"  hello   world  "` 2; `"abcdefghijkl ab"` 4;
  `"ab abcdefghijkl cd"` 5; `"ab cd"` 1; `"abc de"` 2; `"abcde"` 1; `("ab", width 0)` 120
- `fit_keeps_max_when_text_fits_and_shrinks_when_overflowing`: `["Amazing Grace"]`, box 1000x400 -> 64.0;
  six times `"For God so loved the whole world"`, box 600x260 -> 31.0, and the height
  `sum(wrapped lines at size) * size * 1.25` is `<= 260` at 31 and `> 260` at 32
- `fit_clamps_to_min_when_even_min_overflows`: twenty times `"Very long scripture passage that
  overflows"`, box 240x100, min 18 -> 18.0
- `fit_padding_gap_extra_and_line_height`: lines `["Amazing Grace","How sweet the sound"]` with the
  default input -> 51.0; `padding_px Some(20)` -> 42.0; `gap_px Some(30)` -> 45.0; `extra_height_px
  Some(80)` -> 35.0; `line_height` 0.0 and `f64::NAN` -> 51.0; `line_height 2.0` -> 35.0;
  `does_text_fit_at_size` at 40 true, at 64 false, with `padding_px Some(150)` at 10 false
- `fit_size_limits_and_empty_input`: same lines: `lines: &[]` -> 64.0; `box_width_px 0` -> 64.0;
  min 80 / max 40 -> 80.0; min 2 with `box_height_px 1` -> 8.0; min 16.9 / max 63.9 -> 51.0
- `fit_heuristic_measurer_widths` (compare with `(a - b).abs() < 1e-9`): default `"ab"` at 100 -> 112;
  bold `"ab"` at 100 -> 120; bold `"abc"` at 10 -> 18; uppercase `"ab"` at 100 -> 112; default
  `"\u{1F600}"` (one emoji) at 100 -> 112 (two UTF-16 units)

Vectors verified: React test file green (`Tests  3 passed (3)`); extra values computed by bundling
autofit.ts with esbuild and running it on node 26 (script `...\scratchpad\writerB\fit_vec.ts`),
2026-12-18.
Dry run: shapes + tests compile (cargo test --no-run), 2026-12-18; reference bodies passed 6/6.

## Port notes

- JS `Math.max(1, x)` -> `x.max(1.0)`; `Math.ceil` -> `f64::ceil` then `as u32` (the only allowed cast,
  on a value >= 1).
- `trim()` + `split(/\s+/)` -> `line.trim()` + `split_whitespace()`; a blank line returns 1 before splitting.
- Binary search works on whole numbers held as `f64`: `mid = ((lo + hi) / 2.0).floor()`; loop
  `while lo <= hi`; fit -> `best = mid; lo = mid + 1.0`, else `hi = mid - 1.0`.
- Wrapped total is `u32`; convert with `f64::from(n)` (no `as`). Gap count is `lines.len() - 1`
  (saturating) times `gap`.
- `lineHeight` falls back to 1.25 unless finite and > 0.
- JS string `.length` is UTF-16 units: `text.encode_utf16().count()` in `HeuristicMeasurer`.

## Edits outside the new code

- lib.rs: add `pub mod autofit;` as the first of the `pub mod` lines (it sorts before all of them).

## Out of scope

- The Canvas 2D measurer, caching, UI code, `Cargo.toml`, wiring into templates.
