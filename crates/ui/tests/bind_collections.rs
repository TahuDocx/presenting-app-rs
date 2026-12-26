//! Collections submenu of songs, decks and media, and the dialog that names a new collection.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::rc::Rc;
use std::sync::Arc;

use i_slint_backend_testing::ElementHandle;
use presenting_core::workspace::BottomBinTabId;
use presenting_ui::bind::Studio;
use presenting_ui::{ControlWindow, MediaBridge, NameDialog, PresBridge, UiMenuMark};
use serde_json::{Value, json};
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, LogicalSize, Model, SharedString};
use support::FakeBackend;

fn library() -> Arc<FakeBackend> {
  let backend = Arc::new(FakeBackend::new());
  let songs = json!([
    {"slug": "zulu", "title": "Zulu Grace", "tags": [], "collections": ["Hymnal"], "slideCount": 9},
    {"slug": "build", "title": "Build My Life", "tags": [], "collections": ["Modern"],
     "slideCount": 4},
    {"slug": "broken", "title": "Broken", "tags": [], "collections": [], "slideCount": 0,
     "corrupt": true},
  ]);
  backend.ok("listSongs", json!({"songs": songs, "corruptCount": 1}));
  let decks = json!([
    {"slug": "notices", "title": "Notices", "tags": [], "collections": ["Sermons"],
     "slideCount": 3, "updatedAt": "2026-01-01T00:00:00Z"},
  ]);
  backend.ok(
    "listPresentations",
    json!({"presentations": decks, "corruptCount": 0}),
  );
  let media = json!([{
    "id": "m1", "name": "Loop.mp4", "filePath": "C:/m/Loop.mp4", "kind": "video",
    "collections": ["Stills"], "sizeBytes": 1, "codecStatus": "native", "addedAt": "",
    "mediaUrl": "media:///m1", "isOutsideMediaFolder": false, "missingOnDisk": false,
  }]);
  backend.ok(
    "listMedia",
    json!({"collections": ["Backgrounds", "Stills"], "items": media, "mediaFolder": "C:/m"}),
  );
  backend
}

fn open(tab: BottomBinTabId) -> (Arc<FakeBackend>, ControlWindow, Rc<Studio>) {
  i_slint_backend_testing::init_no_event_loop();
  let backend = library();
  let window = ControlWindow::new().unwrap();
  window.window().set_size(LogicalSize::new(1440.0, 900.0));
  let studio = Studio::new(&window, backend.clone());
  studio.dispatch(move |state, be| {
    state.set_bottom_tab(be, tab);
    state.load_songs(be);
    state.load_presentations(be);
    state.load_media(be);
  });
  (backend, window, studio)
}

fn click(window: &ControlWindow, x: f32, y: f32, button: PointerEventButton) {
  let position = LogicalPosition::new(x, y);
  let window = window.window();
  window.dispatch_event(WindowEvent::PointerMoved { position });
  window.dispatch_event(WindowEvent::PointerPressed { position, button });
  window.dispatch_event(WindowEvent::PointerReleased { position, button });
}

/// Right-click the row or card labelled `label`.
fn open_menu(window: &ControlWindow, label: &str) {
  let found = ElementHandle::find_by_accessible_label(window, label).next();
  let found = found.expect(label);
  let (at, size) = (found.absolute_position(), found.size());
  let (x, y) = (at.x + size.width / 2.0, at.y + size.height / 2.0);
  click(window, x, y, PointerEventButton::Right);
  assert!(window.get_context_menu_open(), "menu of {label}");
}

/// `label` of each row of the Collections submenu, `*` when ticked, `-` for a separator.
fn collections(window: &ControlWindow) -> Vec<String> {
  let items = window.get_context_menu_items();
  let item = items.iter().find(|item| item.id == "collections").unwrap();
  assert!(!item.disabled);
  let mut lines = Vec::new();
  for row in item.submenu.iter() {
    if row.separator_above {
      lines.push("-".to_string());
    }
    let mark = if row.mark == UiMenuMark::Check {
      "*"
    } else {
      ""
    };
    lines.push(format!("{mark}{}", row.label));
  }
  lines
}

fn choose(window: &ControlWindow, label: &str) {
  let items = window.get_context_menu_items();
  let item = items.iter().find(|item| item.id == "collections").unwrap();
  let row = item.submenu.iter().find(|row| row.label == label);
  window.invoke_menu_action(row.expect(label).id);
}

fn press(window: &ControlWindow, text: impl Into<SharedString>) {
  let text = text.into();
  let window = window.window();
  window.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
  window.dispatch_event(WindowEvent::KeyReleased { text });
}

#[test]
fn song_collections_tick_untick_and_create() {
  let (backend, window, _studio) = open(BottomBinTabId::Songs);
  open_menu(&window, "Zulu Grace");
  assert_eq!(
    collections(&window),
    ["*Hymnal", "Modern", "-", "New Collection…"]
  );
  choose(&window, "Modern");
  choose(&window, "Hymnal");
  choose(&window, "New Collection…");
  let dialog = window.global::<NameDialog>();
  assert!(dialog.get_open());
  assert_eq!(dialog.get_title(), "New Collection");
  assert_eq!(
    dialog.get_description(),
    "Add \"Zulu Grace\" to a new collection."
  );
  dialog.invoke_confirmed("  hymnal ".into());
  assert!(!dialog.get_open());
  assert_eq!(
    backend.calls_to("setSongCollections"),
    [
      json!(["zulu", ["Hymnal", "Modern"]]),
      json!(["zulu", []]),
      json!(["zulu", ["hymnal"]]), // React replaces a name that differs only in case
    ]
  );
}

#[test]
fn corrupt_song_has_no_collections_submenu() {
  let (_backend, window, _studio) = open(BottomBinTabId::Songs);
  open_menu(&window, "Broken");
  let items = window.get_context_menu_items();
  let item = items.iter().find(|item| item.id == "collections").unwrap();
  assert!(item.disabled);
}

#[test]
fn deck_collections_tick_and_create() {
  let (backend, window, studio) = open(BottomBinTabId::Presentations);
  open_menu(&window, "Notices");
  assert_eq!(collections(&window), ["*Sermons", "-", "New Collection…"]);
  choose(&window, "Sermons");
  choose(&window, "New Collection…");
  let dialog = window.global::<NameDialog>();
  assert_eq!(dialog.get_title(), "New Presentation Collection");
  dialog.invoke_confirmed("Youth".into());
  assert_eq!(
    backend.calls_to("setPresentationCollections"),
    [
      json!(["notices", []]),
      json!(["notices", ["Sermons", "Youth"]])
    ]
  );
  studio.dispatch(|state, _| state.library_lock.read_only = true);
  window.invoke_context_menu_opening("presentation".into(), 0);
  let items = window.get_context_menu_items();
  assert!(items.iter().any(|i| i.id == "collections" && i.disabled));
}

#[test]
fn deck_collection_button_adds_an_empty_collection_and_opens_it() {
  let (backend, window, _studio) = open(BottomBinTabId::Presentations);
  let bridge = window.global::<PresBridge>();
  bridge.invoke_new_collection_clicked();
  let dialog = window.global::<NameDialog>();
  assert!(dialog.get_open());
  dialog.invoke_confirmed("Youth".into());
  let rows: Vec<(String, String, bool)> = bridge
    .get_sidebar()
    .iter()
    .map(|row| (row.label.into(), row.count.into(), row.selected))
    .collect();
  let row = |label: &str, count: &str, on| (label.to_string(), count.to_string(), on);
  assert_eq!(
    rows,
    [
      row("All Decks", "1", false),
      row("Sermons", "1", false),
      row("Youth", "0", true)
    ]
  );
  assert!(backend.calls_to("setPresentationCollections").is_empty());
}

#[test]
fn media_collections_tick_and_playlist_button_creates() {
  let (backend, window, studio) = open(BottomBinTabId::Media);
  open_menu(&window, "Loop.mp4");
  assert_eq!(collections(&window), ["Backgrounds", "*Stills"]);
  choose(&window, "Backgrounds");
  assert_eq!(
    backend.calls_to("setMediaCollections"),
    [json!(["m1", ["Stills", "Backgrounds"]])]
  );
  window.global::<MediaBridge>().invoke_new_playlist_clicked();
  let dialog = window.global::<NameDialog>();
  assert_eq!(dialog.get_title(), "New Media Playlist");
  dialog.invoke_confirmed("Easter Loops".into());
  assert_eq!(
    backend.calls_to("createMediaCollection"),
    [json!(["Easter Loops"])]
  );
  assert_eq!(studio.state().media_active_collection, "Easter Loops");
}

#[test]
fn name_dialog_takes_the_keyboard() {
  let (backend, window, _studio) = open(BottomBinTabId::Songs);
  window
    .window()
    .dispatch_event(WindowEvent::WindowActiveChanged(true));
  let dialog = window.global::<NameDialog>();
  let ask = || {
    open_menu(&window, "Zulu Grace");
    let (x, y) = (window.get_context_menu_x(), window.get_context_menu_y());
    let row = y + 5.0 + 4.0 * 28.0;
    click(&window, x + 40.0, row + 14.0, PointerEventButton::Left);
    // Third row, below the separator; the submenu starts about 235 px right of the menu's edge.
    let third = row + 5.0 + 2.0 * 28.0 + 9.0 + 14.0;
    click(&window, x + 290.0, third, PointerEventButton::Left);
    assert!(!window.get_context_menu_open());
    assert!(dialog.get_open());
    i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(20));
  };
  let saved = || -> Vec<Value> { backend.calls_to("setSongCollections") };

  ask();
  press(&window, Key::Return); // no name yet
  assert!(dialog.get_open());
  press(&window, Key::Escape);
  assert!(!dialog.get_open());
  assert!(saved().is_empty());

  ask();
  press(&window, "Z");
  press(&window, Key::Return);
  assert!(!dialog.get_open());
  assert_eq!(saved(), [json!(["zulu", ["Hymnal", "Z"]])]);

  ask();
  assert_eq!(dialog.get_text(), "", "a new dialog starts empty");
}

#[test]
fn submenu_goes_left_at_the_right_edge() {
  let (backend, window, _studio) = open(BottomBinTabId::Songs);
  let found = ElementHandle::find_by_accessible_label(&window, "Zulu Grace").next();
  let y = found.unwrap().absolute_position().y + 8.0;
  click(&window, 1300.0, y, PointerEventButton::Right);
  let (x, y) = (window.get_context_menu_x(), window.get_context_menu_y());
  assert!(x + 196.0 + 196.0 > 1440.0, "menu at {x}");
  let row = y + 5.0 + 4.0 * 28.0; // "Collections" is the fifth row
  click(&window, x + 40.0, row + 14.0, PointerEventButton::Left);
  assert!(window.get_context_menu_open());
  click(
    &window,
    x - 60.0,
    row + 5.0 + 28.0 + 14.0,
    PointerEventButton::Left,
  );
  assert!(!window.get_context_menu_open());
  assert_eq!(
    backend.calls_to("setSongCollections"),
    [json!(["zulu", ["Hymnal", "Modern"]])]
  );
}
