//! Drag and drop with the mouse: library items and plan rows into the Service Plan, media onto slides.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use i_slint_backend_testing::{ElementHandle, mock_elapsed_time};
use presenting_core::content::Song;
use presenting_core::workspace::BottomBinTabId;
use presenting_ui::bind::Studio;
use presenting_ui::state::control::ViewMode;
use presenting_ui::{BibleBridge, ControlWindow, InspectorBridge};
use serde_json::{Value, json};
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, LogicalSize, Model};
use support::FakeBackend;

const LEFT: PointerEventButton = PointerEventButton::Left;

fn plan(titles: &[String]) -> Value {
  let items = titles
    .iter()
    .map(|title| json!({"id": title, "kind": "note", "title": title}));
  json!({"schemaVersion": 1, "id": "p1", "name": "Sunday", "createdAt": "", "updatedAt": "",
    "items": items.collect::<Vec<_>>()})
}

fn media(id: &str, name: &str, kind: &str, missing: bool) -> Value {
  json!({"id": id, "name": name, "filePath": format!("C:/media/{name}"), "kind": kind,
    "collections": [], "sizeBytes": 10, "codecStatus": "native", "addedAt": "2026-01-01",
    "mediaUrl": format!("media://{id}"), "isOutsideMediaFolder": false, "missingOnDisk": missing})
}

/// A library with every kind of item, and a plan with these notes.
fn open(titles: &[&str]) -> (Arc<FakeBackend>, ControlWindow, Rc<Studio>) {
  let (backend, window, studio) = open_without_plan();
  let titles: Vec<String> = titles.iter().map(ToString::to_string).collect();
  backend.ok("readPlaylist", plan(&titles));
  studio.dispatch(|state, be| state.open_playlist(be, "p1"));
  settle();
  (backend, window, studio)
}

fn open_without_plan() -> (Arc<FakeBackend>, ControlWindow, Rc<Studio>) {
  i_slint_backend_testing::init_no_event_loop();
  let backend = Arc::new(FakeBackend::new());
  let songs = json!([
    {"slug": "psalm", "title": "Psalm Song", "tags": [], "collections": [], "slideCount": 9},
    {"slug": "build", "title": "Build Song", "tags": [], "collections": [], "slideCount": 4},
    {"slug": "broken", "title": "Broken Song", "tags": [], "collections": [], "slideCount": 0,
     "corrupt": true},
  ]);
  backend.ok("listSongs", json!({"songs": songs, "corruptCount": 1}));
  let decks = json!([
    {"slug": "welcome", "title": "Welcome Deck", "tags": [], "collections": [], "slideCount": 3,
     "updatedAt": "2026-01-01T00:00:00Z"},
    {"slug": "bad", "title": "Bad Deck", "tags": [], "collections": [], "slideCount": 0,
     "updatedAt": "", "corrupt": true},
  ]);
  backend.ok(
    "listPresentations",
    json!({"presentations": decks, "corruptCount": 1}),
  );
  let items = [
    media("m1", "Sky.jpg", "image", false),
    media("m2", "Gone.jpg", "image", true),
    media("m3", "Pad.mp3", "audio", false),
  ];
  backend.ok(
    "listMedia",
    json!({"collections": ["Backgrounds"], "items": items, "mediaFolder": "C:/media"}),
  );
  let translation = json!({"id": "kjv", "name": "KJV", "abbreviation": "KJV", "language": "en",
    "bookCount": 1});
  backend.ok("listBibleTranslations", json!([translation]));
  let book = json!({"id": 43, "name": "John", "shortName": "John", "aliases": [],
    "chapterCount": 3});
  backend.ok("getBibleBooks", json!([book]));
  let verse = |number: u32| {
    json!({"bookId": 43, "bookName": "John", "chapter": 1, "verse": number,
      "text": format!("text {number}")})
  };
  backend.ok(
    "getBibleChapter",
    json!([verse(1), verse(2), verse(3), verse(4)]),
  );

  let window = ControlWindow::new().unwrap();
  window.window().set_size(LogicalSize::new(1440.0, 900.0));
  let studio = Studio::new(&window, backend.clone());
  studio.dispatch(|state, be| {
    state.load_songs(be);
    state.load_presentations(be);
    state.load_media(be);
  });
  settle();
  (backend, window, studio)
}

fn show(studio: &Studio, tab: BottomBinTabId) {
  studio.dispatch(move |state, be| state.set_bottom_tab(be, tab));
  settle();
}

fn settle() {
  mock_elapsed_time(Duration::from_secs(1));
}

/// A point in the visible element with this label: `down` 0 is its top edge, 1 its bottom edge.
fn on(window: &ControlWindow, label: &str, down: f32) -> LogicalPosition {
  let element = ElementHandle::find_by_accessible_label(window, label).next();
  let element = element.unwrap_or_else(|| panic!("{label} is not shown"));
  let (at, size) = (element.absolute_position(), element.size());
  LogicalPosition::new(at.x + size.width.min(40.0) / 2.0, at.y + size.height * down)
}

fn point(window: &ControlWindow, position: LogicalPosition) {
  window
    .window()
    .dispatch_event(WindowEvent::PointerMoved { position });
}

fn press(window: &ControlWindow, position: LogicalPosition, button: PointerEventButton) {
  point(window, position);
  window
    .window()
    .dispatch_event(WindowEvent::PointerPressed { position, button });
}

fn release(window: &ControlWindow, position: LogicalPosition, button: PointerEventButton) {
  window
    .window()
    .dispatch_event(WindowEvent::PointerReleased { position, button });
}

/// Hold the item at `from` over `to`.
fn hold(window: &ControlWindow, from: LogicalPosition, to: LogicalPosition) {
  press(window, from, LEFT);
  for step in [0.1_f32, 0.4, 0.7, 1.0, 1.0] {
    point(
      window,
      LogicalPosition::new(
        from.x + (to.x - from.x) * step,
        from.y + (to.y - from.y) * step,
      ),
    );
  }
}

fn drag(window: &ControlWindow, from: LogicalPosition, to: LogicalPosition) {
  hold(window, from, to);
  release(window, to, LEFT);
  settle();
}

fn titles(window: &ControlWindow) -> Vec<String> {
  let rows = window.get_service_items();
  rows.iter().map(|row| row.title.to_string()).collect()
}

fn undo_steps(studio: &Studio) -> usize {
  studio.state().history.past.len()
}

#[test]
fn a_song_lands_before_or_after_the_row_under_the_mouse() {
  let (_backend, window, studio) = open(&["Alpha", "Bravo", "Charlie"]);
  drag(
    &window,
    on(&window, "Psalm Song", 0.5),
    on(&window, "Bravo", 0.0),
  );
  assert_eq!(titles(&window), ["Alpha", "Psalm Song", "Bravo", "Charlie"]);
  drag(
    &window,
    on(&window, "Build Song", 0.5),
    on(&window, "Charlie", 1.0),
  );
  assert_eq!(
    titles(&window),
    ["Alpha", "Psalm Song", "Bravo", "Charlie", "Build Song"]
  );
  assert_eq!(undo_steps(&studio), 2);
}

/// The Inspector on the arrangement of a song with these sections.
fn open_arrangement(sections: usize) -> (Arc<FakeBackend>, ControlWindow, Rc<Studio>) {
  let (backend, window, studio) = open(&["Alpha"]);
  let labels = (1..=sections).map(|number| format!("Part {number}"));
  let sections: Vec<Value> = labels
    .map(|label| json!({"id": label, "label": label, "type": "verse", "slides": []}))
    .collect();
  let song = json!({"schemaVersion": 1, "slug": "psalm", "title": "Psalm Song", "tags": [],
    "collections": [], "lyricsRaw": "", "sections": sections});
  backend.ok("setSongArrangement", song.clone());
  studio.dispatch(move |state, _| {
    state.active_song = Some(serde_json::from_value(song).unwrap());
    state.inspector_tab = presenting_core::workspace::InspectorTabId::Arrangement;
  });
  settle();
  (backend, window, studio)
}

fn saved_order(backend: &FakeBackend) -> Option<Value> {
  let calls = backend.calls_to("setSongArrangement");
  calls.last().map(|call| call[1].clone())
}

#[test]
fn a_section_dropped_on_another_takes_its_place() {
  let (backend, window, studio) = open_arrangement(4);
  let chip = |label| on(&window, label, 0.5);
  hold(&window, chip("Part 1"), chip("Part 3"));
  settle();
  let bridge = window.global::<InspectorBridge>();
  assert_eq!(
    (bridge.get_held_section(), bridge.get_section_target()),
    (0, 2)
  );
  release(&window, chip("Part 3"), LEFT);
  settle();
  let order = json!(["Part 2", "Part 3", "Part 1", "Part 4"]);
  assert_eq!(saved_order(&backend), Some(order));
  assert_eq!(undo_steps(&studio), 1);
  assert_eq!(bridge.get_section_target(), -1);
}

#[test]
fn a_section_goes_up_too_and_stays_on_its_own_place() {
  let (backend, window, _studio) = open_arrangement(4);
  let chip = |label| on(&window, label, 0.5);
  drag(&window, chip("Part 2"), chip("Part 2"));
  assert_eq!(saved_order(&backend), None);
  drag(&window, chip("Part 4"), chip("Part 2"));
  let order = json!(["Part 1", "Part 4", "Part 2", "Part 3"]);
  assert_eq!(saved_order(&backend), Some(order));
}

#[test]
fn sections_and_other_items_do_not_mix() {
  let (backend, window, studio) = open_arrangement(3);
  // A section is nothing for the Service Plan, a song nothing for the arrangement.
  drag(
    &window,
    on(&window, "Part 1", 0.5),
    on(&window, "Alpha", 1.0),
  );
  assert_eq!(titles(&window), ["Alpha"]);
  drag(
    &window,
    on(&window, "Build Song", 0.5),
    on(&window, "Part 1", 0.5),
  );
  assert_eq!(saved_order(&backend), None);
  // A read-only library keeps its order.
  studio.dispatch(|state, _| state.library_lock.read_only = true);
  settle();
  drag(
    &window,
    on(&window, "Part 1", 0.5),
    on(&window, "Part 2", 0.5),
  );
  assert_eq!(saved_order(&backend), None);
}

#[test]
fn a_long_arrangement_scrolls_while_a_section_is_held() {
  let (backend, window, _studio) = open_arrangement(20);
  let first = on(&window, "Part 1", 0.5);
  // The Inspector ends at the bottom bin's splitter.
  let end = LogicalPosition::new(first.x, 625.0);
  hold(&window, first, end);
  for _ in 0..200 {
    mock_elapsed_time(Duration::from_millis(16));
  }
  assert!(ElementHandle::find_by_accessible_label(&window, "Part 20").count() > 0);
  release(&window, end, LEFT);
  settle();
  let order = saved_order(&backend).expect("dropped");
  let at = order
    .as_array()
    .unwrap()
    .iter()
    .position(|label| label == "Part 1");
  assert_eq!(at, Some(19), "{order}");
}

#[test]
fn free_space_and_the_header_mean_the_end() {
  let (_backend, window, _studio) = open(&["Alpha", "Bravo"]);
  let below = on(&window, "Bravo", 1.0);
  let below = LogicalPosition::new(below.x, below.y + 150.0);
  drag(&window, on(&window, "Psalm Song", 0.5), below);
  drag(
    &window,
    on(&window, "Build Song", 0.5),
    on(&window, "SERVICE PLAN", 0.5),
  );
  assert_eq!(
    titles(&window),
    ["Alpha", "Bravo", "Psalm Song", "Build Song"]
  );
}

#[test]
fn a_scrolled_plan_takes_the_row_that_is_shown() {
  let names: Vec<String> = (0..60).map(|number| format!("Item {number}")).collect();
  let names: Vec<&str> = names.iter().map(String::as_str).collect();
  let (_backend, window, _studio) = open(&names);
  window
    .window()
    .dispatch_event(WindowEvent::PointerScrolled {
      position: on(&window, "Item 1", 0.5),
      delta_x: 0.0,
      delta_y: -960.0,
    });
  settle();
  drag(
    &window,
    on(&window, "Psalm Song", 0.5),
    on(&window, "Item 24", 0.0),
  );
  assert_eq!(
    titles(&window)[23..26],
    ["Item 23", "Psalm Song", "Item 24"]
  );
}

#[test]
fn holding_near_an_edge_scrolls_the_plan() {
  let names: Vec<String> = (0..60).map(|number| format!("Item {number}")).collect();
  let names: Vec<&str> = names.iter().map(String::as_str).collect();
  let (_backend, window, _studio) = open(&names);
  let footer = on(&window, "60 items", 0.5);
  let edge = LogicalPosition::new(on(&window, "Item 1", 0.5).x, footer.y - 30.0);
  hold(&window, on(&window, "Psalm Song", 0.5), edge);
  for _ in 0..600 {
    mock_elapsed_time(Duration::from_millis(16));
  }
  let end = ElementHandle::find_by_accessible_label(&window, "Item 59").next();
  assert!(end.is_some(), "scrolled to the end");
  release(&window, edge, LEFT);
  let at = titles(&window)
    .iter()
    .position(|title| title == "Psalm Song");
  assert!(at.unwrap() > 55, "{at:?}");
}

#[test]
fn decks_media_and_verses_can_be_dragged_too() {
  let (_backend, window, studio) = open(&["Alpha"]);
  let top = on(&window, "Alpha", 0.0);
  show(&studio, BottomBinTabId::Presentations);
  drag(&window, on(&window, "Welcome Deck", 0.5), top);
  show(&studio, BottomBinTabId::Media);
  drag(&window, on(&window, "Sky.jpg", 0.5), top);
  assert_eq!(titles(&window), ["Sky.jpg", "Welcome Deck", "Alpha"]);

  show(&studio, BottomBinTabId::Bible);
  window
    .global::<BibleBridge>()
    .invoke_verse_clicked(0, false);
  window.global::<BibleBridge>().invoke_verse_clicked(1, true);
  settle();
  drag(&window, on(&window, "v. 2", 0.5), top);
  assert_eq!(titles(&window)[0], "John 1:1-2", "the selection");
  drag(&window, on(&window, "v. 4", 0.5), top);
  assert_eq!(titles(&window)[0], "John 1:4", "one other verse");
}

#[test]
fn plan_rows_change_places() {
  let (_backend, window, studio) = open(&["Alpha", "Bravo", "Charlie", "Delta"]);
  drag(
    &window,
    on(&window, "Alpha", 0.5),
    on(&window, "Charlie", 1.0),
  );
  assert_eq!(titles(&window), ["Bravo", "Charlie", "Alpha", "Delta"]);
  drag(
    &window,
    on(&window, "Delta", 0.5),
    on(&window, "Bravo", 0.0),
  );
  assert_eq!(titles(&window), ["Delta", "Bravo", "Charlie", "Alpha"]);
  assert_eq!(undo_steps(&studio), 2);

  // Its own place: nothing changes and there is nothing to undo.
  drag(
    &window,
    on(&window, "Bravo", 0.5),
    on(&window, "Charlie", 0.0),
  );
  drag(
    &window,
    on(&window, "Bravo", 0.0),
    on(&window, "Bravo", 1.0),
  );
  assert_eq!(titles(&window), ["Delta", "Bravo", "Charlie", "Alpha"]);
  assert_eq!(undo_steps(&studio), 2);
}

#[test]
fn a_drop_without_a_plan_starts_one() {
  let (backend, window, _studio) = open_without_plan();
  drag(
    &window,
    on(&window, "Psalm Song", 0.5),
    on(&window, "No service plan selected", 0.5),
  );
  let calls = backend.calls_to("createPlaylist");
  assert_eq!(calls.len(), 1);
  assert_eq!(calls[0][0], "Sunday Service");
  assert_eq!(calls[0][1][0]["title"], "Psalm Song");
}

#[test]
fn broken_items_and_other_places_take_nothing() {
  let (backend, window, studio) = open(&["Alpha"]);
  let top = on(&window, "Alpha", 0.0);
  drag(&window, on(&window, "Broken Song", 0.5), top);
  let nowhere = on(&window, "Broken Song", 0.5);
  drag(&window, on(&window, "Psalm Song", 0.5), nowhere);
  show(&studio, BottomBinTabId::Presentations);
  drag(&window, on(&window, "Bad Deck", 0.5), top);
  assert_eq!(titles(&window), ["Alpha"]);
  assert!(
    backend.calls_to("readSong").is_empty(),
    "a drag is no click"
  );
}

#[test]
fn rows_still_take_clicks() {
  let (_backend, window, studio) = open(&["Alpha", "Bravo"]);
  let bravo = on(&window, "Bravo", 0.5);
  press(&window, bravo, LEFT);
  release(&window, bravo, LEFT);
  assert_eq!(
    studio.state().active_service_item_id.as_deref(),
    Some("Bravo")
  );
  settle();
  let song = on(&window, "Psalm Song", 0.5);
  press(&window, song, PointerEventButton::Right);
  release(&window, song, PointerEventButton::Right);
  assert!(window.get_context_menu_open());
}

/// The first slide card of the demo deck.
const CARD: LogicalPosition = LogicalPosition::new(330.0, 190.0);

fn open_song(studio: &Studio) {
  studio.dispatch(|state, _| {
    state.active_song = Some(Song {
      slug: "grace".to_string(),
      ..Song::default()
    });
  });
  show(studio, BottomBinTabId::Media);
}

#[test]
fn a_media_card_becomes_the_background_of_a_song_slide() {
  let (backend, window, studio) = open(&["Alpha"]);
  show(&studio, BottomBinTabId::Media);
  drag(&window, on(&window, "Sky.jpg", 0.5), CARD);
  assert!(
    backend.calls_to("setSongSlideBackground").is_empty(),
    "no saved song is open"
  );
  open_song(&studio);
  drag(&window, on(&window, "Sky.jpg", 0.5), CARD);
  let calls = backend.calls_to("setSongSlideBackground");
  assert_eq!(calls.len(), 1);
  assert_eq!(calls[0][0], "grace");
  assert_eq!(calls[0][2]["kind"], "image");
  assert_eq!(calls[0][2]["src"], "media://m1");
  assert_eq!(titles(&window), ["Alpha"], "not in the plan");

  drag(&window, on(&window, "Gone.jpg", 0.5), CARD);
  drag(&window, on(&window, "Alpha", 0.5), CARD);
  assert_eq!(backend.calls_to("setSongSlideBackground").len(), 1);
}

#[test]
fn list_rows_take_a_background_too() {
  let (backend, window, studio) = open(&["Alpha"]);
  open_song(&studio);
  studio.dispatch(|state, _| state.set_view_mode(ViewMode::List));
  settle();
  drag(&window, on(&window, "Sky.jpg", 0.5), CARD);
  assert_eq!(backend.calls_to("setSongSlideBackground").len(), 1);
}

#[test]
fn files_dropped_on_the_media_tab_are_imported() {
  let (backend, window, studio) = open(&["Alpha"]);
  let paths = [PathBuf::from("C:/x/a.png"), PathBuf::from("C:/x/b.mp4")];
  let read = |_: &std::path::Path| Ok(Vec::new());
  show(&studio, BottomBinTabId::Media);
  studio.files_dropped(&paths, read);
  studio.dispatch(|state, _| state.media_active_collection = "Backgrounds".to_string());
  studio.files_dropped(&paths, read);
  let files = json!(["C:/x/a.png", "C:/x/b.mp4"]);
  assert_eq!(
    backend.calls_to("importMediaFiles"),
    [json!([files, null]), json!([files, "Backgrounds"])]
  );
  window.set_bottom_bin_collapsed(true);
  studio.files_dropped(&paths, read);
  assert_eq!(backend.calls_to("importMediaFiles").len(), 2);
}
