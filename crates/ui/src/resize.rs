//! ui::resize -- Pure workspace splitter math and layout clamping helpers.
//! Layer: ui  Rank: 0  (pure leaf helper; imports nothing outside std)
//! Invariant: Center panel and top workspace area always keep their minimum usable dimensions.

use presenting_core::settings::WorkspaceLayout;

/// Pixel bounds for the ProPresenter-style Control Studio splitters (matching `presenting-app`).
pub struct WorkspaceLimits;

impl WorkspaceLimits {
  /// Minimum left column width in pixels.
  pub const LEFT_MIN_PX: f32 = 180.0;
  /// Maximum left column width in pixels.
  pub const LEFT_MAX_PX: f32 = 420.0;
  /// Minimum right column width in pixels.
  pub const RIGHT_MIN_PX: f32 = 260.0;
  /// Maximum right column width in pixels.
  pub const RIGHT_MAX_PX: f32 = 520.0;
  /// Minimum center panel width in pixels.
  pub const MIN_CENTER_PX: f32 = 320.0;
  /// Minimum bottom bin height in pixels.
  pub const BOTTOM_MIN_PX: f32 = 120.0;
  /// Maximum bottom bin height in pixels.
  pub const BOTTOM_MAX_PX: f32 = 420.0;
  /// Minimum height in pixels kept for the upper workspace area.
  pub const MIN_TOP_AREA_PX: f32 = 220.0;
  /// Minimum Media Bin preview pane width in pixels.
  pub const MEDIA_PREVIEW_MIN_PX: f32 = 184.0;
  /// Maximum Media Bin preview pane width in pixels.
  pub const MEDIA_PREVIEW_MAX_PX: f32 = 480.0;
  /// Minimum main media area width in pixels.
  pub const MEDIA_MIN_MAIN_PX: f32 = 320.0;
  /// Minimum vertical split percentage.
  pub const VERTICAL_MIN_PCT: f64 = 20.0;
  /// Maximum vertical split percentage.
  pub const VERTICAL_MAX_PCT: f64 = 80.0;
  /// Minimum library panel height in pixels.
  pub const LIBRARY_MIN_HEIGHT_PX: f32 = 160.0;
  /// Minimum service panel height in pixels.
  pub const SERVICE_MIN_HEIGHT_PX: f32 = 140.0;
  /// Minimum preview panel height in pixels.
  pub const PREVIEW_MIN_HEIGHT_PX: f32 = 268.0;
  /// Minimum inspector panel height in pixels.
  pub const INSPECTOR_MIN_HEIGHT_PX: f32 = 140.0;
}

/// Which vertical column splitter is being dragged.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColumnSide {
  Left,
  Right,
}

/// Clamp `value` to `[min, max]`, safely returning `min` when `value` is NaN or `min > max`.
#[must_use]
pub fn clamp_f32(value: f32, min: f32, max: f32) -> f32 {
  if value.is_nan() || min > max {
    return min;
  }
  value.clamp(min, max)
}

/// Compute clamped left or right column width while protecting the center panel's minimum width.
#[must_use]
pub fn compute_horizontal_column_width(
  start_width_px: f32,
  delta_x_px: f32,
  side: ColumnSide,
  container_width_px: f32,
  other_column_px: f32,
) -> f32 {
  match side {
    ColumnSide::Left => {
      let min_px = WorkspaceLimits::LEFT_MIN_PX;
      let raw = start_width_px + delta_x_px;
      let available =
        (container_width_px - other_column_px - WorkspaceLimits::MIN_CENTER_PX).max(min_px);
      let upper = WorkspaceLimits::LEFT_MAX_PX.min(available);
      clamp_f32(raw, min_px, upper).round()
    }
    ColumnSide::Right => {
      // Dragging the right splitter leftward (negative delta) expands the right column.
      let min_px = WorkspaceLimits::RIGHT_MIN_PX;
      let raw = start_width_px - delta_x_px;
      let available =
        (container_width_px - other_column_px - WorkspaceLimits::MIN_CENTER_PX).max(min_px);
      let upper = WorkspaceLimits::RIGHT_MAX_PX.min(available);
      clamp_f32(raw, min_px, upper).round()
    }
  }
}

/// Compute clamped bottom bin height while preserving the minimum upper workspace height.
#[must_use]
pub fn compute_bottom_bin_height(
  start_height_px: f32,
  delta_y_px: f32,
  container_height_px: f32,
) -> f32 {
  // Dragging upward (negative delta) grows the bottom bin.
  let min_px = WorkspaceLimits::BOTTOM_MIN_PX;
  let raw = start_height_px - delta_y_px;
  let available = (container_height_px - WorkspaceLimits::MIN_TOP_AREA_PX).max(min_px);
  let upper = WorkspaceLimits::BOTTOM_MAX_PX.min(available);
  clamp_f32(raw, min_px, upper).round()
}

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
) -> f32 {
  match side {
    ColumnSide::Left => {
      let min_px = WorkspaceLimits::LEFT_MIN_PX.max(min_override_px.unwrap_or(0.0));
      let raw = start_width_px + delta_x_px;
      let upper = WorkspaceLimits::LEFT_MAX_PX
        .min(min_px.max(container_width_px - other_column_px - WorkspaceLimits::MIN_CENTER_PX));
      clamp_f32(raw, min_px, upper).round()
    }
    ColumnSide::Right => {
      // Dragging the right splitter leftward (negative delta) expands the right column.
      let min_px = WorkspaceLimits::RIGHT_MIN_PX.max(min_override_px.unwrap_or(0.0));
      let raw = start_width_px - delta_x_px;
      let upper = WorkspaceLimits::RIGHT_MAX_PX
        .min(min_px.max(container_width_px - other_column_px - WorkspaceLimits::MIN_CENTER_PX));
      clamp_f32(raw, min_px, upper).round()
    }
  }
}

/// Compute the clamped vertical split percentage, rounded to 1 decimal, optionally keeping `min_top_px`
/// and `min_bottom_px` of height. A zero or negative `column_height_px` only clamps `start_pct`.
#[must_use]
pub fn compute_vertical_split_pct(
  start_pct: f64,
  delta_y_px: f64,
  column_height_px: f64,
  min_top_px: f64,
  min_bottom_px: f64,
) -> f64 {
  if column_height_px <= 0.0 {
    return round_one_decimal(clamp_pct(
      start_pct,
      WorkspaceLimits::VERTICAL_MIN_PCT,
      WorkspaceLimits::VERTICAL_MAX_PCT,
    ));
  }
  let min_pct = WorkspaceLimits::VERTICAL_MIN_PCT.max((min_top_px / column_height_px) * 100.0);
  let max_pct = WorkspaceLimits::VERTICAL_MAX_PCT
    .min(((column_height_px - min_bottom_px) / column_height_px) * 100.0);
  let next_pct = start_pct + (delta_y_px / column_height_px) * 100.0;
  let clamped = if min_pct > max_pct {
    WorkspaceLimits::VERTICAL_MAX_PCT.min(min_pct)
  } else {
    clamp_pct(next_pct, min_pct, max_pct)
  };
  round_one_decimal(clamped)
}

/// Compute the clamped Media Bin preview pane width when its left splitter is dragged
/// (dragging left, a negative delta, grows the pane); the main media area keeps `MEDIA_MIN_MAIN_PX`.
#[must_use]
pub fn compute_media_preview_width(
  start_width_px: f32,
  delta_x_px: f32,
  container_width_px: f32,
) -> f32 {
  // Dragging leftward (negative delta) grows the right-hand Media Preview pane.
  let raw = start_width_px - delta_x_px;
  let upper = WorkspaceLimits::MEDIA_PREVIEW_MAX_PX.min(
    WorkspaceLimits::MEDIA_PREVIEW_MIN_PX
      .max(container_width_px - WorkspaceLimits::MEDIA_MIN_MAIN_PX),
  );
  clamp_f32(raw, WorkspaceLimits::MEDIA_PREVIEW_MIN_PX, upper).round()
}

/// Clamp every numeric dimension of `layout` into the `WorkspaceLimits` ranges (pixels rounded to whole
/// numbers, percentages to one decimal); the flag and tab id are copied. An absent media preview width counts as 220.
#[must_use]
pub fn clamp_workspace_layout(layout: &WorkspaceLayout) -> WorkspaceLayout {
  let clamp_px = |px: u32, min: f32, max: f32| clamp_f32(px as f32, min, max).round() as u32;
  let clamp_pct_one = |pct: f64| {
    round_one_decimal(clamp_pct(
      pct,
      WorkspaceLimits::VERTICAL_MIN_PCT,
      WorkspaceLimits::VERTICAL_MAX_PCT,
    ))
  };
  let media = layout.media_preview_width_px.unwrap_or(220);
  WorkspaceLayout {
    left_column_width_px: clamp_px(
      layout.left_column_width_px,
      WorkspaceLimits::LEFT_MIN_PX,
      WorkspaceLimits::LEFT_MAX_PX,
    ),
    right_column_width_px: clamp_px(
      layout.right_column_width_px,
      WorkspaceLimits::RIGHT_MIN_PX,
      WorkspaceLimits::RIGHT_MAX_PX,
    ),
    library_top_pct: clamp_pct_one(layout.library_top_pct),
    preview_top_pct: clamp_pct_one(layout.preview_top_pct),
    bottom_bin_height_px: clamp_px(
      layout.bottom_bin_height_px,
      WorkspaceLimits::BOTTOM_MIN_PX,
      WorkspaceLimits::BOTTOM_MAX_PX,
    ),
    media_preview_width_px: Some(clamp_px(
      media,
      WorkspaceLimits::MEDIA_PREVIEW_MIN_PX,
      WorkspaceLimits::MEDIA_PREVIEW_MAX_PX,
    )),
    bottom_bin_collapsed: layout.bottom_bin_collapsed,
    active_bottom_tab: layout.active_bottom_tab.clone(),
  }
}

/// Round `value` to one decimal place.
fn round_one_decimal(value: f64) -> f64 {
  (value * 10.0).round() / 10.0
}

/// Clamp `value` to `[min, max]`; NaN or `min > max` gives `min` (the `f64` twin of `clamp_f32`).
fn clamp_pct(value: f64, min: f64, max: f64) -> f64 {
  if value.is_nan() || min > max {
    return min;
  }
  value.clamp(min, max)
}
