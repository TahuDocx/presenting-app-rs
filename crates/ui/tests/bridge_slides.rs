//! The Slides panel reports its header buttons and slide clicks.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::cell::RefCell;
use std::rc::Rc;

use i_slint_backend_testing::ElementHandle;
use presenting_ui::{ControlWindow, SlideCardData, SlidesBridge};
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, LogicalSize, ModelRc, VecModel};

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

/// Click the centre of the first element with this accessible label.
fn click(window: &ControlWindow, label: &str) {
  let found = ElementHandle::find_by_accessible_label(window, label).next();
  let element = found.expect(label);
  let (at, size) = (element.absolute_position(), element.size());
  left_click(window, at.x + size.width / 2.0, at.y + size.height / 2.0);
}

#[test]
fn bridge_slides_hears_the_header_buttons() {
  let window = open();
  let bridge = window.global::<SlidesBridge>();
  let log = Rc::new(RefCell::new(Vec::new()));
  let sink = Rc::clone(&log);
  bridge.on_quick_slide_clicked(move || sink.borrow_mut().push("quick-slide"));
  let sink = Rc::clone(&log);
  bridge.on_quick_edit_clicked(move || sink.borrow_mut().push("quick-edit"));
  click(&window, "+ Quick Slide");
  click(&window, "Quick Edit");
  assert_eq!(*log.borrow(), ["quick-slide", "quick-edit"]);
}

#[test]
fn bridge_slides_hears_a_card_click_and_double_click() {
  let window = open();
  let cards = vec![SlideCardData::default(); 12];
  window.set_slides(ModelRc::new(VecModel::from(cards)));
  let log = Rc::new(RefCell::new(Vec::new()));
  let sink = Rc::clone(&log);
  window.on_slide_selected(move |index| sink.borrow_mut().push(("click", index)));
  let sink = Rc::clone(&log);
  let bridge = window.global::<SlidesBridge>();
  bridge.on_slide_double_clicked(move |index| sink.borrow_mut().push(("double", index)));
  left_click(&window, 330.0, 190.0);
  left_click(&window, 330.0, 190.0);
  assert_eq!(*log.borrow(), [("click", 0), ("click", 0), ("double", 0)]);
}
