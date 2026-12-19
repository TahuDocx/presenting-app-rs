# Card 038: vertical split, media preview width, layout clamp, limits
Milestone: M1 (workspace splitters: the resize helpers `ui::resize` does not have yet)
Tier: small
Size: large
Crate: presenting-ui
Filter: resize_rest_
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\ui\src\resize.rs
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\ui\tests\resize.rs

`resize.rs` already has `WorkspaceLimits` (partly), `ColumnSide`, `clamp_f32`, `compute_horizontal_column_width`,
`compute_bottom_bin_height` and their tests. Do not change any of them; only add. Read both files first.

## Goal

`compute_horizontal_column_width_with_min`, `compute_vertical_split_pct`, `compute_media_preview_width`,
`clamp_workspace_layout` and the missing `WorkspaceLimits` constants give the same numbers as React's `resize.ts`.

## Read (React, read only, only these lines)

- C:\Users\yahuariel\Documents\Code\presenting-app\src\renderer\lib\resize.ts lines 8-27: `WORKSPACE_LIMITS`
- C:\Users\yahuariel\Documents\Code\presenting-app\src\renderer\lib\resize.ts lines 38-70: `computeHorizontalColumnWidth` (the `min_override_px` argument)
- C:\Users\yahuariel\Documents\Code\presenting-app\src\renderer\lib\resize.ts lines 88-174: `computeVerticalSplitPct`, `computeMediaPreviewWidth`, `clampWorkspaceLayout`
- C:\Users\yahuariel\Documents\Code\presenting-app\tests\renderer\lib\resize.test.ts lines 34-168: the React cases

## Rust shape (copy exactly; you write only the function bodies)

In `src/resize.rs`: add `use presenting_core::settings::WorkspaceLayout;` after the module banner, add these constants to
the existing `impl WorkspaceLimits` block after `MEDIA_MIN_MAIN_PX` (percent limits are `f64`, pixel limits `f32`):

    pub const VERTICAL_MIN_PCT: f64 = 20.0;
    pub const VERTICAL_MAX_PCT: f64 = 80.0;
    pub const LIBRARY_MIN_HEIGHT_PX: f32 = 160.0;
    pub const SERVICE_MIN_HEIGHT_PX: f32 = 140.0;
    pub const PREVIEW_MIN_HEIGHT_PX: f32 = 268.0;
    pub const INSPECTOR_MIN_HEIGHT_PX: f32 = 140.0;

and add at the end of the file:

    /// Like `compute_horizontal_column_width`, with an optional dynamic floor `min_override_px` that raises the
    /// column minimum (`max(side minimum, override)`); when the floor exceeds the maximum the floor wins.
    #[must_use]
    pub fn compute_horizontal_column_width_with_min(
      start_width_px: f32,
      delta_x_px: f32,
      side: ColumnSide,
      container_width_px: f32,
      other_column_px: f32,
      min_override_px: Option<f32>,
    ) -> f32

    /// Compute the clamped vertical split percentage, rounded to 1 decimal, optionally keeping `min_top_px`
    /// and `min_bottom_px` of height. A zero or negative `column_height_px` only clamps `start_pct`.
    #[must_use]
    pub fn compute_vertical_split_pct(
      start_pct: f64,
      delta_y_px: f64,
      column_height_px: f64,
      min_top_px: f64,
      min_bottom_px: f64,
    ) -> f64

    /// Compute the clamped Media Bin preview pane width when its left splitter is dragged
    /// (dragging left, a negative delta, grows the pane); the main media area keeps `MEDIA_MIN_MAIN_PX`.
    #[must_use]
    pub fn compute_media_preview_width(
      start_width_px: f32,
      delta_x_px: f32,
      container_width_px: f32,
    ) -> f32

    /// Clamp every numeric dimension of `layout` into the `WorkspaceLimits` ranges (pixels rounded to whole
    /// numbers, percentages to one decimal); the flag and tab id are copied. An absent media preview width counts as 220.
    #[must_use]
    pub fn clamp_workspace_layout(layout: &WorkspaceLayout) -> WorkspaceLayout

Private helpers you add: `fn round_one_decimal(value: f64) -> f64` (`(value * 10.0).round() / 10.0`) and
`fn clamp_pct(value: f64, min: f64, max: f64) -> f64` (the `f64` twin of `clamp_f32`: NaN or `min > max` gives `min`).
`WorkspaceLayout` is `presenting_core::settings::WorkspaceLayout` (pixels `u32`, percentages `f64`,
`media_preview_width_px: Option<u32>`, `active_bottom_tab: String`; it has `Default` = React's `DEFAULT_WORKSPACE_LAYOUT`).

## Tests

Write first, appended to `crates/ui/tests/resize.rs` (do not touch the existing tests; add the new names to its `use`
line: `clamp_workspace_layout, compute_horizontal_column_width_with_min, compute_media_preview_width,
compute_vertical_split_pct` and `presenting_core::settings::WorkspaceLayout`). Every test name starts with `resize_rest_`.
All numbers are `f32` (`f64` for the vertical split and the layout percentages).

- `resize_rest_horizontal_with_min_override` (`start, delta, side, container, other, min_override` -> width):
  (380, 200, Right, 1400, 260, Some(330)) 330; (330, -200, Right, 900, 300, Some(330)) 330; (200, 0, Left, 1200, 340, Some(230)) 230;
  (260, 0, Left, 1200, 340, Some(500)) 500; and with `None`: (260, 40, Left, 1200, 340) 300; (260, -200, Left, 1200, 340) 180;
  (260, 400, Left, 1400, 340) 420; (200, 200, Left, 900, 340) 240; (200, 200, Left, 700, 340) 180; (340, -60, Right, 1400, 260) 400;
  (340, 200, Right, 1400, 260) 260; (340, -300, Right, 1400, 260) 520; (280, -150, Right, 900, 260) 320
- `resize_rest_vertical_split_pct` (`start, delta, height, min_top, min_bottom` -> pct): (50, 50, 500, 0, 0) 60; (50, 33, 300, 0, 0) 61;
  (50, 10, 300, 0, 0) 53.3; (50, -200, 400, 0, 0) 20; (50, 200, 400, 0, 0) 80; (50, 100, 0, 0, 0) 50; (95, 100, -10, 0, 0) 80;
  (60, -200, 500, 248, 140) 49.6; (60, 200, 500, 248, 140) 72; (60, -200, 320, 248, 140) 77.5; (50, 0, 300, 0, 0) 50;
  (50.04, 0, 300, 0, 0) 50; (12, 0, 0, 0, 0) 20; (33.35, 0, 0, 0, 0) 33.4; (52.34, 0, 0, 0, 0) 52.3; (50, 1, 300, 0, 0) 50.3
- `resize_rest_media_preview_width` (`start, delta, container` -> width): (220, -80, 1200) 300; (220, 200, 1200) `MEDIA_PREVIEW_MIN_PX`;
  (220, -400, 1200) `MEDIA_PREVIEW_MAX_PX`; (220, -200, 560) 240; (220, -200, 420) `MEDIA_PREVIEW_MIN_PX`; (220.4, 0, 1200) 220; (500, 0, 1200) 480
- `resize_rest_limits_constants`: `VERTICAL_MIN_PCT` 20, `VERTICAL_MAX_PCT` 80, `LIBRARY_MIN_HEIGHT_PX` 160, `SERVICE_MIN_HEIGHT_PX` 140,
  `PREVIEW_MIN_HEIGHT_PX` 268, `INSPECTOR_MIN_HEIGHT_PX` 140
- `resize_rest_bottom_bin_react_values` (existing `compute_bottom_bin_height(start, delta, container)`): (220, -40, 900) 260; (220, 200, 900) 120;
  (220, -400, 900) 420; (180, -200, 480) 260; (150, -200, 280) 120
- `resize_rest_clamp_layout_clamps_all_and_keeps_flags`. Helper `fn layout(left: u32, right: u32, library: f64, preview: f64, bottom: u32, media: Option<u32>) -> WorkspaceLayout`
  (flag false, tab `"songs"`). (1) input = `layout(50, 999, 5.0, 95.0, 999, Some(999))` with `bottom_bin_collapsed: true`, tab `"bible"`;
  result == `layout(180, 520, 20.0, 80.0, 420, Some(480))` with the same flag true and tab `"bible"`;
  (2) `clamp_workspace_layout(&WorkspaceLayout::default()) == WorkspaceLayout::default()`;
  (3) `layout(260, 340, 50.0, 52.0, 256, None)` -> `layout(260, 340, 50.0, 52.0, 256, Some(220))`;
  (4) `layout(260, 340, 33.35, 52.34, 256, Some(100))` -> `layout(260, 340, 33.4, 52.3, 256, Some(184))`;
  (5) `layout(421, 259, 50.0, 52.0, 119, Some(183))` -> `layout(420, 260, 50.0, 52.0, 120, Some(184))`

Vectors verified: `& "$env:APPDATA\fnm\node-versions\v26.13.1\installation\node.exe" node_modules/vitest/vitest.mjs run tests/renderer/lib/resize.test.ts`
-> `Tests  11 passed (11)`; the extra values were printed from `resize.ts` bundled with esbuild
(`node.exe node_modules/esbuild/bin/esbuild src/renderer/lib/resize.ts --bundle --platform=node --format=cjs --outfile=<scratch>.js`), node 26,
2026-12-18; reference Rust bodies gave 0 mismatches (existing functions included).
Dry run: shapes + tests compile (cargo test --no-run), 2026-12-18.

## Port notes

- `Math.round` and `f32::round` agree for the non-negative values here; the percent rounding is `round(x * 10) / 10` in `f64`.
- With `min_override_px` the TS min is `max(side min, override ?? 0)` and `upper = min(side max, max(min_px, container - other - MIN_CENTER_PX))`;
  if `min_px > upper`, `clamp_f32` returns `min_px` (so (260, 0, Left, .., Some(500)) is 500, above the side maximum).
- Right column: `raw = start - delta`; left column: `raw = start + delta`.
- `computeVerticalSplitPct`: `min_pct = max(20, min_top / height * 100)`, `max_pct = min(80, (height - min_bottom) / height * 100)`,
  `next = start + delta / height * 100`; when `min_pct > max_pct` the result is `min(80, min_pct)`, else `clamp_pct(next, min_pct, max_pct)`; then round to 1 decimal.
  `height <= 0` returns `round_one_decimal(clamp_pct(start, 20, 80))`.
- `mediaPreviewWidthPx ?? 220`: `layout.media_preview_width_px.unwrap_or(220)`; the result always has `Some(..)`.
- Pixel fields are `u32` in `WorkspaceLayout`: convert with `as f32`, clamp with `clamp_f32`, `.round()`, then `as u32`.
- Clippy (`collapsible_if`, edition 2024): write `if let Some(x) = a && cond { .. }`, not a nested `if` inside `if let`.

## Edits outside the new code

- None.

## Out of scope

- `isMacPlatform` and platform detection, changing the existing functions or their tests, Slint wiring, Cargo.toml.
