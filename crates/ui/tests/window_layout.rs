//! Splitters follow the pointer over several moves, and the right column keeps its controls visible.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::rc::Rc;
use std::sync::Arc;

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
