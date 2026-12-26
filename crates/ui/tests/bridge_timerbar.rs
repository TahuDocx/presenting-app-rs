//! The Timers bin header button reports through `TimersBridge` and can be hidden.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::cell::Cell;
use std::rc::Rc;

use i_slint_backend_testing::ElementHandle;
use presenting_ui::{ControlWindow, TimersBridge};
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, LogicalSize};

/// A window on the Timers tab with no rows, so only the header has a "Start" button.
fn open() -> (ControlWindow, Rc<Cell<u32>>) {
  i_slint_backend_testing::init_no_event_loop();
  let window = ControlWindow::new().unwrap();
  window.window().set_size(LogicalSize::new(1440.0, 900.0));
  window.set_active_bottom_tab(6);
  let clicks = Rc::new(Cell::new(0));
  let sink = Rc::clone(&clicks);
  window
    .global::<TimersBridge>()
    .on_header_clicked(move || sink.set(sink.get() + 1));
  (window, clicks)
}

/// Texts "Start" above the panel body: the header button's label.
fn header_labels(window: &ControlWindow) -> Vec<(f32, f32)> {
  let collapse = ElementHandle::find_by_accessible_label(window, "Collapse Bottom Bin")
    .next()
    .unwrap();
  let top = collapse.absolute_position().y;
  ElementHandle::find_by_accessible_label(window, "Start")
    .map(|e| (e.absolute_position(), e.size()))
    .filter(|(at, _)| (at.y - top).abs() < 20.0)
    .map(|(at, size)| (at.x + size.width / 2.0, at.y + size.height / 2.0))
    .collect()
}

#[test]
fn bridge_timerbar_button_arrives() {
  let (window, clicks) = open();
  let (x, y) = header_labels(&window)[0];
  let position = LogicalPosition::new(x, y);
  let button = PointerEventButton::Left;
  window
    .window()
    .dispatch_event(WindowEvent::PointerPressed { position, button });
  window
    .window()
    .dispatch_event(WindowEvent::PointerReleased { position, button });
  assert_eq!(clicks.get(), 1);
}

#[test]
fn bridge_timerbar_button_can_be_hidden() {
  let (window, _clicks) = open();
  window.global::<TimersBridge>().set_header_visible(false);
  assert!(header_labels(&window).is_empty());
}
