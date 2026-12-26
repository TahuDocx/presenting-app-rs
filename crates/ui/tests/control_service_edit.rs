#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use presenting_core::service::ServicePlaylist;
use presenting_core::service_plan::MoveDirection;
use presenting_ui::state::control::{ControlState, HistoryAction};
use serde_json::{Value, json};
use support::FakeBackend;

fn base_item(id: &str, title: &str) -> Value {
  json!({
    "id": id,
    "kind": "song",
    "title": title,
    "subtitle": "x",
    "songSlug": id
  })
}

fn with_note(id: &str, title: &str, note: &str) -> Value {
  let mut item = base_item(id, title);
  item["note"] = json!(note);
  item
}

fn pl_json(items: Value) -> Value {
  json!({
    "schemaVersion": 1,
    "id": "pl-a",
    "name": "A",
    "createdAt": "2026-12-01T00:00:00.000Z",
    "updatedAt": "2026-12-01T00:00:00.000Z",
    "items": items
  })
}

fn setup_backend() -> FakeBackend {
  let be = FakeBackend::new();
  be.ok("savePlaylist", pl_json(json!([])));
  be
}

fn fresh_state() -> ControlState {
  let mut ctl = ControlState::new();
  ctl.now_ms = 1_000_000;
  ctl.settings.library.autosave_interval_ms = 1500;
  ctl
}

fn base_state() -> ControlState {
  let mut ctl = fresh_state();
  let playlist: ServicePlaylist = serde_json::from_value(pl_json(json!([
    base_item("a", "A"),
    base_item("b", "B"),
    with_note("c", "C", "keep")
  ])))
  .unwrap();
  ctl.active_playlist = Some(playlist);
  ctl.active_service_item_id = Some("b".to_string());
  ctl.status_message = "Ready".to_string();
  ctl
}

fn ids_of(playlist: &ServicePlaylist) -> String {
  playlist
    .items
    .iter()
    .map(|item| item.id.as_str())
    .collect::<Vec<_>>()
    .join(",")
}

fn ids(ctl: &ControlState) -> String {
  ids_of(ctl.active_playlist.as_ref().unwrap())
}

fn labels(ctl: &ControlState) -> Vec<String> {
  ctl
    .history
    .past
    .iter()
    .map(|command| command.label.clone())
    .collect()
}

fn item_note(ctl: &ControlState, id: &str) -> Option<String> {
  ctl
    .active_playlist
    .as_ref()
    .unwrap()
    .items
    .iter()
    .find(|item| item.id == id)
    .unwrap()
    .note
    .clone()
}

fn playlist_parts(action: &HistoryAction) -> (String, Option<String>, String) {
  match action {
    HistoryAction::Playlist {
      playlist,
      item_id,
      status_message,
    } => (ids_of(playlist), item_id.clone(), status_message.clone()),
    other => panic!("expected a playlist history action, got {other:?}"),
  }
}

#[test]
fn control_service_edit_reorder() {
  let mut ctl = base_state();
  let be = setup_backend();
  ctl.reorder_service_item(&be, 0, 2);
  assert_eq!(ids(&ctl), "b,c,a");
  assert_eq!(ctl.active_service_item_id.as_deref(), Some("b"));
  assert_eq!(labels(&ctl), vec!["Reorder Service Plan"]);
  assert_eq!(be.calls_to("savePlaylist").len(), 1);
  assert_eq!(ctl.status_message, "Ready");

  // same index: no mutation
  ctl.reorder_service_item(&be, 1, 1);
  assert_eq!(labels(&ctl).len(), 1);

  // out-of-range target: unchanged list, but React still records it
  ctl.reorder_service_item(&be, 0, 9);
  assert_eq!(ids(&ctl), "b,c,a");
  assert_eq!(labels(&ctl).len(), 2);

  // negative source: unchanged list, still recorded
  ctl.reorder_service_item(&be, -1, 1);
  assert_eq!(ids(&ctl), "b,c,a");
  assert_eq!(labels(&ctl).len(), 3);

  // no active playlist: nothing happens
  let mut ctl = fresh_state();
  let be = setup_backend();
  ctl.reorder_service_item(&be, 0, 1);
  assert_eq!(be.calls().len(), 0);
  assert!(ctl.history.past.is_empty());
}

#[test]
fn control_service_edit_move() {
  let mut ctl = base_state();
  let be = setup_backend();
  ctl.move_service_item(&be, "b", MoveDirection::Up);
  assert_eq!(ids(&ctl), "b,a,c");
  assert_eq!(labels(&ctl), vec!["Move Service Item Up"]);

  // "b" is now first: moving up again changes nothing
  ctl.move_service_item(&be, "b", MoveDirection::Up);
  // "c" is now last: moving down changes nothing
  ctl.move_service_item(&be, "c", MoveDirection::Down);
  // unknown id: nothing changes
  ctl.move_service_item(&be, "zz", MoveDirection::Down);
  assert_eq!(ids(&ctl), "b,a,c");
  assert_eq!(labels(&ctl).len(), 1);

  ctl.move_service_item(&be, "b", MoveDirection::Down);
  assert_eq!(ids(&ctl), "a,b,c");
  assert_eq!(
    labels(&ctl),
    vec!["Move Service Item Up", "Move Service Item Down"]
  );
  assert_eq!(ctl.active_service_item_id.as_deref(), Some("b"));
  assert_eq!(be.calls_to("savePlaylist").len(), 1);
}

#[test]
fn control_service_edit_duplicate() {
  let mut ctl = base_state();
  let be = setup_backend();
  ctl.duplicate_service_item(&be, "c");
  let items = &ctl.active_playlist.as_ref().unwrap().items;
  assert_eq!(items.len(), 4);
  assert_eq!(
    serde_json::to_value(&items[3]).unwrap(),
    json!({
      "id": "svc-42400001",
      "kind": "song",
      "title": "C",
      "subtitle": "x",
      "songSlug": "c",
      "note": "keep"
    })
  );
  assert_eq!(labels(&ctl), vec!["Duplicate \"C\""]);
  assert_eq!(ctl.active_service_item_id.as_deref(), Some("b"));

  // fresh base: duplicate "a" lands right after it
  let mut ctl = base_state();
  ctl.duplicate_service_item(&be, "a");
  let titles: Vec<String> = ctl
    .active_playlist
    .as_ref()
    .unwrap()
    .items
    .iter()
    .map(|item| item.title.clone())
    .collect();
  assert_eq!(titles, vec!["A", "A", "B", "C"]);
  assert_eq!(ids(&ctl), "a,svc-42400001,b,c");

  // unknown id: no new call
  let calls_before = be.calls().len();
  ctl.duplicate_service_item(&be, "zz");
  assert_eq!(be.calls().len(), calls_before);
}

#[test]
fn control_service_edit_note() {
  let mut ctl = base_state();
  let be = setup_backend();
  ctl.update_service_item_note(&be, "a", "  Say hi  ");
  assert_eq!(item_note(&ctl, "a").as_deref(), Some("Say hi"));
  assert_eq!(labels(&ctl), vec!["Edit Note on \"A\""]);

  // same note after trim, blank note on a row without one, unknown id: no change
  ctl.update_service_item_note(&be, "a", "Say hi");
  ctl.update_service_item_note(&be, "b", "   ");
  ctl.update_service_item_note(&be, "zz", "x");
  assert_eq!(labels(&ctl).len(), 1);
  assert_eq!(be.calls_to("savePlaylist").len(), 1);

  // empty note clears the existing note on "c"
  ctl.update_service_item_note(&be, "c", "");
  assert_eq!(item_note(&ctl, "c"), None);
  assert_eq!(
    labels(&ctl),
    vec!["Edit Note on \"A\"", "Edit Note on \"C\""]
  );
  let notes: Vec<Option<String>> = ["a", "b", "c"]
    .iter()
    .map(|id| item_note(&ctl, id))
    .collect();
  assert_eq!(notes, vec![Some("Say hi".to_string()), None, None]);
}

#[test]
fn control_service_edit_remove() {
  let mut ctl = base_state();
  let be = setup_backend();
  ctl.remove_service_item(&be, "a");
  assert_eq!(ids(&ctl), "b,c");
  assert_eq!(ctl.active_service_item_id.as_deref(), Some("b"));
  assert_eq!(labels(&ctl), vec!["Remove \"A\" from Service"]);
  assert_eq!(be.calls_to("savePlaylist").len(), 1);
  {
    let entry = &ctl.history.past[0];
    let (undo_ids, undo_item, undo_status) = playlist_parts(&entry.undo);
    assert_eq!(undo_ids, "a,b,c");
    assert_eq!(undo_item.as_deref(), Some("b"));
    assert_eq!(undo_status, "Undo: Remove \"A\" from Service");
    let (redo_ids, redo_item, redo_status) = playlist_parts(&entry.redo);
    assert_eq!(redo_ids, "b,c");
    assert_eq!(redo_item.as_deref(), Some("b"));
    assert_eq!(redo_status, "Redo: Remove \"A\" from Service");
  }

  // removing the active item clears the selection
  ctl.remove_service_item(&be, "b");
  assert_eq!(ids(&ctl), "c");
  assert_eq!(ctl.active_service_item_id, None);
  assert_eq!(labels(&ctl).len(), 2);
  {
    let entry = &ctl.history.past[1];
    let (undo_ids, undo_item, undo_status) = playlist_parts(&entry.undo);
    assert_eq!(undo_ids, "b,c");
    assert_eq!(undo_item.as_deref(), Some("b"));
    assert_eq!(undo_status, "Undo: Remove \"B\" from Service");
    let (redo_ids, redo_item, redo_status) = playlist_parts(&entry.redo);
    assert_eq!(redo_ids, "c");
    assert_eq!(redo_item, None);
    assert_eq!(redo_status, "Redo: Remove \"B\" from Service");
  }

  // unknown id: no history entry
  ctl.remove_service_item(&be, "zz");
  assert_eq!(labels(&ctl).len(), 2);
}
