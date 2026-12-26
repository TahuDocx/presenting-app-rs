//! Songs panel reports real clicks and typing through `SongsBridge`.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::rc::Rc;
use std::time::Duration;

use i_slint_backend_testing::ElementHandle;
use presenting_ui::{ControlWindow, SongRowData, SongsBridge};
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{
  ComponentHandle, LogicalPosition, LogicalSize, Model, ModelRc, ModelTracker, SharedString,
  VecModel,
};

type Log = Rc<RefCell<Vec<String>>>;

fn open() -> (ControlWindow, Log) {
  i_slint_backend_testing::init_no_event_loop();
  let window = ControlWindow::new().unwrap();
  window.window().set_size(LogicalSize::new(1440.0, 900.0));
  window
    .window()
    .dispatch_event(WindowEvent::WindowActiveChanged(true));
  let row = SongRowData {
    slug: "zulu".into(),
    title: "Zulu Song".into(),
    ..SongRowData::default()
  };
  window.set_songs(ModelRc::new(VecModel::from(vec![row])));
  let log = Log::default();
  let bridge = window.global::<SongsBridge>();
  let note = |log: &Log| {
    let log = Rc::clone(log);
    move |line: String| log.borrow_mut().push(line)
  };
  let add = note(&log);
  bridge.on_sidebar_clicked(move |i| add(format!("side {i}")));
  let add = note(&log);
  bridge.on_tag_clicked(move |i| add(format!("tag {i}")));
  let add = note(&log);
  bridge.on_search_edited(move |q| add(format!("search {q}")));
  let add = note(&log);
  bridge.on_row_clicked(move |i| add(format!("row {i}")));
  let add = note(&log);
  bridge.on_row_double_clicked(move |i| add(format!("double {i}")));
  let add = note(&log);
  bridge.on_add_clicked(move |i| add(format!("add {i}")));
  let add = note(&log);
  bridge.on_empty_clicked(move || add("empty".into()));
  let add = note(&log);
  bridge.on_delete_confirmed(move || add("delete".into()));
  (window, log)
}

/// Left click in the middle of the first element with this accessible label.
fn click(window: &ControlWindow, label: &str) {
  let found = ElementHandle::find_by_accessible_label(window, label).next();
  let element = found.expect(label);
  let (at, size) = (element.absolute_position(), element.size());
  let position = LogicalPosition::new(at.x + size.width / 2.0, at.y + size.height / 2.0);
  let button = PointerEventButton::Left;
  let window = window.window();
  window.dispatch_event(WindowEvent::PointerMoved { position });
  window.dispatch_event(WindowEvent::PointerPressed { position, button });
  window.dispatch_event(WindowEvent::PointerReleased { position, button });
}

#[test]
fn bridge_songs_reports_clicks_and_typing() {
  let (window, log) = open();
  click(&window, "Hymn");
  click(&window, "Recent");
  click(&window, "+ Service");
  click(&window, "Zulu Song");
  click(&window, "Zulu Song");
  click(&window, "Search songs, lyrics, author, CCLI...");
  let text = SharedString::from("z");
  window
    .window()
    .dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
  window
    .window()
    .dispatch_event(WindowEvent::KeyReleased { text });
  assert_eq!(
    *log.borrow(),
    [
      "tag 2", "side 1", "add 0", "row 0", "row 0", "double 0", "search z"
    ]
  );
  assert_eq!(window.global::<SongsBridge>().get_query(), "z");
}

#[test]
fn bridge_songs_shows_empty_state_and_delete_dialog() {
  let (window, log) = open();
  let bridge = window.global::<SongsBridge>();
  window.set_songs(ModelRc::new(VecModel::<SongRowData>::default()));
  bridge.set_empty_title("No songs match this filter".into());
  bridge.set_empty_action("Show All Songs".into());
  click(&window, "Show All Songs");
  bridge.set_delete_text("Permanently delete it?".into());
  click(&window, "Delete");
  assert_eq!(*log.borrow(), ["empty", "delete"]);
}

/// Songs titled "Song 0", "Song 1", ... that note which rows the panel reads.
struct Numbered {
  count: usize,
  read: Rc<RefCell<BTreeSet<usize>>>,
}

impl Model for Numbered {
  type Data = SongRowData;
  fn row_count(&self) -> usize {
    self.count
  }
  fn row_data(&self, row: usize) -> Option<SongRowData> {
    self.read.borrow_mut().insert(row);
    (row < self.count).then(|| SongRowData {
      title: format!("Song {row}").into(),
      ..SongRowData::default()
    })
  }
  fn model_tracker(&self) -> &dyn ModelTracker {
    &()
  }
}

#[test]
fn bridge_songs_builds_only_the_visible_rows() {
  let (window, log) = open();
  let read = Rc::new(RefCell::new(BTreeSet::new()));
  let numbered = |count| {
    ModelRc::new(Numbered {
      count,
      read: Rc::clone(&read),
    })
  };
  window.set_songs(numbered(666));
  click(&window, "Song 1");
  // The search API skips clipped rows, so count what the panel read instead.
  let built = read.borrow().len();
  assert!((1..=30).contains(&built), "{built} of 666 rows built");

  // Past the double-click time: Slint counts clicks per window position, not per row.
  i_slint_backend_testing::mock_elapsed_time(Duration::from_secs(1));

  // The wheel scrolls to row 100; its click reports its own index.
  let row = ElementHandle::find_by_accessible_label(&window, "Song 1")
    .next()
    .unwrap();
  let at = row.absolute_position();
  let position = LogicalPosition::new(at.x + 5.0, at.y + 5.0);
  window
    .window()
    .dispatch_event(WindowEvent::PointerScrolled {
      position,
      delta_x: 0.0,
      delta_y: -32.0 * 100.0,
    });
  click(&window, "Song 101");
  assert!(read.borrow().len() <= 60);

  // A filter leaves two songs while the list is scrolled down: both are shown.
  window.set_songs(numbered(2));
  i_slint_backend_testing::mock_elapsed_time(Duration::from_secs(1));
  click(&window, "Song 1");
  assert_eq!(*log.borrow(), ["row 1", "row 101", "row 1"]);
}
