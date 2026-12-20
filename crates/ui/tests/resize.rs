//! tests/resize -- Unit tests for workspace splitter clamping math.
//! Layer: tests  Rank: test (tests ui::resize pure leaf helper)
//! Invariant: Center panel >= 320px and top workspace >= 220px for all drag deltas.

use presenting_core::settings::WorkspaceLayout;
use presenting_ui::resize::{
  ColumnSide, WorkspaceLimits, clamp_f32, clamp_workspace_layout, compute_bottom_bin_height,
  compute_horizontal_column_width, compute_horizontal_column_width_with_min,
  compute_media_preview_width, compute_vertical_split_pct,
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

fn layout(
  left: u32,
  right: u32,
  library: f64,
  preview: f64,
  bottom: u32,
  media: Option<u32>,
) -> WorkspaceLayout {
  WorkspaceLayout {
    left_column_width_px: left,
    right_column_width_px: right,
    library_top_pct: library,
    preview_top_pct: preview,
    bottom_bin_height_px: bottom,
    media_preview_width_px: media,
    bottom_bin_collapsed: false,
    active_bottom_tab: "songs".to_string(),
  }
}

#[test]
fn resize_rest_horizontal_with_min_override() {
  let s = ColumnSide::Right;
  let l = ColumnSide::Left;
  assert_eq!(
    compute_horizontal_column_width_with_min(380.0, 200.0, s, 1400.0, 260.0, Some(330.0)),
    330.0
  );
  assert_eq!(
    compute_horizontal_column_width_with_min(330.0, -200.0, s, 900.0, 300.0, Some(330.0)),
    330.0
  );
  assert_eq!(
    compute_horizontal_column_width_with_min(200.0, 0.0, l, 1200.0, 340.0, Some(230.0)),
    230.0
  );
  assert_eq!(
    compute_horizontal_column_width_with_min(260.0, 0.0, l, 1200.0, 340.0, Some(500.0)),
    500.0
  );
  assert_eq!(
    compute_horizontal_column_width_with_min(260.0, 40.0, l, 1200.0, 340.0, None),
    300.0
  );
  assert_eq!(
    compute_horizontal_column_width_with_min(260.0, -200.0, l, 1200.0, 340.0, None),
    180.0
  );
  assert_eq!(
    compute_horizontal_column_width_with_min(260.0, 400.0, l, 1400.0, 340.0, None),
    420.0
  );
  assert_eq!(
    compute_horizontal_column_width_with_min(200.0, 200.0, l, 900.0, 340.0, None),
    240.0
  );
  assert_eq!(
    compute_horizontal_column_width_with_min(200.0, 200.0, l, 700.0, 340.0, None),
    180.0
  );
  assert_eq!(
    compute_horizontal_column_width_with_min(340.0, -60.0, s, 1400.0, 260.0, None),
    400.0
  );
  assert_eq!(
    compute_horizontal_column_width_with_min(340.0, 200.0, s, 1400.0, 260.0, None),
    260.0
  );
  assert_eq!(
    compute_horizontal_column_width_with_min(340.0, -300.0, s, 1400.0, 260.0, None),
    520.0
  );
  assert_eq!(
    compute_horizontal_column_width_with_min(280.0, -150.0, s, 900.0, 260.0, None),
    320.0
  );
}

#[test]
fn resize_rest_vertical_split_pct() {
  let cases: [(f64, f64, f64, f64, f64, f64); 16] = [
    (50.0, 50.0, 500.0, 0.0, 0.0, 60.0),
    (50.0, 33.0, 300.0, 0.0, 0.0, 61.0),
    (50.0, 10.0, 300.0, 0.0, 0.0, 53.3),
    (50.0, -200.0, 400.0, 0.0, 0.0, 20.0),
    (50.0, 200.0, 400.0, 0.0, 0.0, 80.0),
    (50.0, 100.0, 0.0, 0.0, 0.0, 50.0),
    (95.0, 100.0, -10.0, 0.0, 0.0, 80.0),
    (60.0, -200.0, 500.0, 248.0, 140.0, 49.6),
    (60.0, 200.0, 500.0, 248.0, 140.0, 72.0),
    (60.0, -200.0, 320.0, 248.0, 140.0, 77.5),
    (50.0, 0.0, 300.0, 0.0, 0.0, 50.0),
    (50.04, 0.0, 300.0, 0.0, 0.0, 50.0),
    (12.0, 0.0, 0.0, 0.0, 0.0, 20.0),
    (33.35, 0.0, 0.0, 0.0, 0.0, 33.4),
    (52.34, 0.0, 0.0, 0.0, 0.0, 52.3),
    (50.0, 1.0, 300.0, 0.0, 0.0, 50.3),
  ];
  for (start, delta, height, min_top, min_bottom, expected) in cases {
    assert_eq!(
      compute_vertical_split_pct(start, delta, height, min_top, min_bottom),
      expected
    );
  }
}

#[test]
fn resize_rest_media_preview_width() {
  assert_eq!(compute_media_preview_width(220.0, -80.0, 1200.0), 300.0);
  assert_eq!(
    compute_media_preview_width(220.0, 200.0, 1200.0),
    WorkspaceLimits::MEDIA_PREVIEW_MIN_PX
  );
  assert_eq!(
    compute_media_preview_width(220.0, -400.0, 1200.0),
    WorkspaceLimits::MEDIA_PREVIEW_MAX_PX
  );
  assert_eq!(compute_media_preview_width(220.0, -200.0, 560.0), 240.0);
  assert_eq!(
    compute_media_preview_width(220.0, -200.0, 420.0),
    WorkspaceLimits::MEDIA_PREVIEW_MIN_PX
  );
  assert_eq!(compute_media_preview_width(220.4, 0.0, 1200.0), 220.0);
  assert_eq!(compute_media_preview_width(500.0, 0.0, 1200.0), 480.0);
}

#[test]
fn resize_rest_limits_constants() {
  assert_eq!(WorkspaceLimits::VERTICAL_MIN_PCT, 20.0);
  assert_eq!(WorkspaceLimits::VERTICAL_MAX_PCT, 80.0);
  assert_eq!(WorkspaceLimits::LIBRARY_MIN_HEIGHT_PX, 160.0);
  assert_eq!(WorkspaceLimits::SERVICE_MIN_HEIGHT_PX, 140.0);
  assert_eq!(WorkspaceLimits::PREVIEW_MIN_HEIGHT_PX, 268.0);
  assert_eq!(WorkspaceLimits::INSPECTOR_MIN_HEIGHT_PX, 140.0);
}

#[test]
fn resize_rest_bottom_bin_react_values() {
  assert_eq!(compute_bottom_bin_height(220.0, -40.0, 900.0), 260.0);
  assert_eq!(compute_bottom_bin_height(220.0, 200.0, 900.0), 120.0);
  assert_eq!(compute_bottom_bin_height(220.0, -400.0, 900.0), 420.0);
  assert_eq!(compute_bottom_bin_height(180.0, -200.0, 480.0), 260.0);
  assert_eq!(compute_bottom_bin_height(150.0, -200.0, 280.0), 120.0);
}

#[test]
fn resize_rest_clamp_layout_clamps_all_and_keeps_flags() {
  let input = WorkspaceLayout {
    bottom_bin_collapsed: true,
    active_bottom_tab: "bible".to_string(),
    ..layout(50, 999, 5.0, 95.0, 999, Some(999))
  };
  let expected = WorkspaceLayout {
    bottom_bin_collapsed: true,
    active_bottom_tab: "bible".to_string(),
    ..layout(180, 520, 20.0, 80.0, 420, Some(480))
  };
  assert_eq!(clamp_workspace_layout(&input), expected);
  assert_eq!(
    clamp_workspace_layout(&WorkspaceLayout::default()),
    WorkspaceLayout::default()
  );
  assert_eq!(
    clamp_workspace_layout(&layout(260, 340, 50.0, 52.0, 256, None)),
    layout(260, 340, 50.0, 52.0, 256, Some(220))
  );
  assert_eq!(
    clamp_workspace_layout(&layout(260, 340, 33.35, 52.34, 256, Some(100))),
    layout(260, 340, 33.4, 52.3, 256, Some(184))
  );
  assert_eq!(
    clamp_workspace_layout(&layout(421, 259, 50.0, 52.0, 119, Some(183))),
    layout(420, 260, 50.0, 52.0, 120, Some(184))
  );
}
