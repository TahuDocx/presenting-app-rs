//! The Live Preview reports its state tiles, lock and layer tiles.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::cell::RefCell;
use std::rc::Rc;

use i_slint_backend_testing::ElementHandle;
use presenting_ui::{ControlWindow, PreviewBridge};
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, LogicalSize};

fn open() -> ControlWindow {
  i_slint_backend_testing::init_no_event_loop();
  let window = ControlWindow::new().unwrap();
  window.window().set_size(LogicalSize::new(1440.0, 900.0));
  window
}

fn left_click(window: &ControlWindow, x: f32, y: f32) {
  let slint_window = window.window();
  let position = LogicalPosition::new(x, y);
  let button = PointerEventButton::Left;
  slint_window.dispatch_event(WindowEvent::PointerMoved { position });
  slint_window.dispatch_event(WindowEvent::PointerPressed { position, button });
  slint_window.dispatch_event(WindowEvent::PointerReleased { position, button });
}

/// `(x, y, width, height)` of the first element with this accessible label.
fn place(window: &ControlWindow, label: &str) -> (f32, f32, f32, f32) {
  let found = ElementHandle::find_by_accessible_label(window, label).next();
  let element = found.expect(label);
  let (at, size) = (element.absolute_position(), element.size());
  (at.x, at.y, size.width, size.height)
}

fn click(window: &ControlWindow, label: &str) {
  let (x, y, width, height) = place(window, label);
  left_click(window, x + width / 2.0, y + height / 2.0);
}

#[test]
fn bridge_preview_hears_the_state_tiles_and_lock() {
  let window = open();
  let bridge = window.global::<PreviewBridge>();
  let log = Rc::new(RefCell::new(Vec::new()));
  let sink = Rc::clone(&log);
  bridge.on_clear_toggled(move || sink.borrow_mut().push("clear".to_string()));
  let sink = Rc::clone(&log);
  bridge.on_screen_toggled(move |screen| sink.borrow_mut().push(screen.to_string()));
  let sink = Rc::clone(&log);
  bridge.on_lock_toggled(move || sink.borrow_mut().push("lock".to_string()));
  for label in ["Clear", "Black", "Logo", "Lock Output"] {
    click(&window, label);
  }
  assert_eq!(*log.borrow(), ["clear", "black", "logo", "lock"]);
  assert!(!window.get_output_locked(), "the panel no longer flips it");
}

#[test]
fn bridge_preview_hears_the_layer_tiles() {
  let window = open();
  let bridge = window.global::<PreviewBridge>();
  let log = Rc::new(RefCell::new(Vec::new()));
  let sink = Rc::clone(&log);
  bridge.on_layer_clicked(move |layer| sink.borrow_mut().push(layer.to_string()));
  let (x, y, _, height) = place(&window, "ACTIVE LAYERS");
  // The first tile starts below the caption: 4 px gap, 4 px track padding, half of 26 px.
  left_click(&window, x + 16.0, y + height + 21.0);
  assert_eq!(*log.borrow(), ["content"]);
  assert!(window.get_layer_content(), "the panel no longer flips it");
}
