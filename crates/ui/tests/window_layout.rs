//! Splitters follow the pointer over several moves, and the right column keeps its controls visible.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use i_slint_backend_testing::ElementHandle;
use presenting_ui::bind::Studio;
use presenting_ui::{ControlHandle, ControlWindow};
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, LogicalSize};
use support::FakeBackend;

const WIDTH: f32 = 1440.0;

fn open() -> ControlHandle {
  i_slint_backend_testing::init_no_event_loop();
  let handle = ControlHandle::new("t", "C:/t", false).unwrap();
  let window = handle.window().window();
  window.set_size(LogicalSize::new(WIDTH, 900.0));
  handle
}

/// Hold the left button at the first point and move to each other point in turn.
fn drag(window: &ControlWindow, points: &[(f32, f32)]) {
  let button = PointerEventButton::Left;
  let at = |(x, y): (f32, f32)| LogicalPosition::new(x, y);
  let events = window.window();
  let start = at(points[0]);
  events.dispatch_event(WindowEvent::PointerMoved { position: start });
  events.dispatch_event(WindowEvent::PointerPressed {
    position: start,
    button,
  });
  for point in &points[1..] {
    events.dispatch_event(WindowEvent::PointerMoved {
      position: at(*point),
    });
    // A frame is drawn between two moves: the splitter is at its new place.
    ElementHandle::find_by_accessible_label(window, "Lock Output").count();
  }
}

#[test]
fn left_splitter_follows_the_pointer() {
  let handle = open();
  let window = handle.window();
  assert_eq!(window.get_left_col_width(), 260.0);
  drag(
    window,
    &[
      (262.0, 300.0),
      (282.0, 300.0),
      (302.0, 300.0),
      (303.0, 300.0),
    ],
  );
  assert_eq!(window.get_left_col_width(), 301.0);
}

#[test]
fn right_splitter_follows_the_pointer() {
  let handle = open();
  let window = handle.window();
  let x = WIDTH - 340.0 - 2.0;
  drag(
    window,
    &[
      (x, 300.0),
      (x - 30.0, 300.0),
      (x - 60.0, 300.0),
      (x - 61.0, 300.0),
    ],
  );
  assert_eq!(window.get_right_col_width(), 401.0);
}

#[test]
fn bottom_splitter_follows_the_pointer() {
  let handle = open();
  let window = handle.window();
  let y = 900.0 - 256.0 - 2.0;
  drag(
    window,
    &[
      (700.0, y),
      (700.0, y - 30.0),
      (700.0, y - 60.0),
      (700.0, y - 61.0),
    ],
  );
  assert_eq!(window.get_bottom_bin_height(), 317.0);
}

/// Right edge of the lock button and of the Inspector's last tab.
fn right_edges(window: &ControlWindow) -> [f32; 2] {
  let edge = |label: &str| {
    let found = ElementHandle::find_by_accessible_label(window, label).last();
    let element = found.expect(label);
    element.absolute_position().x + element.size().width
  };
  [edge("Lock Output"), edge("Overlays")]
}

#[test]
fn right_column_keeps_its_controls_when_dragged_narrow() {
  let handle = open();
  let window = handle.window();
  let x = WIDTH - 340.0 - 2.0;
  drag(window, &[(x, 300.0), (x + 60.0, 300.0), (x + 200.0, 300.0)]);
  let edges = right_edges(window);
  assert!(edges.iter().all(|edge| *edge <= WIDTH - 9.0), "{edges:?}");
}

/// Position and size of the last element of this type.
fn place(window: &ControlWindow, type_name: &str) -> [f32; 4] {
  let found = ElementHandle::find_by_element_type_name(window, type_name).last();
  let element = found.expect(type_name);
  let (at, size) = (element.absolute_position(), element.size());
  [at.x, at.y, size.width, size.height]
}

#[test]
fn the_live_preview_is_16_by_9_at_every_panel_width() {
  let handle = open();
  let window = handle.window();
  for (width, stage) in [
    (340.0, 256.0),
    (440.0, 356.0),
    (520.0, 436.0),
    (690.0, 606.0),
  ] {
    window.set_right_col_width(width);
    let [_, _, w, h] = place(window, "PreviewStage");
    assert!((w - stage).abs() < 0.6, "panel {width}: stage {w} wide");
    assert!((h - w * 9.0 / 16.0).abs() < 0.6, "panel {width}: {w} x {h}");
  }
  // React: not higher than the column less 260 px, so the Inspector stays; then the preview is centred.
  // Column: 900 - 36 title bar - 256 bin - 28 bin tabs - 4 splitter, whatever the exact parts are.
  window.set_right_col_width(860.0);
  let [x, y, w, h] = place(window, "PreviewStage");
  assert!((h - w * 9.0 / 16.0).abs() < 0.6, "{w} x {h}");
  let [_, column_y, _, _] = place(window, "PreviewPanel");
  let [panel_x, tabs_y, panel_w, tabs_h] = place(window, "InspectorPanel");
  let column = tabs_y + tabs_h - column_y;
  assert!(
    (h - (column - 260.0)).abs() < 0.6,
    "{h} in a column of {column}"
  );
  assert!(tabs_h > 60.0, "the Inspector keeps {tabs_h}");
  let right = panel_x + panel_w - (x + w + 64.0);
  assert!(
    (x - panel_x - right).abs() < 1.0,
    "centred: {x} and {right}"
  );
  assert!(y > 0.0);
}

/// Turn the wheel over the right column; positive goes down.
fn wheel(window: &ControlWindow, down: f32) {
  let width = window.window().size().width as f32;
  let position = LogicalPosition::new(width - 100.0, 90.0);
  let events = window.window();
  events.dispatch_event(WindowEvent::PointerMoved { position });
  events.dispatch_event(WindowEvent::PointerScrolled {
    position,
    delta_x: 0.0,
    delta_y: -down,
  });
  i_slint_backend_testing::mock_elapsed_time(Duration::from_secs(1));
}

/// Top and bottom of the last element with this label, when it exists.
fn span(window: &ControlWindow, label: &str) -> Option<(f32, f32)> {
  let element = ElementHandle::find_by_accessible_label(window, label).last()?;
  let top = element.absolute_position().y;
  Some((top, top + element.size().height))
}

#[test]
fn a_low_window_scrolls_the_right_column_as_one() {
  let handle = open();
  let window = handle.window();
  window.window().set_size(LogicalSize::new(1280.0, 500.0));
  let [left, top, _, height] = place(window, "RightColumn");
  let bottom = top + height;
  assert!(height > 100.0 && bottom < 250.0, "{top} to {bottom}");
  let labels = [
    "Clear",
    "Logo",
    "Prev",
    "Next Group",
    "Lock Output",
    "ACTIVE LAYERS",
    "Groups",
    "Overlays",
  ];
  let mut seen = Vec::new();
  for _ in 0..60 {
    for label in labels {
      let is_whole = |(from, to): (f32, f32)| from >= top - 0.5 && to <= bottom + 0.5;
      if !seen.contains(&label) && span(window, label).is_some_and(is_whole) {
        seen.push(label);
      }
    }
    wheel(window, 20.0);
  }
  seen.sort_unstable();
  let mut all = labels;
  all.sort_unstable();
  assert_eq!(seen, all);
  // One page: at its end the whole Inspector was passed, and it has no scrollbar of its own.
  let [inspector_x, inspector_y, _, inspector_h] = place(window, "InspectorPanel");
  assert_eq!(inspector_x, left, "the scrollbar moves nothing aside");
  assert!((inspector_y + inspector_h - bottom).abs() < 1.0);
  assert!(inspector_h >= 120.0, "{inspector_h}");

  // In a high window everything is in place again and the wheel does not move the preview.
  window.window().set_size(LogicalSize::new(1440.0, 900.0));
  i_slint_backend_testing::mock_elapsed_time(Duration::from_secs(1));
  let [_, y, _, _] = place(window, "PreviewPanel");
  let [_, top, _, height] = place(window, "RightColumn");
  assert_eq!(y, top);
  wheel(window, 200.0);
  assert_eq!(place(window, "PreviewPanel")[1], top);
  let [_, inspector_y, _, inspector_h] = place(window, "InspectorPanel");
  assert!((inspector_y + inspector_h - top - height).abs() < 1.0);
}

/// Largest right and bottom edge of the elements of this type.
fn far_corner(window: &ControlWindow, type_name: &str) -> (f32, f32) {
  let found = ElementHandle::find_by_element_type_name(window, type_name);
  found.fold((0.0, 0.0), |(right, bottom): (f32, f32), element| {
    let (at, size) = (element.absolute_position(), element.size());
    (right.max(at.x + size.width), bottom.max(at.y + size.height))
  })
}

#[test]
fn a_quarter_of_the_screen_shows_the_title_bar_and_the_bin() {
  let handle = open();
  let window = handle.window();
  window.window().set_size(LogicalSize::new(960.0, 516.0));
  window.invoke_menubar_command("help-force-ipc-error".into());
  let theme = ElementHandle::find_by_accessible_label(window, "Switch to Light theme").next();
  let theme = theme.unwrap();
  // Three window buttons of 38 px and a 4 px gap are right of the theme button.
  let buttons_end = theme.absolute_position().x + theme.size().width + 4.0 + 4.0 + 3.0 * 38.0;
  assert!(buttons_end <= 960.0, "{buttons_end}");
  assert_eq!(far_corner(window, "BottomBinPanel"), (960.0, 516.0));
}

#[test]
fn the_window_is_at_least_1280_wide() {
  let handle = open();
  assert_eq!(handle.window().get_smallest_width(), 1280.0);
}

#[test]
fn right_column_keeps_its_controls_with_a_narrow_saved_width() {
  i_slint_backend_testing::init_no_event_loop();
  let window = ControlWindow::new().unwrap();
  window.window().set_size(LogicalSize::new(WIDTH, 900.0));
  let _studio: Rc<Studio> = Studio::new(&window, Arc::new(FakeBackend::new()));
  window.set_right_col_width(260.0);
  let edges = right_edges(&window);
  assert!(edges.iter().all(|edge| *edge <= WIDTH - 9.0), "{edges:?}");
}
