//! The Templates tab and its delete dialog report through `TemplatesBridge`.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::cell::RefCell;
use std::rc::Rc;

use i_slint_backend_testing::ElementHandle;
use presenting_ui::{ControlWindow, TemplatesBridge};
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, LogicalSize};

type Log = Rc<RefCell<Vec<String>>>;

/// A window on the Templates tab with the demo cards and the bridge callbacks logged.
fn open() -> (ControlWindow, Log) {
  i_slint_backend_testing::init_no_event_loop();
  let window = ControlWindow::new().unwrap();
  window.window().set_size(LogicalSize::new(1440.0, 900.0));
  window.set_bottom_bin_height(320.0);
  window.set_templates(presenting_ui::mock_data::build_demo_templates());
  window.set_active_bottom_tab(5);
  let log = Log::default();
  let bridge = window.global::<TemplatesBridge>();
  let sink = Rc::clone(&log);
  bridge.on_card_clicked(move |i| sink.borrow_mut().push(format!("card {i}")));
  let sink = Rc::clone(&log);
  bridge.on_new_clicked(move || sink.borrow_mut().push("new".into()));
  let sink = Rc::clone(&log);
  bridge.on_delete_confirmed(move || sink.borrow_mut().push("delete".into()));
  let sink = Rc::clone(&log);
  bridge.on_delete_cancelled(move || sink.borrow_mut().push("cancel".into()));
  (window, log)
}

/// Click the centre of the last element whose accessible label is `label`.
fn click(window: &ControlWindow, label: &str) {
  let found = ElementHandle::find_by_accessible_label(window, label)
    .last()
    .expect(label);
  let (at, size) = (found.absolute_position(), found.size());
  let position = LogicalPosition::new(at.x + size.width / 2.0, at.y + size.height / 2.0);
  let button = PointerEventButton::Left;
  let window = window.window();
  window.dispatch_event(WindowEvent::PointerMoved { position });
  window.dispatch_event(WindowEvent::PointerPressed { position, button });
  window.dispatch_event(WindowEvent::PointerReleased { position, button });
}

#[test]
fn bridge_templates_cards_and_new_button_arrive() {
  let (window, log) = open();
  click(&window, "Top Half Centered");
  click(&window, "New Template");
  assert_eq!(*log.borrow(), ["card 4", "new"]);
}

#[test]
fn bridge_templates_delete_dialog_arrives() {
  let (window, log) = open();
  let bridge = window.global::<TemplatesBridge>();
  bridge.set_delete_text("Delete it?".into());
  bridge.set_delete_open(true);
  click(&window, "Cancel");
  click(&window, "Delete Template"); // the dialog's button comes after its title
  assert_eq!(*log.borrow(), ["cancel", "delete"]);
}
