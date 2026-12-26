//! A list is one Tab stop: arrow keys move in it and scroll, Enter does what React's row does.
//! Also the splitters and the window buttons.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use i_slint_backend_testing::ElementHandle;
use presenting_ui::{
  BibleBridge, BibleVerseData, ControlHandle, ControlWindow, DeckCardData, MediaBridge,
  MediaCardData, PresBridge, ServiceBridge, ServiceItemData, SlideCardData, SongRowData,
  SongsBridge,
};
use slint::platform::{Key, WindowEvent};
use slint::{ComponentHandle, LogicalSize, ModelRc, SharedString, VecModel};
use support::FakeBackend;

type Log = Rc<RefCell<Vec<(&'static str, i32)>>>;

/// A window without a state, so a test sees which callback a key calls.
fn open(tab: i32) -> (ControlWindow, Log) {
  i_slint_backend_testing::init_no_event_loop();
  let window = ControlWindow::new().unwrap();
  window.window().set_size(LogicalSize::new(1440.0, 900.0));
  window.set_active_bottom_tab(tab);
  let events = window.window();
  events.dispatch_event(WindowEvent::WindowActiveChanged(true));
  settle();
  (window, Log::default())
}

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

fn log(log: &Log, name: &'static str) -> impl Fn(i32) + 'static {
  let log = Rc::clone(log);
  move |index| log.borrow_mut().push((name, index))
}

/// Left, top, right and bottom of the focus ring.
fn ring(window: &ControlWindow) -> Option<[f32; 4]> {
  let rings: Vec<_> = ElementHandle::find_by_element_type_name(window, "FocusRing").collect();
  assert!(rings.len() <= 1, "{} rings", rings.len());
  rings.first().map(|ring| {
    let (at, size) = (ring.absolute_position(), ring.size());
    [at.x, at.y, at.x + size.width, at.y + size.height]
  })
}

/// True when the ring is around the visible text `label`.
fn is_on(window: &ControlWindow, label: &str) -> bool {
  let Some([left, top, right, bottom]) = ring(window) else {
    return false;
  };
  let mut found = ElementHandle::find_by_accessible_label(window, label);
  found.any(|text| {
    let (at, size) = (text.absolute_position(), text.size());
    let middle = (at.x + 1.0, at.y + size.height / 2.0);
    (left..right).contains(&middle.0) && (top..bottom).contains(&middle.1)
  })
}

fn tab_to(window: &ControlWindow, label: &str) {
  for _ in 0..120 {
    tap(window, Key::Tab);
    if is_on(window, label) {
      return;
    }
  }
  panic!("Tab does not reach {label}");
}

fn rows<T: Clone + 'static>(count: usize, row: impl Fn(SharedString) -> T) -> ModelRc<T> {
  let rows = (0..count).map(|i| row(format!("Row {i}").into()));
  ModelRc::new(VecModel::from(rows.collect::<Vec<_>>()))
}

#[test]
fn songs_move_scroll_and_open_with_the_keys() {
  let (window, calls) = open(0);
  window.set_songs(rows(200, |title| SongRowData {
    title,
    ..SongRowData::default()
  }));
  window
    .global::<SongsBridge>()
    .on_row_clicked(log(&calls, "open"));
  tab_to(&window, "Row 0");
  taps(&window, &[Key::DownArrow, Key::DownArrow, Key::UpArrow]);
  assert!(is_on(&window, "Row 1"));
  tap(&window, Key::Return);
  tap(&window, " ");
  assert_eq!(calls.take(), [("open", 1), ("open", 1)]);
  tap(&window, Key::End);
  assert!(is_on(&window, "Row 199"), "scrolled to the end");
  tap(&window, Key::DownArrow);
  tap(&window, Key::Return);
  assert_eq!(calls.take(), [("open", 199)]);
  tap(&window, Key::Home);
  assert!(is_on(&window, "Row 0"));
  // Only the row with the focus has its button in the Tab order.
  tap(&window, Key::Tab);
  assert!(is_on(&window, "+ Service"));
  tap(&window, Key::Tab);
  assert!(!is_on(&window, "+ Service"));
}

#[test]
fn a_shorter_list_keeps_the_focus_inside() {
  let (window, calls) = open(0);
  let song = |title| SongRowData {
    title,
    ..SongRowData::default()
  };
  window.set_songs(rows(50, song));
  window
    .global::<SongsBridge>()
    .on_row_clicked(log(&calls, "open"));
  tab_to(&window, "Row 0");
  tap(&window, Key::End);
  window.set_songs(rows(3, song));
  settle();
  tap(&window, Key::Return);
  assert_eq!(calls.take(), [("open", 2)]);
}

#[test]
fn decks_and_media_move_in_a_grid() {
  let (window, calls) = open(1);
  window.set_decks(rows(30, |title| DeckCardData {
    title,
    ..DeckCardData::default()
  }));
  let bridge = window.global::<PresBridge>();
  bridge.on_deck_clicked(log(&calls, "deck"));
  tab_to(&window, "Row 0");
  taps(&window, &[Key::RightArrow, Key::RightArrow, Key::LeftArrow]);
  tap(&window, Key::Return);
  assert_eq!(calls.take(), [("deck", 1)]);
  tap(&window, Key::DownArrow);
  tap(&window, Key::Return);
  let below = calls.take()[0].1;
  assert!((4..10).contains(&below), "one row down: {below}");
  taps(&window, &[Key::UpArrow, Key::UpArrow, Key::Return]);
  assert_eq!(calls.take(), [("deck", 1)]);

  window.set_active_bottom_tab(2);
  window.set_media_items(rows(30, |name| MediaCardData {
    name,
    ..MediaCardData::default()
  }));
  let bridge = window.global::<MediaBridge>();
  bridge.on_card_double_clicked(log(&calls, "present"));
  settle();
  tab_to(&window, "Row 0");
  taps(&window, &[Key::RightArrow, Key::Return]);
  assert_eq!(calls.take(), [("present", 1)], "Enter shows the media");
}

#[test]
fn the_service_plan_presents_with_enter() {
  let (window, calls) = open(0);
  window.set_service_items(rows(40, |title| ServiceItemData {
    title,
    ..ServiceItemData::default()
  }));
  let bridge = window.global::<ServiceBridge>();
  bridge.set_active_item_index(-1);
  bridge.on_item_clicked(log(&calls, "select"));
  bridge.on_item_double_clicked(log(&calls, "present"));
  tab_to(&window, "Row 0");
  taps(&window, &[Key::DownArrow, Key::Return]);
  tap(&window, " "); // Space stays the shortcut for the next slide
  assert_eq!(calls.take(), [("present", 1)]);
}

#[test]
fn slides_keep_left_right_and_space_for_presenting() {
  let (window, calls) = open(0);
  window.set_slides(rows(100, |number_label| SlideCardData {
    number_label,
    ..SlideCardData::default()
  }));
  window.set_active_slide_index(-1);
  window.on_slide_selected(log(&calls, "slide"));
  let passed = Rc::new(RefCell::new(Vec::new()));
  let sink = Rc::clone(&passed);
  window.on_key_pressed(move |text, _, _, _, _| {
    let is_tab = text == SharedString::from(Key::Tab);
    sink.borrow_mut().push(text);
    !is_tab
  });
  tab_to(&window, "Row 0");
  passed.take();
  for row in ["Row 1", "Row 2", "Row 3", "Row 4", "Row 5"] {
    tap(&window, Key::DownArrow);
    assert!(is_on(&window, row), "one slide at a time, four cards in a row");
  }
  tap(&window, Key::UpArrow);
  taps(&window, &[Key::LeftArrow, Key::RightArrow]);
  tap(&window, " ");
  let expected: [SharedString; 3] = [Key::LeftArrow.into(), Key::RightArrow.into(), " ".into()];
  assert_eq!(passed.take(), expected);
  assert!(is_on(&window, "Row 4"));
  tap(&window, Key::Return);
  assert_eq!(calls.take(), [("slide", 4)]);
  tap(&window, Key::End);
  assert!(is_on(&window, "Row 99"));
}

#[test]
fn bible_columns_choose_with_enter() {
  let (window, calls) = open(3);
  let bridge = window.global::<BibleBridge>();
  let books = ["Genesis", "Exodus", "Leviticus"].map(SharedString::from);
  bridge.set_books(ModelRc::new(VecModel::from(books.to_vec())));
  bridge.set_chapter_count(50);
  bridge.set_book_index(0);
  bridge.set_chapter_index(0);
  bridge.set_verse_first(0);
  let verse = |n: usize| BibleVerseData {
    verse_num: i32::try_from(n).unwrap() + 1,
    ..BibleVerseData::default()
  };
  let verses: Vec<_> = (0..40).map(verse).collect();
  window.set_bible_verses(ModelRc::new(VecModel::from(verses)));
  bridge.on_book_clicked(log(&calls, "book"));
  bridge.on_chapter_clicked(log(&calls, "chapter"));
  bridge.on_verse_double_clicked(log(&calls, "present"));
  settle();
  tab_to(&window, "Genesis");
  taps(&window, &[Key::DownArrow, Key::Return, Key::Tab]);
  assert!(is_on(&window, "Ch 1"), "the next Tab stop");
  taps(&window, &[Key::End, Key::Return, Key::Tab]);
  taps(&window, &[Key::DownArrow, Key::DownArrow, Key::Return]);
  assert_eq!(calls.take(), [("book", 1), ("chapter", 49), ("present", 2)]);
}

#[test]
fn splitters_move_16_px_per_key_and_save() {
  i_slint_backend_testing::init_no_event_loop();
  let backend = Arc::new(FakeBackend::new());
  let handle = ControlHandle::with_backend("test", "", false, backend.clone()).unwrap();
  let window = handle.window();
  window.window().set_size(LogicalSize::new(1440.0, 900.0));
  let events = window.window();
  events.dispatch_event(WindowEvent::WindowActiveChanged(true));
  settle();
  let saved = |key: &str| {
    let calls = backend.calls_to("saveMachineSettings");
    let last = calls.last().expect("a save");
    last[0]["workspaceLayout"][key].as_f64().unwrap()
  };
  let mut changed = Vec::new();
  for _ in 0..150 {
    tap(window, Key::Tab);
    let Some([x0, y0, x1, y1]) = ring(window) else {
      continue;
    };
    if y1 - y0 > 300.0 && x1 - x0 < 20.0 {
      let is_left = x0 < 720.0;
      let (left, right) = (window.get_left_col_width(), window.get_right_col_width());
      tap(window, Key::RightArrow);
      if is_left {
        assert_eq!(saved("leftColumnWidthPx"), f64::from(left) + 16.0);
        changed.push("left");
      } else {
        assert_eq!(saved("rightColumnWidthPx"), f64::from(right) - 16.0);
        tap(window, Key::LeftArrow);
        assert_eq!(saved("rightColumnWidthPx"), f64::from(right));
        changed.push("right");
      }
    } else if x1 - x0 > 1000.0 && y1 - y0 < 20.0 {
      let bottom = window.get_bottom_bin_height();
      tap(window, Key::UpArrow);
      assert_eq!(saved("bottomBinHeightPx"), f64::from(bottom) + 16.0);
      changed.push("bottom");
      break;
    }
  }
  assert_eq!(changed, ["left", "right", "bottom"]);
  assert!(!window.get_layout_dragging());
}

#[test]
fn window_buttons_are_in_the_tab_order() {
  let (window, calls) = open(0);
  let button = |name| {
    let press = log(&calls, name);
    move || press(0)
  };
  window.on_minimize_clicked(button("minimize"));
  window.on_maximize_clicked(button("maximize"));
  window.on_close_clicked(button("close"));
  for label in ["Minimize", "Maximize", "Close"] {
    tab_to(&window, label);
    tap(&window, Key::Return);
  }
  let names: Vec<_> = calls.take().into_iter().map(|(name, _)| name).collect();
  assert_eq!(names, ["minimize", "maximize", "close"]);
}
