//! The Edit mode panel reports its buttons, rows, toolbar and inspector to `EditBridge`.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::cell::RefCell;
use std::rc::Rc;

use i_slint_backend_testing::ElementHandle;
use presenting_ui::{ControlWindow, EditBridge};
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, LogicalSize, Model};

type Log = Rc<RefCell<Vec<String>>>;

fn open() -> (ControlWindow, Log) {
  i_slint_backend_testing::init_no_event_loop();
  let window = ControlWindow::new().unwrap();
  window.window().set_size(LogicalSize::new(1440.0, 900.0));
  window.set_active_mode(1);
  (window, Rc::new(RefCell::new(Vec::new())))
}

fn left_click(window: &ControlWindow, x: f32, y: f32) {
  let slint_window = window.window();
  let position = LogicalPosition::new(x, y);
  let button = PointerEventButton::Left;
  slint_window.dispatch_event(WindowEvent::PointerMoved { position });
  slint_window.dispatch_event(WindowEvent::PointerPressed { position, button });
  slint_window.dispatch_event(WindowEvent::PointerReleased { position, button });
}

/// Click the centre of the `nth` element with this accessible label.
fn click_nth(window: &ControlWindow, label: &str, nth: usize) {
  let found = ElementHandle::find_by_accessible_label(window, label).nth(nth);
  let element = found.expect(label);
  let (at, size) = (element.absolute_position(), element.size());
  left_click(window, at.x + size.width / 2.0, at.y + size.height / 2.0);
}

fn click(window: &ControlWindow, label: &str) {
  click_nth(window, label, 0);
}

#[test]
fn bridge_edit_defaults_keep_the_demo() {
  let (window, _) = open();
  let bridge = window.global::<EditBridge>();
  assert!(!bridge.get_bound() && !bridge.get_read_only());
  assert_eq!(bridge.get_edit_target(), 0);
  assert_eq!(bridge.get_slide_layers().row_count(), 2);
  assert_eq!(bridge.get_template_layers().row_count(), 1);
  assert_eq!(bridge.get_filmstrip().row_count(), 10);
  assert_eq!(bridge.get_slide_count(), 10);
  assert_eq!(bridge.get_template_options().row_count(), 5);
  assert_eq!(bridge.get_font_options().row_count(), 6);
  assert_eq!(bridge.get_canvas_boxes().row_count(), 0);
  assert_eq!(
    bridge.get_slide_layers().row_data(1).unwrap().title,
    "SERMON NOTES"
  );
  assert_eq!(
    bridge.get_filmstrip().row_data(0).unwrap().body,
    "Sermon: Grace Abounds\nEphesians 2:8–9"
  );
  assert_eq!(bridge.get_filmstrip().row_data(3).unwrap().body, "Point 3");
}

#[test]
fn bridge_edit_hears_the_slide_buttons() {
  let (window, log) = open();
  let bridge = window.global::<EditBridge>();
  let sink = Rc::clone(&log);
  bridge.on_add_element(move |kind| sink.borrow_mut().push(format!("add {kind}")));
  let sink = Rc::clone(&log);
  bridge.on_bring_up(move || sink.borrow_mut().push("up".to_string()));
  let sink = Rc::clone(&log);
  bridge.on_send_down(move || sink.borrow_mut().push("down".to_string()));
  let sink = Rc::clone(&log);
  bridge.on_duplicate_layer(move || sink.borrow_mut().push("dup".to_string()));
  let sink = Rc::clone(&log);
  bridge.on_reset_slide_clicked(move || sink.borrow_mut().push("reset".to_string()));
  let sink = Rc::clone(&log);
  bridge.on_layer_lock_clicked(move |row| sink.borrow_mut().push(format!("lock {row}")));
  let sink = Rc::clone(&log);
  bridge.on_layer_visibility_clicked(move |row| sink.borrow_mut().push(format!("eye {row}")));
  let sink = Rc::clone(&log);
  bridge.on_layer_clicked(move |row| sink.borrow_mut().push(format!("row {row}")));
  for label in [
    "+ Text",
    "+ Shape",
    "+ Image",
    "+ Media",
    "+ Timer",
    "+ Copyright",
    "Bring Up",
    "Send Down",
    "Duplicate",
  ] {
    click(&window, label);
  }
  // Slide mode keeps Reset disabled until a slide has an override.
  click(&window, "Reset Slide to Template");
  bridge.set_can_reset(true);
  bridge.set_bound(true);
  click(&window, "Reset Slide to Template");
  click_nth(&window, "Toggle Lock", 1);
  click_nth(&window, "Toggle Visibility", 0);
  assert_eq!(
    *log.borrow(),
    [
      "add text",
      "add shape",
      "add image",
      "add media",
      "add timer",
      "add copyright",
      "up",
      "down",
      "dup",
      "reset",
      "lock 1",
      "eye 0"
    ]
  );
  // A click on the text part of a row selects it.
  let title = ElementHandle::find_by_accessible_label(&window, "SERMON NOTES")
    .next()
    .unwrap();
  let (at, size) = (title.absolute_position(), title.size());
  left_click(&window, at.x + size.width / 2.0, at.y + size.height / 2.0);
  assert_eq!(log.borrow().last().map(String::as_str), Some("row 1"));
}

#[test]
fn bridge_edit_read_only_disables_the_slide_buttons() {
  let (window, log) = open();
  let bridge = window.global::<EditBridge>();
  let sink = Rc::clone(&log);
  bridge.on_add_element(move |kind| sink.borrow_mut().push(format!("add {kind}")));
  let sink = Rc::clone(&log);
  bridge.on_bring_up(move || sink.borrow_mut().push("up".to_string()));
  let sink = Rc::clone(&log);
  bridge.on_layer_lock_clicked(move |row| sink.borrow_mut().push(format!("lock {row}")));
  let sink = Rc::clone(&log);
  bridge.on_save_clicked(move || sink.borrow_mut().push("save".to_string()));
  bridge.set_read_only(true);
  bridge.set_layer_actions_disabled(true);
  bridge.set_save_disabled(true);
  for label in ["+ Text", "+ Image", "Bring Up", "Save Slide Override"] {
    click(&window, label);
  }
  click_nth(&window, "Toggle Lock", 0);
  assert!(log.borrow().is_empty());
  bridge.set_read_only(false);
  bridge.set_save_disabled(false);
  click(&window, "Save Slide Override");
  assert_eq!(*log.borrow(), ["save"]);
}

#[test]
fn bridge_edit_hears_the_template_side() {
  let (window, log) = open();
  let bridge = window.global::<EditBridge>();
  bridge.set_edit_target(1);
  let sink = Rc::clone(&log);
  bridge.on_new_template_clicked(move || sink.borrow_mut().push("new".to_string()));
  let sink = Rc::clone(&log);
  bridge.on_copy_template_clicked(move || sink.borrow_mut().push("copy".to_string()));
  let sink = Rc::clone(&log);
  bridge.on_save_clicked(move || sink.borrow_mut().push("save".to_string()));
  let sink = Rc::clone(&log);
  bridge.on_apply_live_clicked(move || sink.borrow_mut().push("live".to_string()));
  let sink = Rc::clone(&log);
  bridge.on_add_element(move |kind| sink.borrow_mut().push(format!("add {kind}")));
  let sink = Rc::clone(&log);
  bridge.on_layer_clicked(move |row| sink.borrow_mut().push(format!("row {row}")));
  for label in [
    "+ New",
    "Copy",
    "+ Copyright",
    "+ Timer",
    "Save Template",
    "Apply to Live Output",
  ] {
    click(&window, label);
  }
  click(&window, "Lyric Content");
  assert_eq!(
    *log.borrow(),
    [
      "new",
      "copy",
      "add copyright",
      "add timer",
      "save",
      "live",
      "row 0"
    ]
  );
}

#[test]
fn bridge_edit_hears_the_inspector() {
  let (window, log) = open();
  let bridge = window.global::<EditBridge>();
  bridge.set_edit_target(1);
  let sink = Rc::clone(&log);
  bridge.on_align_clicked(move |action| sink.borrow_mut().push(format!("align {action}")));
  let sink = Rc::clone(&log);
  bridge.on_value_edited(move |key, value| sink.borrow_mut().push(format!("{key}={value}")));
  click(&window, "Align Left");
  click(&window, "Center Vertically");
  click(&window, "Right");
  click(&window, "Left");
  assert_eq!(
    *log.borrow(),
    ["align left", "align centerV", "align=2", "align=0"]
  );
}
