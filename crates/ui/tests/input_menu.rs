//! Right-click menu of the text fields: each row edits the field that was clicked, and the mouse
//! selects text.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use i_slint_backend_testing::ElementHandle;
use presenting_ui::bind::Studio;
use presenting_ui::{ControlWindow, MediaBridge, NameDialog, SongsBridge};
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, LogicalSize, SharedString};
use support::FakeBackend;

const SONGS_TAB: i32 = 0;
const MEDIA_TAB: i32 = 2;

// Middle of each row, from the top of the menu: 5 px padding, 28 px rows, 9 px separators.
const UNDO: f32 = 19.0;
const REDO: f32 = 47.0;
const CUT: f32 = 84.0;
const COPY: f32 = 112.0;
const PASTE: f32 = 140.0;
const PASTE_PLAIN: f32 = 168.0;
const SELECT_ALL: f32 = 205.0;

fn open(tab: i32) -> (ControlWindow, Rc<Studio>) {
  i_slint_backend_testing::init_no_event_loop();
  let window = ControlWindow::new().unwrap();
  window.window().set_size(LogicalSize::new(1440.0, 900.0));
  let studio = Studio::new(&window, Arc::new(FakeBackend::new()));
  window.set_active_bottom_tab(tab);
  settle();
  (window, studio)
}

/// Let changed callbacks and timers run.
fn settle() {
  i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(50));
}

fn press(window: &ControlWindow, x: f32, y: f32, button: PointerEventButton) {
  let position = LogicalPosition::new(x, y);
  let events = window.window();
  events.dispatch_event(WindowEvent::PointerMoved { position });
  events.dispatch_event(WindowEvent::PointerPressed { position, button });
  events.dispatch_event(WindowEvent::PointerReleased { position, button });
  settle();
}

/// Left edge, right edge and middle height of the last text field in the window.
fn field(window: &ControlWindow) -> (f32, f32, f32) {
  let fields = ElementHandle::find_by_element_type_name(window, "UiTextInput");
  let last = fields.last().expect("a text field");
  let (at, size) = (last.absolute_position(), last.size());
  (at.x, at.x + size.width, at.y + size.height - 13.0)
}

/// Right-click the last text field and choose the row at `row`.
fn choose(window: &ControlWindow, row: f32) {
  let (left, _, y) = field(window);
  press(window, left + 60.0, y, PointerEventButton::Right);
  assert!(window.get_context_menu_open(), "the menu opens");
  assert_eq!(window.get_context_menu_kind(), "input");
  let (x, top) = (window.get_context_menu_x(), window.get_context_menu_y());
  press(window, x + 40.0, top + row, PointerEventButton::Left);
  assert!(!window.get_context_menu_open(), "the menu closes");
}

fn songs_query(window: &ControlWindow) -> SharedString {
  window.global::<SongsBridge>().get_query()
}

#[test]
fn select_all_cut_undo_redo_change_the_field_and_the_search() {
  let (window, studio) = open(SONGS_TAB);
  window.global::<SongsBridge>().set_query("grace".into());
  studio.dispatch(|state, _| state.library_search = "grace".into());
  choose(&window, CUT);
  assert_eq!(songs_query(&window), "grace", "nothing is selected");
  choose(&window, SELECT_ALL);
  choose(&window, CUT);
  assert_eq!(songs_query(&window), "");
  assert_eq!(studio.state().library_search, "", "the list follows");
  choose(&window, UNDO);
  assert_eq!(songs_query(&window), "grace");
  choose(&window, REDO);
  assert_eq!(songs_query(&window), "");
}

#[test]
fn copy_and_both_pastes() {
  let (window, _studio) = open(SONGS_TAB);
  window.global::<SongsBridge>().set_query("ab".into());
  choose(&window, SELECT_ALL);
  choose(&window, COPY);
  assert_eq!(songs_query(&window), "ab");
  choose(&window, PASTE); // over the selection
  choose(&window, PASTE); // at the cursor
  choose(&window, PASTE_PLAIN);
  assert_eq!(songs_query(&window), "ababab");
}

#[test]
fn only_the_clicked_field_changes() {
  let (window, _studio) = open(MEDIA_TAB);
  window.global::<MediaBridge>().set_query("loops".into());
  choose(&window, SELECT_ALL); // the Media search has the menu too
  window.global::<MediaBridge>().invoke_new_playlist_clicked();
  let dialog = window.global::<NameDialog>();
  assert!(dialog.get_open());
  dialog.set_text("Easter".into());
  settle();
  choose(&window, SELECT_ALL);
  choose(&window, CUT);
  assert_eq!(dialog.get_text(), "");
  assert!(dialog.get_open(), "the dialog stays open");
  assert_eq!(window.global::<MediaBridge>().get_query(), "loops");
}

#[test]
fn the_mouse_selects_text_and_a_right_click_keeps_the_selection() {
  let (window, _studio) = open(SONGS_TAB);
  window.global::<SongsBridge>().set_query("grace".into());
  settle();
  let (left, right, y) = field(&window);
  let events = window.window();
  let button = PointerEventButton::Left;
  let start = LogicalPosition::new(left + 29.0, y);
  events.dispatch_event(WindowEvent::PointerMoved { position: start });
  events.dispatch_event(WindowEvent::PointerPressed {
    position: start,
    button,
  });
  for x in [left + 40.0, right - 40.0] {
    let position = LogicalPosition::new(x, y);
    events.dispatch_event(WindowEvent::PointerMoved { position });
  }
  let position = LogicalPosition::new(right - 40.0, y);
  events.dispatch_event(WindowEvent::PointerReleased { position, button });
  settle();
  choose(&window, CUT);
  assert_eq!(songs_query(&window), "");
}
