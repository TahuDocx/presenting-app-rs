//! One-line text fields with a text that is longer than the field: they keep their size and follow the cursor.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::time::Duration;

use i_slint_backend_testing::{ElementHandle, mock_elapsed_time};
use presenting_ui::{ControlWindow, MessageRowData, MessagesBridge, TimersBridge};
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, LogicalSize, ModelRc, SharedString, VecModel};

const WIDTH: f32 = 1440.0;

fn open(tab: i32) -> ControlWindow {
  i_slint_backend_testing::init_no_event_loop();
  let window = ControlWindow::new().unwrap();
  window.window().set_size(LogicalSize::new(WIDTH, 900.0));
  window.set_active_bottom_tab(tab);
  let bridge = window.global::<MessagesBridge>();
  bridge.set_rows(ModelRc::new(VecModel::from(
    vec![MessageRowData::default()],
  )));
  bridge.set_selected_index(0);
  window
    .window()
    .dispatch_event(WindowEvent::WindowActiveChanged(true));
  settle();
  window
}

fn settle() {
  mock_elapsed_time(Duration::from_millis(50));
}

fn long() -> SharedString {
  "Please move the blue car. ".repeat(16).into()
}

/// Left and right edge of every element of this type, from the left edge on.
fn edges(window: &ControlWindow, kind: &str) -> Vec<(f32, f32)> {
  let found = ElementHandle::find_by_element_type_name(window, kind);
  let edges = found.map(|element| {
    let left = element.absolute_position().x;
    (left, left + element.size().width)
  });
  edges.collect()
}

fn tap(window: &ControlWindow, key: Key) {
  let text = SharedString::from(key);
  let events = window.window();
  events.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
  events.dispatch_event(WindowEvent::KeyReleased { text });
  settle();
}

#[test]
fn a_long_message_leaves_the_field_as_it_is() {
  let window = open(7);
  let short = [edges(&window, "UiTextInput"), edges(&window, "UiTextarea")];
  assert!(short.iter().all(|fields| fields.len() == 1), "{short:?}");
  let bridge = window.global::<MessagesBridge>();
  bridge.set_text_draft(long());
  bridge.set_title_draft(long());
  settle();
  let after = [edges(&window, "UiTextInput"), edges(&window, "UiTextarea")];
  assert_eq!(after, short);
}

#[test]
fn the_message_box_grows_with_its_text_and_shrinks_again() {
  let window = open(7);
  let bridge = window.global::<MessagesBridge>();
  let height = |text: SharedString| {
    bridge.set_text_draft(text);
    settle();
    let mut found = ElementHandle::find_by_element_type_name(&window, "UiTextarea");
    found.next().unwrap().size().height
  };
  // The row below it moves down.
  let below = || {
    let mut found = ElementHandle::find_by_accessible_label(&window, "Position");
    found.next().map(|label| label.absolute_position().y)
  };
  let one_line = height("Welcome".into());
  let start = below().unwrap();
  assert_eq!(one_line, 32.0, "as high as the title");
  let two_lines = height("Please move the blue car. ".repeat(5).into());
  assert!(two_lines > one_line, "{two_lines}");
  assert!((below().unwrap() - start - (two_lines - one_line)).abs() < 1.0);
  assert!(height(long()) > two_lines);
  assert_eq!(height("Welcome".into()), one_line);
}

#[test]
fn enter_in_the_message_box_saves_and_adds_no_line() {
  let window = open(7);
  let bridge = window.global::<MessagesBridge>();
  let saves = std::rc::Rc::new(std::cell::Cell::new(0));
  let count = std::rc::Rc::clone(&saves);
  bridge.on_text_accepted(move || count.set(count.get() + 1));
  bridge.set_text_draft("Welcome".into());
  bridge.set_title_wanted(true);
  settle(); // starts the timer that gives the focus
  settle();
  tap(&window, Key::Return); // from the title to the message
  tap(&window, Key::Return);
  assert_eq!(saves.get(), 2);
  assert_eq!(bridge.get_text_draft(), "Welcome");
}

#[test]
fn a_long_end_message_of_a_timer_leaves_the_field_as_it_is() {
  let window = open(6);
  let short = edges(&window, "UiTextInput");
  assert!(!short.is_empty());
  window.global::<TimersBridge>().set_end_draft(long());
  settle();
  assert_eq!(edges(&window, "UiTextInput"), short);
}

#[test]
fn a_long_text_follows_the_cursor_and_shows_its_start_when_left() {
  let window = open(7);
  window.global::<MessagesBridge>().set_title_draft(long());
  settle();
  // The title is the lowest one-line field of the tab.
  let fields = ElementHandle::find_by_element_type_name(&window, "UiTextInput");
  let field = fields
    .max_by(|a, b| a.absolute_position().y.total_cmp(&b.absolute_position().y))
    .unwrap();
  let (at, size) = (field.absolute_position(), field.size());
  let (left, right) = (at.x, at.x + size.width);
  let position = LogicalPosition::new(left + 20.0, at.y + size.height / 2.0);
  let button = PointerEventButton::Left;
  let events = window.window();
  events.dispatch_event(WindowEvent::PointerMoved { position });
  events.dispatch_event(WindowEvent::PointerPressed { position, button });
  events.dispatch_event(WindowEvent::PointerReleased { position, button });
  settle();
  // The text itself, wider than its field.
  let text = || {
    let all = edges(&window, "MenuTextInput").into_iter();
    all
      .max_by(|a, b| (a.1 - a.0).total_cmp(&(b.1 - b.0)))
      .unwrap()
  };
  let start = text().0;
  assert!(start >= left && text().1 > right, "{:?}", text());

  tap(&window, Key::End);
  let end = text();
  assert!(end.0 < left, "it scrolls: {end:?}");
  assert!(
    (right - 30.0..=right).contains(&end.1),
    "to its end: {end:?}"
  );
  tap(&window, Key::Home);
  assert_eq!(text().0, start, "and back");

  tap(&window, Key::End);
  window.invoke_focus_keys();
  settle();
  assert_eq!(text().0, start, "without the cursor its start shows");
}
