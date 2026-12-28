//! The Stage mode panel reports clicks and typing through `StageBridge`.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::cell::RefCell;
use std::rc::Rc;

use i_slint_backend_testing::ElementHandle;
use presenting_ui::{ControlWindow, StageBridge};
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, LogicalSize};

type Log = Rc<RefCell<Vec<String>>>;

/// A window in Stage mode with every callback of the bridge logged.
fn open() -> (ControlWindow, Log) {
  i_slint_backend_testing::init_no_event_loop();
  let window = ControlWindow::new().unwrap();
  window.window().set_size(LogicalSize::new(1440.0, 900.0));
  window.set_active_mode(2);
  let log = Log::default();
  let bridge = window.global::<StageBridge>();
  macro_rules! hear {
    ($on:ident, $name:literal $(, $arg:ident)*) => {
      let sink = Rc::clone(&log);
      bridge.$on(move |$($arg),*| {
        let args: Vec<String> = vec![$($arg.to_string()),*];
        sink.borrow_mut().push(format!("{} {}", $name, args.join(" ")).trim().to_string());
      });
    };
  }
  hear!(on_new_clicked, "new");
  hear!(on_copy_clicked, "copy");
  hear!(on_remove_item_clicked, "remove");
  hear!(on_save_clicked, "save");
  hear!(on_palette_clicked, "palette", index);
  hear!(on_canvas_released, "released");
  hear!(on_align_clicked, "align", index);
  hear!(on_header_label_edited, "label", text);
  (window, log)
}

/// Where the only element with this accessible label is, centre.
fn centre_of(window: &ControlWindow, label: &str) -> (f32, f32) {
  let found: Vec<_> = ElementHandle::find_by_accessible_label(window, label).collect();
  assert_eq!(found.len(), 1, "{label}");
  let (at, size) = (found[0].absolute_position(), found[0].size());
  (at.x + size.width / 2.0, at.y + size.height / 2.0)
}

fn click(window: &ControlWindow, x: f32, y: f32) {
  let position = LogicalPosition::new(x, y);
  let button = PointerEventButton::Left;
  let events = window.window();
  events.dispatch_event(WindowEvent::PointerMoved { position });
  events.dispatch_event(WindowEvent::PointerPressed { position, button });
  events.dispatch_event(WindowEvent::PointerReleased { position, button });
}

fn click_label(window: &ControlWindow, label: &str) {
  let (x, y) = centre_of(window, label);
  click(window, x, y);
}

#[test]
fn bridge_stage_palette_and_buttons_arrive() {
  let (window, log) = open();
  for label in [
    "Next Slide",
    "Clock (OS Locale)",
    "+ New",
    "Copy",
    "Remove Item",
    "Save Layout",
    "Align Right",
  ] {
    click_label(&window, label);
  }
  assert_eq!(
    *log.borrow(),
    [
      "palette 1",
      "palette 2",
      "new",
      "copy",
      "remove",
      "save",
      "align 2"
    ]
  );
}

#[test]
fn bridge_stage_canvas_clicks_arrive_as_shares() {
  let (window, log) = open();
  let sink = Rc::clone(&log);
  let bridge = window.global::<StageBridge>();
  bridge.on_canvas_pressed(move |x, y, _, _| {
    sink.borrow_mut().push(format!("pressed {x:.2} {y:.2}"));
  });
  click_label(&window, "CLOCK"); // the box label, near its top left corner
  let frame = ElementHandle::find_by_element_id(&window, "StageModePanel::stage-frame")
    .next()
    .unwrap();
  let at = frame.absolute_position();
  click(&window, at.x + 4.0, at.y + 4.0); // inside the frame, outside every box
  let log = log.borrow();
  assert_eq!(log.len(), 4, "{log:?}");
  assert!(log[0].starts_with("pressed 0.0") && log[0].contains(" 0.6"));
  assert_eq!(log[2], "pressed 0.00 0.01");
  assert_eq!((log[1].as_str(), log[3].as_str()), ("released", "released"));
}

#[test]
fn bridge_stage_typing_in_a_field_arrives() {
  let (window, log) = open();
  let (x, y) = centre_of(&window, "Header Label");
  click(&window, x, y + 27.0); // the field lies below its label
  for text in ["H", "i"] {
    window
      .window()
      .dispatch_event(WindowEvent::KeyPressed { text: text.into() });
    window
      .window()
      .dispatch_event(WindowEvent::KeyReleased { text: text.into() });
  }
  assert_eq!(*log.borrow(), ["label H", "label Hi"]);
}
