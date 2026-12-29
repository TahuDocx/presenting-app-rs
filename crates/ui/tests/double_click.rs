//! A double click works on every list, whatever its first click does. Slint starts to count again when another
//! element is under the pointer at the second click, so the first one may neither rebuild nor move its row.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use i_slint_backend_testing::{ElementHandle, mock_elapsed_time};
use presenting_core::settings::MachineSettings;
use presenting_core::workspace::BottomBinTabId;
use presenting_ui::bind::Studio;
use presenting_ui::state::control::ViewMode;
use presenting_ui::{
  BibleBridge, ControlWindow, MediaBridge, PresBridge, ServiceBridge, SlidesBridge, SongsBridge,
};
use serde_json::{Value, json};
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, LogicalSize};
use support::FakeBackend;

/// Pause between the clicks of a slow double click; Slint allows 500 ms.
const PAUSE: Duration = Duration::from_millis(400);

struct Bench {
  window: ControlWindow,
  studio: Rc<Studio>,
  /// Rows whose double click arrived.
  doubles: Rc<RefCell<Vec<i32>>>,
}

fn verse(number: u32) -> Value {
  json!({"bookId": 43, "bookName": "John", "chapter": 3, "verse": number, "text": format!("text {number}")})
}

fn deck(slug: &str, title: &str) -> Value {
  json!({
    "schemaVersion": 1, "slug": slug, "title": title, "tags": [], "collections": [], "lyricsRaw": "",
    "sections": [{"id": "s", "label": "Verse 1", "type": "verse", "slides": [
      {"id": "1", "lines": ["first line"]}, {"id": "2", "lines": ["second line"]}]}],
    "createdAt": "", "updatedAt": ""
  })
}

fn media(id: &str, kind: &str) -> Value {
  json!({
    "id": id, "name": id, "filePath": format!("C:/{id}"), "mediaUrl": format!("media://{id}"),
    "kind": kind, "collections": [], "sizeBytes": 0, "codecStatus": "native",
    "isOutsideMediaFolder": false, "missingOnDisk": false, "addedAt": ""
  })
}

fn backend() -> Arc<FakeBackend> {
  let be = Arc::new(FakeBackend::new());
  be.ok("readSong", deck("hymn", "Hymn"));
  be.ok("markSongPresented", deck("hymn", "Hymn"));
  be.ok("readPresentation", deck("talk", "Talk"));
  let machine = serde_json::to_value(MachineSettings::default()).unwrap();
  be.ok("saveMachineSettings", machine);
  let song = |slug: &str| json!({"slug": slug, "title": slug, "tags": [], "collections": [], "slideCount": 2});
  let songs = json!([song("Song A"), song("Song B"), song("Song C")]);
  be.ok("listSongs", json!({"songs": songs, "corruptCount": 0}));
  let talk = |slug: &str| json!({"slug": slug, "title": slug, "tags": [], "collections": [], "slideCount": 2, "updatedAt": ""});
  let decks = json!([talk("Talk A"), talk("Talk B"), talk("Talk C")]);
  be.ok(
    "listPresentations",
    json!({"presentations": decks, "corruptCount": 0}),
  );
  let items: Vec<Value> = (0..4)
    .map(|n| media(&format!("Photo {n}"), "image"))
    .collect();
  let library = [
    items,
    vec![media("Clip", "video"), media("Walk-in", "audio")],
  ]
  .concat();
  be.ok(
    "listMedia",
    json!({"collections": [], "items": library, "mediaFolder": "C:/"}),
  );
  be.ok(
    "listBibleTranslations",
    json!([{"id": "kjv", "name": "kjv", "abbreviation": "KJV", "language": "en", "bookCount": 1}]),
  );
  be.ok(
    "getBibleBooks",
    json!([{"id": 43, "name": "John", "shortName": "John", "aliases": [], "chapterCount": 21}]),
  );
  be.ok("getBibleChapter", json!([verse(1), verse(2), verse(3)]));
  be
}

/// A plan of `padding` notes with one item of every kind below them.
fn plan(padding: usize) -> Value {
  let row = |id: &str, kind: &str, media_kind: &str| {
    json!({"id": id, "kind": kind, "title": format!("My {id}"), "mediaKind": media_kind, "mediaId": id,
      "mediaSrc": format!("media://{id}")})
  };
  let notes = (0..padding).map(|n| json!({"id": format!("n{n}"), "kind": "note", "title": "Pad"}));
  let rows = [
    json!({"id": "song", "kind": "song", "title": "My song", "songSlug": "hymn"}),
    json!({"id": "talk", "kind": "presentation", "title": "My talk", "presentationSlug": "talk"}),
    json!({"id": "verse", "kind": "verse", "title": "My verse", "bibleRef": {
      "translationId": "kjv", "translationAbbreviation": "KJV", "reference": "John 3:1", "verses": [verse(1)]}}),
    row("Clip", "media", "video"),
    row("Photo 0", "media", "image"),
    row("Walk-in", "audio", "audio"),
  ];
  json!({"schemaVersion": 1, "id": "p", "name": "Sunday", "createdAt": "", "updatedAt": "",
    "items": notes.chain(rows).collect::<Vec<_>>()})
}

const PLAN_ROWS: [&str; 6] = [
  "My song",
  "My talk",
  "My verse",
  "My Clip",
  "My Photo 0",
  "My Walk-in",
];

fn open() -> Bench {
  i_slint_backend_testing::init_no_event_loop();
  let window = ControlWindow::new().unwrap();
  window.window().set_size(LogicalSize::new(1440.0, 900.0));
  let studio = Studio::new(&window, backend());
  studio.dispatch(|state, be| {
    state.active_deck = None;
    state.load_songs(be);
    state.load_presentations(be);
    state.load_media(be);
    state.toasts.clear_toasts();
  });
  window.show().unwrap();
  let doubles = Rc::new(RefCell::new(Vec::new()));
  let log = || {
    let doubles = Rc::clone(&doubles);
    move |row: i32| doubles.borrow_mut().push(row)
  };
  // Only the double clicks are replaced: every first click does its real work.
  window
    .global::<ServiceBridge>()
    .on_item_double_clicked(log());
  window.global::<SongsBridge>().on_row_double_clicked(log());
  window.global::<PresBridge>().on_deck_double_clicked(log());
  window.global::<MediaBridge>().on_card_double_clicked(log());
  window
    .global::<BibleBridge>()
    .on_verse_double_clicked(log());
  window
    .global::<SlidesBridge>()
    .on_slide_double_clicked(log());
  Bench {
    window,
    studio,
    doubles,
  }
}

impl Bench {
  /// Click twice on the text `label` without moving, as a hand does; the app works on in between.
  fn double_click(&self, label: &str) -> Vec<i32> {
    let mut found = ElementHandle::find_by_accessible_label(&self.window, label);
    let element = found.next().unwrap_or_else(|| panic!("no {label}"));
    let (at, size) = (element.absolute_position(), element.size());
    let position = LogicalPosition::new(at.x + 4.0, at.y + size.height / 2.0);
    let button = PointerEventButton::Left;
    let window = self.window.window();
    window.dispatch_event(WindowEvent::PointerMoved { position });
    for pause in [PAUSE, Duration::from_secs(2)] {
      window.dispatch_event(WindowEvent::PointerPressed { position, button });
      window.dispatch_event(WindowEvent::PointerReleased { position, button });
      self.studio.tick();
      mock_elapsed_time(pause);
    }
    self.doubles.take()
  }

  fn open_plan(&self, padding: usize, is_bin_collapsed: bool) {
    let plan = plan(padding);
    self.studio.dispatch(move |state, be| {
      state.set_bottom_bin_collapsed(be, is_bin_collapsed);
      state.active_playlist = Some(serde_json::from_value(plan).unwrap());
      state.active_service_item_id = None;
      state.toasts.clear_toasts();
    });
    mock_elapsed_time(Duration::from_secs(1));
  }

  fn open_tab(&self, tab: BottomBinTabId) {
    self
      .studio
      .dispatch(move |state, be| state.set_bottom_tab(be, tab));
    mock_elapsed_time(Duration::from_secs(1));
  }
}

#[test]
fn every_item_of_the_plan_takes_a_double_click() {
  let b = open();
  for is_bin_collapsed in [false, true] {
    for (row, label) in (0..).zip(PLAN_ROWS) {
      b.open_plan(0, is_bin_collapsed);
      let what = format!("{label}, bin collapsed: {is_bin_collapsed}");
      assert_eq!(b.double_click(label), [row], "{what}");
    }
  }
}

#[test]
fn a_low_item_of_the_plan_takes_a_double_click_when_the_bin_is_collapsed() {
  let b = open();
  for (row, label) in (9..).zip(PLAN_ROWS) {
    b.open_plan(9, true);
    assert_eq!(b.double_click(label), [row], "{label}");
  }
}

#[test]
fn one_click_on_a_picture_still_opens_the_collapsed_bin() {
  let b = open();
  b.open_plan(10, true);
  let bridge = b.window.global::<ServiceBridge>();
  bridge.invoke_item_clicked(14);
  let is_collapsed = || b.window.get_bottom_bin_collapsed();
  let selected = b.studio.state().active_service_item_id.clone();
  assert_eq!(selected.as_deref(), Some("Photo 0"), "at once");
  mock_elapsed_time(PAUSE);
  assert!(is_collapsed(), "a second click may come");
  mock_elapsed_time(PAUSE);
  assert!(!is_collapsed());
  assert_eq!(b.window.get_active_bottom_tab(), 2, "Media");

  // Another item was chosen meanwhile: nothing opens.
  b.open_plan(10, true);
  bridge.invoke_item_clicked(14);
  bridge.invoke_item_clicked(10);
  mock_elapsed_time(Duration::from_secs(2));
  assert!(is_collapsed());
}

#[test]
fn every_tab_takes_a_double_click() {
  let b = open();
  for (row, label) in (0..).zip(["Song A", "Song B", "Song C"]) {
    assert_eq!(b.double_click(label), [row], "{label}");
  }
  b.open_tab(BottomBinTabId::Presentations);
  for (row, label) in (0..).zip(["Talk A", "Talk B", "Talk C"]) {
    assert_eq!(b.double_click(label), [row], "{label}");
  }
  b.open_tab(BottomBinTabId::Media);
  let photos = (0..4).map(|n| format!("Photo {n}"));
  let cards = photos.chain(["Clip".to_string(), "Walk-in".to_string()]);
  for (row, label) in (0..).zip(cards) {
    assert_eq!(b.double_click(&label), [row], "{label}");
  }
  b.window.global::<BibleBridge>().invoke_opened();
  b.open_tab(BottomBinTabId::Bible);
  for (row, label) in (0..).zip(["v. 1", "v. 2", "v. 3"]) {
    assert_eq!(b.double_click(label), [row], "{label}");
  }
}

#[test]
fn every_slide_takes_a_double_click() {
  let b = open();
  b.studio
    .dispatch(|state, be| state.select_song(be, "hymn", false));
  for view in [ViewMode::Grid, ViewMode::List] {
    b.studio.dispatch(move |state, _| state.view_mode = view);
    mock_elapsed_time(Duration::from_secs(1));
    assert_eq!(b.double_click("02"), [1], "{view:?}");
  }
}
