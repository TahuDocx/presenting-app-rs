//! The Timers tab reports row clicks, buttons and typed text through `TimersBridge`.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::cell::RefCell;
use std::rc::Rc;

use presenting_ui::{ControlWindow, TimersBridge};
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, LogicalSize, SharedString};

type Log = Rc<RefCell<Vec<String>>>;

/// A window on the Timers tab with the demo rows and the bridge callbacks logged.
fn open() -> (ControlWindow, Log) {
  i_slint_backend_testing::init_no_event_loop();
  let window = ControlWindow::new().unwrap();
  window.window().set_size(LogicalSize::new(1440.0, 900.0));
  window
    .window()
    .dispatch_event(WindowEvent::WindowActiveChanged(true));
  window.set_bottom_bin_height(320.0);
  window.set_timers(presenting_ui::mock_data::build_demo_timers());
  window.set_active_bottom_tab(6);
  let log = Log::default();
  let bridge = window.global::<TimersBridge>();
  macro_rules! hear {
    ($on:ident, $name:literal $(, $arg:ident)*) => {
      let sink = Rc::clone(&log);
      bridge.$on(move |$($arg),*| {
        let args: Vec<String> = vec![$($arg.to_string()),*];
        sink.borrow_mut().push(format!("{} {}", $name, args.join(" ")).trim().to_string());
      });
    };
  }
  hear!(on_row_clicked, "row", index);
  hear!(on_rename_started, "rename", index);
  hear!(on_rename_committed, "committed");
  hear!(on_play_clicked, "play", index);
  hear!(on_nudge_clicked, "nudge", minutes);
  hear!(on_preset_clicked, "preset", minutes);
  hear!(on_start_pause_clicked, "start-pause");
  hear!(on_reset_clicked, "reset");
  hear!(on_hide_clicked, "hide");
  hear!(on_draft_accepted, "accepted");
  (window, log)
}

/// Centre of the first element whose accessible label is `label`.
fn centre_of(window: &ControlWindow, label: &str) -> (f32, f32) {
  let found = i_slint_backend_testing::ElementHandle::find_by_accessible_label(window, label)
    .next()
    .expect(label);
  let (at, size) = (found.absolute_position(), found.size());
  (at.x + size.width / 2.0, at.y + size.height / 2.0)
}

fn click(window: &ControlWindow, label: &str) {
  let (x, y) = centre_of(window, label);
  let position = LogicalPosition::new(x, y);
  let button = PointerEventButton::Left;
  let window = window.window();
  window.dispatch_event(WindowEvent::PointerMoved { position });
  window.dispatch_event(WindowEvent::PointerPressed { position, button });
  window.dispatch_event(WindowEvent::PointerReleased { position, button });
}

fn tap(window: &ControlWindow, text: SharedString) {
  let window = window.window();
  window.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
  window.dispatch_event(WindowEvent::KeyReleased { text });
}

#[test]
fn bridge_timers_rows_and_buttons_arrive() {
  let (window, log) = open();
  click(&window, "Sermon");
  click(&window, "Start Sermon");
  click(&window, "+5m");
  click(&window, "10:00");
  click(&window, "Reset");
  click(&window, "Hide");
  assert_eq!(
    *log.borrow(),
    ["row 2", "play 2", "nudge 5", "preset 10", "reset", "hide"]
  );
}

#[test]
fn bridge_timers_typed_name_and_time_are_reported() {
  let (window, log) = open();
  let bridge = window.global::<TimersBridge>();
  bridge.set_mode_index(2);
  click(&window, "Off (e.g. 35:00)");
  tap(&window, "7".into());
  tap(&window, Key::Return.into());
  assert_eq!(bridge.get_threshold_draft(), "7");
  assert_eq!(*log.borrow(), ["accepted"]);
  log.borrow_mut().clear();

  bridge.set_rename_draft("Old".into());
  bridge.set_renaming_index(2);
  slint::platform::update_timers_and_animations();
  centre_of(&window, "ADJUST DISPLAY"); // builds the editor, which takes the focus
  tap(&window, "X".into());
  assert_eq!(bridge.get_rename_draft(), "X");
  tap(&window, Key::Return.into());
  assert_eq!(*log.borrow(), ["committed"]);
  tap(&window, Key::Escape.into());
  assert_eq!(bridge.get_renaming_index(), -1);
}
