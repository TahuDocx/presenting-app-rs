//! The Inspector reports its tabs and buttons.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::cell::RefCell;
use std::rc::Rc;

use i_slint_backend_testing::ElementHandle;
use presenting_ui::{ControlWindow, InspectorBridge};
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, LogicalSize};

fn open() -> (ControlWindow, Rc<RefCell<Vec<String>>>) {
  i_slint_backend_testing::init_no_event_loop();
  let window = ControlWindow::new().unwrap();
  window.window().set_size(LogicalSize::new(1440.0, 900.0));
  (window, Rc::new(RefCell::new(Vec::new())))
}

/// Click the centre of the last element with this accessible label (the lowest panel wins).
fn click(window: &ControlWindow, label: &str) {
  let found = ElementHandle::find_by_accessible_label(window, label).last();
  let element = found.expect(label);
  let (at, size) = (element.absolute_position(), element.size());
  let slint_window = window.window();
  let position = LogicalPosition::new(at.x + size.width / 2.0, at.y + size.height / 2.0);
  let button = PointerEventButton::Left;
  slint_window.dispatch_event(WindowEvent::PointerMoved { position });
  slint_window.dispatch_event(WindowEvent::PointerPressed { position, button });
  slint_window.dispatch_event(WindowEvent::PointerReleased { position, button });
}

#[test]
fn bridge_inspector_hears_the_tabs_and_clear() {
  let (window, log) = open();
  let bridge = window.global::<InspectorBridge>();
  let sink = Rc::clone(&log);
  bridge.on_tab_selected(move |tab| sink.borrow_mut().push(format!("tab {tab}")));
  let sink = Rc::clone(&log);
  bridge.on_clear_layer(move |layer| sink.borrow_mut().push(layer.to_string()));
  click(&window, "Overlays");
  click(&window, "Clear");
  assert_eq!(*log.borrow(), ["tab 3", "overlay"]);
}

#[test]
fn bridge_inspector_hears_the_arrangement_buttons() {
  let (window, log) = open();
  // Tall enough that the whole arrangement is inside the Inspector's scroll area.
  window.window().set_size(LogicalSize::new(1440.0, 1400.0));
  let bridge = window.global::<InspectorBridge>();
  bridge.set_active_tab(1);
  bridge.set_custom_arrangement(true);
  let sink = Rc::clone(&log);
  bridge.on_reset_arrangement(move || sink.borrow_mut().push("reset".to_string()));
  let sink = Rc::clone(&log);
  bridge.on_add_section(move |label| sink.borrow_mut().push(format!("add {label}")));
  let sink = Rc::clone(&log);
  bridge.on_remove_section(move |row| sink.borrow_mut().push(format!("remove {row}")));
  let sink = Rc::clone(&log);
  bridge.on_move_section(move |from, to| sink.borrow_mut().push(format!("move {from} {to}")));
  for label in ["Reset Order", "+ Tag", "Remove", "Move up"] {
    click(&window, label);
  }
  assert_eq!(*log.borrow(), ["reset", "add Tag", "remove 5", "move 5 4"]);
}

#[test]
fn bridge_inspector_hears_edit_properties() {
  let (window, log) = open();
  let bridge = window.global::<InspectorBridge>();
  bridge.set_active_tab(2);
  let sink = Rc::clone(&log);
  bridge.on_edit_properties(move || sink.borrow_mut().push("edit".to_string()));
  click(&window, "Edit Properties…");
  assert_eq!(*log.borrow(), ["edit"]);
}
