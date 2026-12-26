//! The Bible tab reports clicks, keys and the clipboard text through `BibleBridge`.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::cell::RefCell;
use std::rc::Rc;

use presenting_ui::{BibleBridge, ControlWindow};
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, LogicalSize, SharedString};

type Log = Rc<RefCell<Vec<String>>>;

/// A window on the Bible tab with every callback of the bridge logged.
fn open() -> (ControlWindow, Log) {
  i_slint_backend_testing::init_no_event_loop();
  let window = ControlWindow::new().unwrap();
  window.window().set_size(LogicalSize::new(1440.0, 900.0));
  window
    .window()
    .dispatch_event(WindowEvent::WindowActiveChanged(true));
  let log = Log::default();
  let bridge = window.global::<BibleBridge>();
  macro_rules! hear {
    ($on:ident, $name:literal $(, $arg:ident)*) => {
      let sink = Rc::clone(&log);
      bridge.$on(move |$($arg),*| {
        let args: Vec<String> = vec![$($arg.to_string()),*];
        sink.borrow_mut().push(format!("{} {}", $name, args.join(" ")).trim().to_string());
      });
    };
  }
  hear!(on_opened, "opened");
  hear!(on_chip_clicked, "chip", index);
  hear!(on_book_clicked, "book", index);
  hear!(on_chapter_clicked, "chapter", index);
  hear!(on_verse_clicked, "verse", index, shift);
  hear!(on_present_clicked, "present");
  hear!(on_lookup, "lookup");
  window.set_bible_verses(presenting_ui::mock_data::build_demo_bible_verses());
  window.set_active_bottom_tab(3);
  (window, log)
}

fn click(window: &ControlWindow, x: f32, y: f32) {
  let position = LogicalPosition::new(x, y);
  let button = PointerEventButton::Left;
  let window = window.window();
  window.dispatch_event(WindowEvent::PointerMoved { position });
  window.dispatch_event(WindowEvent::PointerPressed { position, button });
  window.dispatch_event(WindowEvent::PointerReleased { position, button });
}

fn key(window: &ControlWindow, text: SharedString, down: bool) {
  window.window().dispatch_event(if down {
    WindowEvent::KeyPressed { text }
  } else {
    WindowEvent::KeyReleased { text }
  });
}

fn tap(window: &ControlWindow, text: SharedString) {
  key(window, text.clone(), true);
  key(window, text, false);
}

/// Centre of the first element whose accessible label is `label`.
fn centre_of(window: &ControlWindow, label: &str) -> (f32, f32) {
  let found = i_slint_backend_testing::ElementHandle::find_by_accessible_label(window, label)
    .next()
    .expect(label);
  let (at, size) = (found.absolute_position(), found.size());
  (at.x + size.width / 2.0, at.y + size.height / 2.0)
}

#[test]
fn bridge_bible_clicks_arrive() {
  let (window, log) = open();
  let (x, y) = centre_of(&window, "WEB");
  click(&window, x, y);
  let (x, y) = centre_of(&window, "Present");
  click(&window, x, y);
  let (x, y) = centre_of(&window, "v. 16");
  click(&window, x, y);
  let shift: SharedString = Key::Shift.into();
  key(&window, shift.clone(), true);
  let (x, y) = centre_of(&window, "v. 18");
  click(&window, x, y);
  key(&window, shift, false);
  let (x, y) = centre_of(&window, "Ch 3");
  click(&window, x, y);
  let (x, y) = centre_of(&window, "John");
  click(&window, x, y);
  assert_eq!(
    *log.borrow(),
    [
      "opened",
      "chip 0",
      "present",
      "verse 15 false",
      "verse 17 true",
      "chapter 2",
      "book 42"
    ]
  );
}

#[test]
fn bridge_bible_enter_looks_up_and_copy_reaches_the_clipboard() {
  let (window, log) = open();
  let bridge = window.global::<BibleBridge>();
  bridge.set_ref_input("".into());
  let (x, y) = centre_of(&window, "John 3:16-18 or Psalm 23");
  click(&window, x, y);
  bridge.set_copy_text("Psalm 23".into());
  bridge.set_copy_count(1);
  slint::platform::update_timers_and_animations();
  let control: SharedString = Key::Control.into();
  key(&window, control.clone(), true);
  tap(&window, "v".into());
  key(&window, control, false);
  tap(&window, Key::Return.into());
  assert_eq!(bridge.get_ref_input(), "Psalm 23");
  assert_eq!(*log.borrow(), ["opened", "lookup"]);
}
