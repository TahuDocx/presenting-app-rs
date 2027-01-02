//! Every long list builds only the rows on screen: with all rows built, 1000 rows blocked the window
//! for up to 6 seconds (bench: `presenting-app` example `big_lists`).
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::rc::Rc;
use std::time::Duration;

use i_slint_backend_testing::{ElementHandle, mock_elapsed_time};
use presenting_ui::{
  BackupBridge, BackupRow, BibleBridge, BibleHitData, ControlWindow, DeckCardData, EditBridge,
  EditThumbData, MediaCardData, MessageRowData, MessagesBridge, ServiceItemData, SlideCardData,
  SlideGroupData, SlidesBridge, SongRowData, TemplateCardData, UiContextMenuItem, UiSubmenuItem,
};
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{
  ComponentHandle, LogicalPosition, LogicalSize, Model, ModelRc, ModelTracker, SharedString,
  VecModel,
};

const ROWS: usize = 1000;
/// More than any panel shows at 1440 x 900.
const FEW: usize = 80;

/// Rows titled "Row 0", "Row 1", ... that note which ones a panel reads.
struct Counting<T> {
  count: usize,
  row: fn(SharedString) -> T,
  read: Rc<RefCell<BTreeSet<usize>>>,
}

impl<T> Model for Counting<T> {
  type Data = T;
  fn row_count(&self) -> usize {
    self.count
  }
  fn row_data(&self, row: usize) -> Option<T> {
    self.read.borrow_mut().insert(row);
    (row < self.count).then(|| (self.row)(format!("Row {row}").into()))
  }
  fn model_tracker(&self) -> &dyn ModelTracker {
    &()
  }
}

/// Middle of the visible element with this label; the search skips clipped elements.
fn find(window: &ControlWindow, label: &str) -> Option<LogicalPosition> {
  let element = ElementHandle::find_by_accessible_label(window, label).next()?;
  let (at, size) = (element.absolute_position(), element.size());
  Some(LogicalPosition::new(
    at.x + size.width / 2.0,
    at.y + size.height / 2.0,
  ))
}

fn click(window: &ControlWindow, label: &str) {
  let position = find(window, label).expect(label);
  let button = PointerEventButton::Left;
  let window = window.window();
  window.dispatch_event(WindowEvent::PointerMoved { position });
  window.dispatch_event(WindowEvent::PointerPressed { position, button });
  window.dispatch_event(WindowEvent::PointerReleased { position, button });
  mock_elapsed_time(Duration::from_secs(1));
}

/// Show 1000 rows, scroll to the end and back to a short list; few rows may be read each time.
fn check<T: 'static>(
  name: &str,
  row: fn(SharedString) -> T,
  open: impl Fn(&ControlWindow),
  set: impl Fn(&ControlWindow, ModelRc<T>, usize),
) {
  check_along(name, (0.0, -1_000_000.0), row, open, set);
}

/// `check` for a list that `far` scrolls to its end.
fn check_along<T: 'static>(
  name: &str,
  far: (f32, f32),
  row: fn(SharedString) -> T,
  open: impl Fn(&ControlWindow),
  set: impl Fn(&ControlWindow, ModelRc<T>, usize),
) {
  i_slint_backend_testing::init_no_event_loop();
  let window = ControlWindow::new().unwrap();
  window.window().set_size(LogicalSize::new(1440.0, 900.0));
  let read = Rc::new(RefCell::new(BTreeSet::new()));
  let show = |count| {
    let read = Rc::clone(&read);
    set(&window, ModelRc::new(Counting { count, row, read }), count);
    mock_elapsed_time(Duration::from_secs(1));
  };
  show(ROWS);
  open(&window);
  mock_elapsed_time(Duration::from_secs(1));

  let position = find(&window, "Row 0").unwrap_or_else(|| panic!("{name}: no first row"));
  let built = std::mem::take(&mut *read.borrow_mut()).len();
  assert!(built <= FEW, "{name}: {built} of {ROWS} rows built");

  window
    .window()
    .dispatch_event(WindowEvent::PointerScrolled {
      position,
      delta_x: far.0,
      delta_y: far.1,
    });
  mock_elapsed_time(Duration::from_secs(1));
  assert!(find(&window, "Row 999").is_some(), "{name}: no last row");
  assert!(find(&window, "Row 0").is_none(), "{name}: did not scroll");
  let built = read.borrow().len();
  assert!(built <= 2 * FEW, "{name}: {built} rows built at the end");

  show(5);
  let left = find(&window, "Row 1").is_some();
  assert!(left, "{name}: empty after the list got shorter");
}

fn deck(title: SharedString) -> DeckCardData {
  DeckCardData {
    title,
    ..DeckCardData::default()
  }
}

fn slide(number_label: SharedString) -> SlideCardData {
  SlideCardData {
    number_label,
    ..SlideCardData::default()
  }
}

#[test]
fn visible_rows_songs() {
  let row = |title| SongRowData {
    title,
    ..SongRowData::default()
  };
  let open = |w: &ControlWindow| w.set_active_bottom_tab(0);
  check("songs", row, open, |w, rows, _| w.set_songs(rows));
}

#[test]
fn visible_rows_messages() {
  let row = |text| MessageRowData {
    text,
    ..MessageRowData::default()
  };
  let open = |w: &ControlWindow| w.set_active_bottom_tab(7);
  check("messages", row, open, |w, rows, _| {
    w.global::<MessagesBridge>().set_rows(rows);
  });
}

#[test]
fn visible_rows_bible_search() {
  let row = |reference| BibleHitData {
    reference,
    ..BibleHitData::default()
  };
  let open = |w: &ControlWindow| {
    w.global::<BibleBridge>().set_searching(true);
    w.set_active_bottom_tab(3);
  };
  check("bible search", row, open, |w, rows, _| {
    w.global::<BibleBridge>().set_results(rows);
  });
}

#[test]
fn visible_rows_presentations_grid() {
  let open = |w: &ControlWindow| w.set_active_bottom_tab(1);
  check("presentations", deck, open, |w, rows, _| w.set_decks(rows));
}

#[test]
fn visible_rows_presentations_list() {
  let open = |w: &ControlWindow| {
    w.set_active_bottom_tab(1);
    w.set_slides(ModelRc::new(VecModel::<SlideCardData>::default()));
    // Two "List" switches exist (Slides, Presentations); the bottom bin's is the lowest one.
    let tabs = ElementHandle::find_by_accessible_label(w, "List");
    let lowest = tabs.max_by(|a, b| {
      let y = |e: &ElementHandle| e.absolute_position().y;
      y(a).total_cmp(&y(b))
    });
    lowest.unwrap().invoke_accessible_default_action();
  };
  // The grid is built before the switch, so its cards count too.
  check("presentations list", deck, open, |w, rows, _| {
    w.set_decks(rows);
  });
}

#[test]
fn visible_rows_media() {
  let row = |name| MediaCardData {
    name,
    ..MediaCardData::default()
  };
  let open = |w: &ControlWindow| w.set_active_bottom_tab(2);
  check("media", row, open, |w, rows, _| w.set_media_items(rows));
}

#[test]
fn visible_rows_templates() {
  let row = |name| TemplateCardData {
    name,
    ..TemplateCardData::default()
  };
  let open = |w: &ControlWindow| w.set_active_bottom_tab(5);
  check("templates", row, open, |w, rows, _| w.set_templates(rows));
}

#[test]
fn visible_rows_backups() {
  let row = |name| BackupRow {
    name,
    ..BackupRow::default()
  };
  let open = |w: &ControlWindow| {
    let bridge = w.global::<BackupBridge>();
    bridge.set_tab(1);
    bridge.set_open(true);
  };
  check("backups", row, open, |w, rows, _| {
    w.global::<BackupBridge>().set_rows(rows);
  });
}

#[test]
fn visible_rows_select_list() {
  // The element search does not look into popups, so this counts the rows read and asks for the choice.
  i_slint_backend_testing::init_no_event_loop();
  let window = ControlWindow::new().unwrap();
  window.window().set_size(LogicalSize::new(1440.0, 900.0));
  window.set_active_mode(1);
  let bridge = window.global::<EditBridge>();
  bridge.set_edit_target(1);
  bridge.set_font_idx(-1);
  let read = Rc::new(RefCell::new(BTreeSet::new()));
  bridge.set_font_options(ModelRc::new(Counting {
    count: ROWS,
    row: |name| name,
    read: Rc::clone(&read),
  }));
  let picked = Rc::new(RefCell::new(Vec::new()));
  let sink = Rc::clone(&picked);
  bridge.on_value_edited(move |key, value| sink.borrow_mut().push((key.to_string(), value)));
  mock_elapsed_time(Duration::from_secs(1));
  let rows = || std::mem::take(&mut *read.borrow_mut());
  let tap = |key: Key| {
    let text = SharedString::from(key);
    let inner = window.window();
    inner.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
    inner.dispatch_event(WindowEvent::KeyReleased { text });
    mock_elapsed_time(Duration::from_secs(1));
  };

  let trigger = find(&window, "--").unwrap();
  rows();
  click(&window, "--");
  let at = |row: f32| LogicalPosition::new(trigger.x, trigger.y + 13.0 + 4.0 + 4.0 + 27.0 * row);
  let move_to = |position: LogicalPosition| {
    // The test window draws nothing: it builds the rows at one event and finds them at the next.
    for _ in 0..2 {
      let inner = window.window();
      inner.dispatch_event(WindowEvent::PointerMoved { position });
      mock_elapsed_time(Duration::from_secs(1));
    }
  };
  move_to(at(0.5));
  let first = rows();
  assert!(first.contains(&1) && first.len() <= FEW, "{first:?}");

  // The arrow keys and End bring their row into view; a pointer that lies still does not take it back.
  tap(Key::End);
  move_to(at(0.5));
  let last = rows();
  assert!(last.contains(&999) && last.len() <= FEW, "{last:?}");
  tap(Key::Return);
  assert_eq!(picked.take(), [("font".to_string(), 999)]);

  // Opened again, the list shows the chosen row; the wheel scrolls and a click takes the row under it.
  click(&window, "Row 999");
  move_to(at(5.5));
  let again = rows();
  assert!(again.contains(&995) && !again.contains(&0), "{again:?}");
  let inner = window.window();
  inner.dispatch_event(WindowEvent::PointerScrolled {
    position: at(5.5),
    delta_x: 0.0,
    delta_y: 1_000_000.0,
  });
  mock_elapsed_time(Duration::from_secs(1));
  move_to(at(5.5));
  let (position, button) = (at(5.5), PointerEventButton::Left);
  inner.dispatch_event(WindowEvent::PointerPressed { position, button });
  inner.dispatch_event(WindowEvent::PointerReleased { position, button });
  mock_elapsed_time(Duration::from_secs(1));
  assert_eq!(picked.take(), [("font".to_string(), 5)]);
}

#[test]
fn visible_rows_service_plan() {
  let row = |title| ServiceItemData {
    title,
    ..ServiceItemData::default()
  };
  check(
    "service",
    row,
    |_| {},
    |w, rows, _| w.set_service_items(rows),
  );
}

#[test]
fn visible_rows_slides_grid() {
  check(
    "slides grid",
    slide,
    |_| {},
    |w, rows, _| w.set_slides(rows),
  );
}

#[test]
fn visible_rows_slides_list() {
  let open = |w: &ControlWindow| w.set_slides_view_mode(1);
  check("slides list", slide, open, |w, rows, count| {
    let groups: Vec<SlideGroupData> = (0..count / 5)
      .map(|g| SlideGroupData {
        first: i32::try_from(g * 5).unwrap(),
        count: 5,
        ..SlideGroupData::default()
      })
      .collect();
    let bridge = w.global::<SlidesBridge>();
    bridge.set_groups(ModelRc::new(VecModel::from(groups)));
    w.set_slides(rows);
  });
}

#[test]
fn visible_rows_submenu() {
  i_slint_backend_testing::init_no_event_loop();
  let window = ControlWindow::new().unwrap();
  window.window().set_size(LogicalSize::new(1440.0, 900.0));
  let read = Rc::new(RefCell::new(BTreeSet::new()));
  let rows = ModelRc::new(Counting {
    count: ROWS,
    row: |label| UiSubmenuItem {
      label,
      ..UiSubmenuItem::default()
    },
    read: Rc::clone(&read),
  });
  let weak = window.as_weak();
  window.on_context_menu_opening(move |_, _| {
    let entry = UiContextMenuItem {
      label: "More".into(),
      has_submenu: true,
      submenu: rows.clone(),
      ..UiContextMenuItem::default()
    };
    let items = ModelRc::new(VecModel::from(vec![entry]));
    weak.unwrap().set_context_menu_items(items);
  });
  let position = LogicalPosition::new(700.0, 560.0);
  let button = PointerEventButton::Right;
  let slint_window = window.window();
  slint_window.dispatch_event(WindowEvent::PointerMoved { position });
  slint_window.dispatch_event(WindowEvent::PointerPressed { position, button });
  slint_window.dispatch_event(WindowEvent::PointerReleased { position, button });
  // The first and last row are also read, for the mark column and the separator.
  let position = LogicalPosition::new(720.0, 579.0);
  let button = PointerEventButton::Left;
  slint_window.dispatch_event(WindowEvent::PointerMoved { position });
  slint_window.dispatch_event(WindowEvent::PointerPressed { position, button });
  slint_window.dispatch_event(WindowEvent::PointerReleased { position, button });
  mock_elapsed_time(Duration::from_secs(1));
  let _ = slint_window.take_snapshot();
  let built = read.borrow().len();
  assert!((10..=FEW).contains(&built), "{built} of {ROWS} rows built");

  let position = LogicalPosition::new(920.0, 400.0);
  slint_window.dispatch_event(WindowEvent::PointerScrolled {
    position,
    delta_x: 0.0,
    delta_y: -1_000_000.0,
  });
  mock_elapsed_time(Duration::from_secs(1));
  slint_window.dispatch_event(WindowEvent::PointerMoved { position });
  let _ = slint_window.take_snapshot();
  assert!(read.borrow().contains(&(ROWS - 10)), "did not scroll");
  assert!(read.borrow().len() <= 2 * FEW);
}

#[test]
fn visible_rows_report_their_own_index_after_scrolling() {
  i_slint_backend_testing::init_no_event_loop();
  let window = ControlWindow::new().unwrap();
  window.window().set_size(LogicalSize::new(1440.0, 900.0));
  let clicked = Rc::new(RefCell::new(Vec::new()));
  let log = Rc::clone(&clicked);
  window.on_slide_selected(move |index| log.borrow_mut().push(index));
  let slides: Vec<SlideCardData> = (0..ROWS)
    .map(|i| slide(format!("Row {i}").into()))
    .collect();
  window.set_slides(ModelRc::new(VecModel::from(slides)));
  let position = find(&window, "Row 0").unwrap();
  window
    .window()
    .dispatch_event(WindowEvent::PointerScrolled {
      position,
      delta_x: 0.0,
      delta_y: -1_000_000.0,
    });
  click(&window, "Row 998");
  assert_eq!(*clicked.borrow(), [998]);
}

#[test]
fn visible_rows_filmstrip() {
  let row = |name| EditThumbData {
    number: name,
    ..EditThumbData::default()
  };
  let open = |w: &ControlWindow| w.set_active_mode(1);
  let far = (-1_000_000.0, 0.0);
  check_along("filmstrip", far, row, open, |w, rows, _| {
    w.global::<EditBridge>().set_filmstrip(rows);
  });
}
