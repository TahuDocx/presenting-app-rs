# Card 022: rectangle clamp, safe area, move and 8-handle resize
Milestone: M9 (layout editor geometry; 0..1 normalized rectangles)
Tier: small
Size: large
Crate: presenting-core
Filter: geometry::tests::rects_
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\core\src\geometry.rs (new)
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\core\src\lib.rs

## Goal

`clamp_rect`, `compute_safe_area_rect`, `move_rect` and `resize_rect` give the same rectangles
(to the last bit) as React `geometry.ts`.

## Read (React, read only, only these lines)

- C:\Users\yahuariel\Documents\Code\presenting-app\src\renderer\render\geometry.ts lines 8-15, 42-124:
  `NormalizedRect`, `ResizeHandle`, constants, `round4`, `clamp`, `clampRect`, `computeSafeAreaRect`,
  `moveRect`, `resizeRect`
- C:\Users\yahuariel\Documents\Code\presenting-app\tests\renderer\render\geometry.test.ts lines 19-49
  (move and resize tests) and 108-110 (`computeSafeAreaRect`)

## Rust shape (copy exactly; you write only the function bodies)

    //! presenting_core::geometry -- Normalized (0..1) rectangle math for the layout editor.
    //! Layer: core  Rank: 0  (pure; zero fs, db, or ui deps)
    //! Invariant: rectangles returned stay inside [0, 1] with w >= MIN_ELEMENT_WIDTH, h >= MIN_ELEMENT_HEIGHT.

    /// Smallest allowed element width (fraction of the stage).
    pub const MIN_ELEMENT_WIDTH: f64 = 0.04;
    /// Smallest allowed element height (fraction of the stage).
    pub const MIN_ELEMENT_HEIGHT: f64 = 0.04;
    /// Default snap distance (fraction of the stage); used by card 023.
    pub const DEFAULT_SNAP_THRESHOLD: f64 = 0.022;

    /// A rectangle in stage fractions: every value is 0..1 of the stage width or height.
    #[derive(Debug, Clone, Copy, PartialEq)]
    pub struct NormalizedRect {
      /// Left edge.
      pub x: f64,
      /// Top edge.
      pub y: f64,
      /// Width.
      pub w: f64,
      /// Height.
      pub h: f64,
    }

    /// One of the 8 resize handles (`'nw' | 'n' | 'ne' | 'e' | 'se' | 's' | 'sw' | 'w'` in React).
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum ResizeHandle {
      /// Top left corner.
      Nw,
      /// Top edge.
      N,
      /// Top right corner.
      Ne,
      /// Right edge.
      E,
      /// Bottom right corner.
      Se,
      /// Bottom edge.
      S,
      /// Bottom left corner.
      Sw,
      /// Left edge.
      W,
    }

    /// Round to 4 decimals like React `Math.round(v * 10000) / 10000` (ties go up).
    /// `pub(crate)` because `slide_elements` (card 026) reuses it.
    pub(crate) fn round4(value: f64) -> f64

    /// `min(max, max(min, value))` for finite inputs. `pub(crate)` for card 026.
    pub(crate) fn clamp(value: f64, min: f64, max: f64) -> f64

    /// Clamp into [0, 1]: `w`/`h` into `[MIN, 1]` first, then `x`/`y` into `[0, max(0, 1 - w|h)]`,
    /// every result rounded with `round4`.
    #[must_use]
    pub fn clamp_rect(rect: NormalizedRect) -> NormalizedRect

    /// Title-safe rectangle: `inset = round4(pct / 100)` with `pct` clamped to 0..15 (a non-finite
    /// `safe_area_pct` counts as 0); `x = y = inset`; `w = h = round4(1 - inset * 2)`.
    #[must_use]
    pub fn compute_safe_area_rect(safe_area_pct: f64) -> NormalizedRect

    /// Move by `(dx, dy)` then `clamp_rect`; `w` and `h` unchanged before clamping.
    #[must_use]
    pub fn move_rect(start: NormalizedRect, dx: f64, dy: f64) -> NormalizedRect

    /// Resize from one handle keeping the opposite edges fixed, then `clamp_rect`. Handles with W
    /// move `left` (clamped to `0..right - MIN_W`), with E move `right` (`left + MIN_W..1`), with N
    /// move `top` (`0..bottom - MIN_H`), with S move `bottom` (`top + MIN_H..1`); apply in the order
    /// left, right, top, bottom, each using the already updated values.
    #[must_use]
    pub fn resize_rect(start: NormalizedRect, handle: ResizeHandle, dx: f64, dy: f64) -> NormalizedRect

## Tests

Write first, at the end of geometry.rs, inside `#[cfg(test)] mod tests` with
`#[allow(clippy::unwrap_used, clippy::expect_used)]` and `use super::*;`. Helper:
`fn rect(x: f64, y: f64, w: f64, h: f64) -> NormalizedRect`. Compare with `assert_eq!` on whole
rectangles (exact equality is correct: the expected literals are what `round4` returns). In
`rects_resize_*` tests add `use ResizeHandle::*;`. `r(x,y,w,h)` below means `rect(x,y,w,h)`.

- `rects_clamp_inside_the_stage_with_min_size`: `clamp_rect(r(-1,2,0.01,5))` == `r(0,0,0.04,1)`;
  `clamp_rect(r(0.123456,0.987654,0.5,0.5))` == `r(0.1235,0.5,0.5,0.5)`;
  `clamp_rect(r(0.5,0.5,1.5,0.04))` == `r(0,0.5,1,0.04)`
- `rects_safe_area_inset_and_limits`: `5` -> `r(0.05,0.05,0.9,0.9)`; `25` and `15` ->
  `r(0.15,0.15,0.7,0.7)`; `7.5` -> `r(0.075,0.075,0.85,0.85)`; `-3`, `f64::NAN`, `f64::INFINITY` ->
  `r(0,0,1,1)`
- `rects_move_and_clamp`: start `r(0.2,0.3,0.5,0.4)`: `(0.1,-0.1)` -> `r(0.3,0.2,0.5,0.4)`;
  `(-0.9,-0.9)` -> `r(0,0,0.5,0.4)`; `(0.9,0.9)` -> `r(0.5,0.6,0.5,0.4)`. Tie case: start
  `r(0.1,0.1,0.2,0.2)`, `(0.00004,0.00005)` -> `r(0.1,0.1001,0.2,0.2)`
- `rects_resize_from_all_8_handles`: start `r(0.2,0.2,0.4,0.4)`: `(E,0.1,0)` -> `r(0.2,0.2,0.5,0.4)`;
  `(W,-0.1,0)` -> `r(0.1,0.2,0.5,0.4)`; `(S,0,0.15)` -> `r(0.2,0.2,0.4,0.55)`; `(N,0,-0.05)` ->
  `r(0.2,0.15,0.4,0.45)`; `(Nw,0.1,0.1)` -> `r(0.3,0.3,0.3,0.3)`; `(Se,-0.1,-0.1)` -> `r(0.2,0.2,0.3,0.3)`;
  `(Ne,0.1,-0.1)` -> `r(0.2,0.1,0.5,0.5)`; `(Sw,-0.1,0.1)` -> `r(0.1,0.2,0.5,0.5)`
- `rects_resize_stops_at_min_size_and_stage_edges`: same start: `(W,0.9,0)` -> `r(0.56,0.2,0.04,0.4)`;
  `(N,0,0.9)` -> `r(0.2,0.56,0.4,0.04)`; `(E,-0.9,0)` -> `r(0.2,0.2,0.04,0.4)`; `(S,0,-0.9)` ->
  `r(0.2,0.2,0.4,0.04)`; `(Nw,0.9,0.9)` -> `r(0.56,0.56,0.04,0.04)`; `(Nw,-0.9,-0.9)` -> `r(0,0,0.6,0.6)`;
  `(Ne,0.9,0.9)` -> `r(0.2,0.56,0.8,0.04)`; `(Se,0.9,0.9)` -> `r(0.2,0.2,0.8,0.8)`;
  `(Sw,0.9,0.9)` -> `r(0.56,0.2,0.04,0.8)`; `(Sw,-0.9,-0.9)` -> `r(0,0.2,0.6,0.04)`

Vectors verified: React test file green (`Tests  4 passed (4)`); extra values computed by bundling
geometry.ts with esbuild and running it on node 26 (script `...\scratchpad\writerB\geo_vec.ts`),
2026-12-18.
Dry run: shapes + tests compile (cargo test --no-run), 2026-12-18; reference bodies passed 5/5.

## Port notes

- `Math.round(x)` rounds ties up: write `round4` as `(value * 10000.0 + 0.5).floor() / 10000.0`, never
  `f64::round` (rounds ties away from zero) and never `round_ties_even`.
- JS `Math.min(max, Math.max(min, v))` -> `v.max(min).min(max)` (inputs are finite here; the NaN case is
  handled only in `compute_safe_area_rect` via `is_finite`).
- `handle.includes('w')` -> `matches!(handle, Nw | W | Sw)`; `'e'` -> `Ne | E | Se`; `'n'` -> `Nw | N | Ne`;
  `'s'` -> `Sw | S | Se`.
- `Math.max(0, 1 - w)` -> `(1.0 - w).max(0.0)`.

## Edits outside the new code

- lib.rs: add `pub mod geometry;` after the line `pub mod error;` (keep the `pub mod` lines in
  alphabetical order).

## Out of scope

- `snapRect`, `alignRect`, `reorderElementZ` (card 023), serde derives, UI code, Cargo.toml.
