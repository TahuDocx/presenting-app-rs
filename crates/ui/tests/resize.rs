//! tests/resize -- Unit tests for workspace splitter clamping math.
//! Layer: tests  Rank: test (tests ui::resize pure leaf helper)
//! Invariant: Center panel >= 320px and top workspace >= 220px for all drag deltas.

use presenting_ui::resize::{
  ColumnSide, WorkspaceLimits, clamp_f32, compute_bottom_bin_height,
  compute_horizontal_column_width,
};

#[test]
fn clamp_handles_nan_and_inverted_bounds() {
  assert_eq!(clamp_f32(f32::NAN, 10.0, 20.0), 10.0);
  assert_eq!(clamp_f32(15.0, 30.0, 20.0), 30.0);
  assert_eq!(clamp_f32(5.0, 10.0, 20.0), 10.0);
  assert_eq!(clamp_f32(25.0, 10.0, 20.0), 20.0);
  assert_eq!(clamp_f32(15.0, 10.0, 20.0), 15.0);
}

#[test]
fn left_column_respects_min_max_and_center_floor() {
  assert_eq!(
    compute_horizontal_column_width(240.0, -200.0, ColumnSide::Left, 1440.0, 340.0),
    WorkspaceLimits::LEFT_MIN_PX
  );
  assert_eq!(
    compute_horizontal_column_width(240.0, 400.0, ColumnSide::Left, 1440.0, 340.0),
    WorkspaceLimits::LEFT_MAX_PX
  );
  // Narrow 900px window with 340px right col leaves at most 900 - 340 - 320 = 240px for left.
  assert_eq!(
    compute_horizontal_column_width(200.0, 200.0, ColumnSide::Left, 900.0, 340.0),
    240.0
  );
}

#[test]
fn right_column_grows_on_negative_delta_and_clamps() {
  assert_eq!(
    compute_horizontal_column_width(340.0, -60.0, ColumnSide::Right, 1440.0, 240.0),
    400.0
  );
  assert_eq!(
    compute_horizontal_column_width(340.0, 200.0, ColumnSide::Right, 1440.0, 240.0),
    WorkspaceLimits::RIGHT_MIN_PX
  );
  assert_eq!(
    compute_horizontal_column_width(340.0, -500.0, ColumnSide::Right, 1440.0, 240.0),
    WorkspaceLimits::RIGHT_MAX_PX
  );
}

#[test]
fn bottom_bin_grows_on_upward_drag_and_preserves_top_area() {
  assert_eq!(compute_bottom_bin_height(240.0, -40.0, 900.0), 280.0);
  assert_eq!(
    compute_bottom_bin_height(240.0, 300.0, 900.0),
    WorkspaceLimits::BOTTOM_MIN_PX
  );
  assert_eq!(
    compute_bottom_bin_height(240.0, -500.0, 900.0),
    WorkspaceLimits::BOTTOM_MAX_PX
  );
  // Short 480px container caps bottom bin at 480 - 220 = 260px.
  assert_eq!(compute_bottom_bin_height(200.0, -200.0, 480.0), 260.0);
}
