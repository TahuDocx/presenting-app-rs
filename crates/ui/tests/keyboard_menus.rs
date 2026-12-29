//! Arrow keys in the menu bar, in right-click menus with a submenu, and in select lists.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use i_slint_backend_testing::ElementHandle;
use presenting_ui::bind::Studio;
use presenting_ui::{ControlWindow, UiContextMenuItem, UiMenuGroupData, UiSubmenuItem};
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, LogicalSize, ModelRc, SharedString, VecModel};
use support::FakeBackend;

const SONGS_TAB: i32 = 0;
const TIMERS_TAB: i32 = 6;

type Log = Rc<RefCell<Vec<String>>>;

fn open() -> (ControlWindow, Rc<Studio>) {
  // Once per test thread; some tests open several windows.
  thread_local!(static READY: () = i_slint_backend_testing::init_no_event_loop());
  READY.with(|()| {});
  let window = ControlWindow::new().unwrap();
  window.window().set_size(LogicalSize::new(1440.0, 900.0));
  let studio = Studio::new(&window, Arc::new(FakeBackend::new()));
  window.set_active_bottom_tab(SONGS_TAB);
  let events = window.window();
  events.dispatch_event(WindowEvent::WindowActiveChanged(true));
  settle();
  (window, studio)
}

/// Let changed callbacks and short timers run.
fn settle() {
  i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(20));
}

fn tap(window: &ControlWindow, key: impl Into<SharedString>) {
  let text = key.into();
  let window = window.window();
  window.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
  window.dispatch_event(WindowEvent::KeyReleased { text });
  settle();
}

fn taps(window: &ControlWindow, keys: &[Key]) {
  for key in keys {
    tap(window, *key);
  }
}

fn row(id: &str) -> UiContextMenuItem {
  UiContextMenuItem {
    id: id.into(),
    label: id.into(),
    ..UiContextMenuItem::default()
  }
}

fn separator() -> UiContextMenuItem {
  UiContextMenuItem {
    is_separator: true,
    ..UiContextMenuItem::default()
  }
}

fn disabled(id: &str) -> UiContextMenuItem {
  UiContextMenuItem {
    disabled: true,
    ..row(id)
  }
}

/// A row with the submenu `ids`; an id that starts with `-` is disabled.
fn parent(id: &str, ids: &[&str]) -> UiContextMenuItem {
  let rows = ids.iter().map(|id| UiSubmenuItem {
    id: id.trim_start_matches('-').into(),
    label: (*id).into(),
    disabled: id.starts_with('-'),
    ..UiSubmenuItem::default()
  });
  UiContextMenuItem {
    has_submenu: true,
    submenu: ModelRc::new(VecModel::from(rows.collect::<Vec<_>>())),
    ..row(id)
  }
}

fn model<T: Clone + 'static>(rows: Vec<T>) -> ModelRc<T> {
  ModelRc::new(VecModel::from(rows))
}

/// Right-click a slide card; the menu has the rows `items`. The log gets the chosen ids.
fn context_menu(items: Vec<UiContextMenuItem>) -> (ControlWindow, Rc<Studio>, Log) {
  let (window, studio) = open();
  let weak = window.as_weak();
  window.on_context_menu_opening(move |_, _| {
    weak.unwrap().set_context_menu_items(model(items.clone()));
  });
  let log = Log::default();
  let sink = Rc::clone(&log);
  window.on_menu_action(move |id| sink.borrow_mut().push(id.to_string()));
  let position = LogicalPosition::new(370.0, 190.0);
  let button = PointerEventButton::Right;
  let events = window.window();
  events.dispatch_event(WindowEvent::PointerMoved { position });
  events.dispatch_event(WindowEvent::PointerPressed { position, button });
  events.dispatch_event(WindowEvent::PointerReleased { position, button });
  // Away from the menu, so that no row is under the pointer.
  let position = LogicalPosition::new(1000.0, 500.0);
  events.dispatch_event(WindowEvent::PointerMoved { position });
  settle();
  assert!(window.get_context_menu_open());
  (window, studio, log)
}

#[test]
fn disabled_rows_and_separators_are_skipped() {
  let rows = vec![
    disabled("a"),
    row("b"),
    separator(),
    disabled("c"),
    row("d"),
    disabled("e"),
  ];
  for (keys, chosen) in [
    (&[Key::DownArrow][..], "b"),
    (&[Key::DownArrow, Key::DownArrow], "d"),
    (&[Key::DownArrow, Key::DownArrow, Key::DownArrow], "d"), // stays on the last row
    (&[Key::UpArrow], "d"),
    (&[Key::UpArrow, Key::UpArrow, Key::UpArrow], "b"),
    (&[Key::End], "d"),
    (&[Key::End, Key::Home], "b"),
  ] {
    let (window, _studio, log) = context_menu(rows.clone());
    taps(&window, keys);
    tap(&window, Key::Return);
    assert_eq!(*log.borrow(), [chosen], "{keys:?}");
    assert!(!window.get_context_menu_open());
  }
}

#[test]
fn enter_without_a_row_and_other_keys_do_nothing() {
  let (window, studio, log) = context_menu(vec![row("a"), row("b")]);
  taps(&window, &[Key::Return, Key::LeftArrow, Key::RightArrow]);
  tap(&window, "b");
  assert!(log.borrow().is_empty());
  assert!(window.get_context_menu_open(), "the menu stays");
  assert_eq!(studio.state().active_slide_index, None, "no slide step");
  tap(&window, Key::Escape);
  assert!(!window.get_context_menu_open());
  tap(&window, Key::RightArrow);
  let slide = studio.state().active_slide_index;
  assert!(slide.is_some(), "the shortcuts work again");
}

#[test]
fn right_opens_a_submenu_and_left_goes_back() {
  let rows = || vec![row("a"), parent("more", &["-x", "y", "z"]), row("c")];
  let (window, _studio, log) = context_menu(rows());
  taps(&window, &[Key::DownArrow, Key::DownArrow, Key::RightArrow]);
  taps(&window, &[Key::DownArrow, Key::Return]);
  assert_eq!(*log.borrow(), ["z"]);

  let (window, _studio, log) = context_menu(rows());
  taps(&window, &[Key::DownArrow, Key::DownArrow, Key::Return]);
  assert!(log.borrow().is_empty(), "Enter opens the submenu");
  tap(&window, " ");
  assert_eq!(*log.borrow(), ["y"], "the first enabled row");

  let (window, _studio, log) = context_menu(rows());
  taps(&window, &[Key::DownArrow, Key::DownArrow, Key::RightArrow]);
  taps(&window, &[Key::LeftArrow, Key::DownArrow, Key::Return]);
  assert_eq!(*log.borrow(), ["c"]);

  let (window, _studio, log) = context_menu(rows());
  taps(&window, &[Key::DownArrow, Key::DownArrow, Key::RightArrow]);
  tap(&window, Key::Escape);
  assert!(
    !window.get_context_menu_open(),
    "Escape closes both, as in React"
  );
  assert!(log.borrow().is_empty());
}

#[test]
fn a_long_submenu_scrolls_with_the_keys() {
  let ids: Vec<String> = (0..100).map(|i| format!("r{i}")).collect();
  let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
  let (window, _studio, log) = context_menu(vec![parent("more", &ids)]);
  taps(&window, &[Key::DownArrow, Key::RightArrow, Key::End]);
  let shown = |label: &str| ElementHandle::find_by_accessible_label(&window, label).count() > 0;
  assert!(shown("r99") && !shown("r0"));
  taps(&window, &[Key::UpArrow, Key::Return]);
  assert_eq!(*log.borrow(), ["r98"]);
}

/// The menu bar with three small menus and the focus on its first menu.
fn menu_bar() -> (ControlWindow, Rc<Studio>, Log) {
  let (window, studio) = open();
  let group = |label: &str, items| UiMenuGroupData {
    id: label.into(),
    label: label.into(),
    items: model(items),
  };
  window.set_menubar_menus(model(vec![
    group("File", vec![row("f1"), row("f2")]),
    group(
      "Edit",
      vec![disabled("e0"), row("e1"), parent("e2", &["s1", "s2"])],
    ),
    group("View", vec![row("v1")]),
  ]));
  let log = Log::default();
  let sink = Rc::clone(&log);
  window.on_menubar_command(move |id| sink.borrow_mut().push(id.to_string()));
  settle();
  tap(&window, Key::Tab);
  let ring = ElementHandle::find_by_element_type_name(&window, "FocusRing").next();
  assert!(
    ring.unwrap().absolute_position().x < 80.0,
    "File has the focus"
  );
  (window, studio, log)
}

#[test]
fn the_menu_bar_is_one_tab_stop_with_arrow_keys() {
  let (window, _studio, log) = menu_bar();
  let ring_x = || {
    let ring = ElementHandle::find_by_element_type_name(&window, "FocusRing").next();
    ring.unwrap().absolute_position().x
  };
  let file = ring_x();
  tap(&window, Key::RightArrow);
  assert!(ring_x() > file, "Edit");
  taps(&window, &[Key::RightArrow, Key::RightArrow]);
  assert_eq!(ring_x(), file, "round to File");
  taps(&window, &[Key::LeftArrow, Key::DownArrow, Key::Return]);
  assert_eq!(*log.borrow(), ["v1"], "Down opens View on its first row");
  tap(&window, Key::Tab);
  assert!(ring_x() > 400.0, "the next Tab leaves the menu bar");
}

#[test]
fn left_and_right_change_the_open_menu() {
  let (window, _studio, log) = menu_bar();
  taps(&window, &[Key::Return, Key::RightArrow, Key::Return]);
  assert_eq!(log.take(), ["e1"]);
  taps(&window, &[Key::Return, Key::DownArrow, Key::RightArrow]);
  taps(&window, &[Key::DownArrow, Key::Return]);
  assert_eq!(
    log.take(),
    ["s2"],
    "Right on the last row opens its submenu"
  );
  taps(
    &window,
    &[Key::Return, Key::LeftArrow, Key::LeftArrow, Key::Return],
  );
  assert_eq!(log.take(), ["v1"]);
}

#[test]
fn arrow_keys_choose_in_a_select_list() {
  let (window, studio) = open();
  window.set_active_bottom_tab(TIMERS_TAB);
  settle();
  let select = ElementHandle::find_by_element_type_name(&window, "UiSelect")
    .find(|select| select.absolute_position().x > 1200.0 && select.absolute_position().y > 640.0)
    .expect("the corner of the timer");
  let at = select.absolute_position();
  for _ in 0..80 {
    tap(&window, Key::Tab);
    let ring = ElementHandle::find_by_element_type_name(&window, "FocusRing").next();
    let ring = ring.map(|ring| ring.absolute_position());
    if ring.is_some_and(|ring| (ring.x - at.x).abs() < 6.0 && (ring.y - at.y).abs() < 6.0) {
      break;
    }
  }
  let position = || {
    let state = studio.state();
    let timer = state.timers.iter().find(|t| t.id == "timer-countdown");
    format!("{:?}", timer.unwrap().position.unwrap())
  };
  assert_eq!(position(), "TopRight");
  taps(&window, &[Key::DownArrow, Key::DownArrow]);
  assert_eq!(
    position(),
    "TopRight",
    "the list is open, nothing is chosen yet"
  );
  tap(&window, Key::Return);
  assert_ne!(position(), "TopRight");
  let second = position();
  taps(&window, &[Key::Return, Key::Home, Key::Escape]);
  assert_eq!(position(), second, "Escape chooses nothing");
  taps(&window, &[Key::UpArrow, Key::Home]);
  tap(&window, " ");
  assert_eq!(position(), "TopRight");
  // A letter goes to the option that begins with it.
  tap(&window, Key::Return);
  tap(&window, "b");
  assert_eq!(position(), "TopRight", "only highlighted");
  tap(&window, Key::Return);
  assert!(position().starts_with("Bottom"), "{}", position());
}

#[test]
fn typed_letters_go_to_a_row_of_a_menu() {
  let rows = || {
    vec![
      row("Add"),
      disabled("Black"),
      separator(),
      row("Bring Up"),
      row("Bring Back"),
      row("Delete"),
    ]
  };
  let long = Duration::from_millis(1100);
  let (window, _studio, log) = context_menu(rows());
  tap(&window, "b");
  tap(&window, Key::Return);
  assert_eq!(*log.borrow(), ["Bring Up"], "not the disabled one");

  // Space belongs to the word; a pause begins a new one.
  let (window, _studio, log) = context_menu(rows());
  for key in ["b", "r", "i", "n", "g", " ", "b"] {
    tap(&window, key);
  }
  assert!(log.borrow().is_empty(), "Space chose nothing");
  i_slint_backend_testing::mock_elapsed_time(long);
  tap(&window, "d");
  i_slint_backend_testing::mock_elapsed_time(long);
  tap(&window, " ");
  assert_eq!(*log.borrow(), ["Delete"]);
}

#[test]
fn typed_letters_go_to_a_row_of_a_submenu() {
  let rows = vec![row("a"), parent("more", &["one", "-two", "three", "tree"])];
  let (window, _studio, log) = context_menu(rows);
  tap(&window, "m");
  tap(&window, Key::RightArrow);
  tap(&window, "t");
  tap(&window, "r");
  tap(&window, Key::Return);
  assert_eq!(*log.borrow(), ["tree"]);
}
