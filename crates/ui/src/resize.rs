//! ui::resize -- Pure workspace splitter math and layout clamping helpers.
//! Layer: ui  Rank: 0  (pure leaf helper; imports nothing outside std)
//! Invariant: Center panel and top workspace area always keep their minimum usable dimensions.

/// Pixel bounds for the ProPresenter-style Control Studio splitters (matching `presenting-app`).
pub struct WorkspaceLimits;

impl WorkspaceLimits {
  pub const LEFT_MIN_PX: f32 = 180.0;
  pub const LEFT_MAX_PX: f32 = 420.0;
  pub const RIGHT_MIN_PX: f32 = 260.0;
  pub const RIGHT_MAX_PX: f32 = 520.0;
  pub const MIN_CENTER_PX: f32 = 320.0;
  pub const BOTTOM_MIN_PX: f32 = 120.0;
  pub const BOTTOM_MAX_PX: f32 = 420.0;
  pub const MIN_TOP_AREA_PX: f32 = 220.0;
  pub const MEDIA_PREVIEW_MIN_PX: f32 = 184.0;
  pub const MEDIA_PREVIEW_MAX_PX: f32 = 480.0;
  pub const MEDIA_MIN_MAIN_PX: f32 = 320.0;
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
