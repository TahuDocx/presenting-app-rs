//! Service panel on `ControlState`: playlists, rows, clicks and the header buttons.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::rc::Rc;
use std::sync::Arc;

use presenting_ui::bind::Studio;
use presenting_ui::{ControlWindow, ServiceBridge};
use serde_json::{Value, json};
use slint::{ComponentHandle, Model};
use support::FakeBackend;

fn playlist(id: &str) -> Value {
  json!({"schemaVersion": 1, "id": id, "name": "Sunday", "createdAt": "", "updatedAt": "",
  "items": [
    {"id": "a", "kind": "song", "title": "Grace", "subtitle": "Key: G", "songSlug": "grace"},
    {"id": "b", "kind": "audio", "title": "Pad"},
    {"id": "c", "kind": "note", "title": "Cue"},
    {"id": "d", "kind": "media", "title": "Sky", "mediaKind": "image"}
  ]})
}

/// Two readable playlists and one corrupt one; `p1` is open.
fn open() -> (Arc<FakeBackend>, ControlWindow, Rc<Studio>) {
  i_slint_backend_testing::init_no_event_loop();
  let backend = Arc::new(FakeBackend::new());
  let window = ControlWindow::new().unwrap();
  let studio = Studio::new(&window, backend.clone());
  backend.ok("readPlaylist", playlist("p1"));
  studio.dispatch(|state, be| {
    let summary = |id: &str, name: &str, corrupt: bool| {
      serde_json::from_value(json!({"id": id, "name": name, "itemCount": 4,
        "updatedAt": "", "corrupt": corrupt}))
      .unwrap()
    };
    state.playlists = vec![
      summary("p1", "Sunday", false),
      summary("bad", "Broken", true),
      summary("p2", "Youth", false),
    ];
    state.open_playlist(be, "p1");
  });
  (backend, window, studio)
}

/// `badge|title|subtitle` of each row.
fn rows(window: &ControlWindow) -> Vec<String> {
  let rows = window.get_service_items();
  rows
    .iter()
    .map(|row| format!("{}|{}|{}", row.kind_badge, row.title, row.subtitle))
    .collect()
}

#[test]
fn service_panel_shows_the_playlist() {
  let (_backend, window, _studio) = open();
  let bridge = window.global::<ServiceBridge>();
  let names: Vec<_> = bridge.get_playlists().iter().collect();
  assert_eq!(names, ["Sunday", "Youth"]);
  assert_eq!(bridge.get_selected_playlist_index(), 0);
  assert!(bridge.get_has_playlist());
  assert_eq!(bridge.get_active_item_index(), -1);
  assert_eq!(bridge.get_save_status(), "Saved");
  assert_eq!(
    rows(&window),
    ["SONG|Grace|Key: G", "AUD|Pad|", "NOTE|Cue|", "IMG|Sky|"]
  );
}

#[test]
fn service_clicks_select_and_double_click_presents() {
  let (backend, window, studio) = open();
  let bridge = window.global::<ServiceBridge>();
  bridge.invoke_item_clicked(2);
  assert_eq!(bridge.get_active_item_index(), 2);
  assert_eq!(studio.state().status_message, "Note: Cue");
  bridge.invoke_item_double_clicked(0);
  assert_eq!(bridge.get_active_item_index(), 0);
  assert_eq!(backend.calls_to("readSong"), [json!(["grace"])]);
  bridge.invoke_item_clicked(9);
  assert_eq!(bridge.get_active_item_index(), 0);
}

#[test]
fn service_header_and_footer_actions() {
  let (backend, window, studio) = open();
  let bridge = window.global::<ServiceBridge>();
  bridge.invoke_playlist_selected(1); // the corrupt file is not in the list
  assert_eq!(
    backend.calls_to("readPlaylist"),
    [json!(["p1"]), json!(["p2"])]
  );
  bridge.invoke_add_note_clicked(); // no dialog yet: an empty note must not be added
  assert_eq!(rows(&window).len(), 4);
  bridge.invoke_delete_playlist_clicked();
  assert!(window.get_danger_open());
  assert_eq!(window.get_danger_title(), "Delete Service Plan");
  assert_eq!(window.get_danger_confirm_label(), "Delete Service Plan");
  assert!(backend.calls_to("deletePlaylist").is_empty());
  assert!(studio.state().pending_confirm.is_some());
}
