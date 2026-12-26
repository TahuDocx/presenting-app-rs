#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use presenting_core::service::{ServiceItem, ServicePlaylist, ServicePlaylistSummary};
use presenting_ui::state::control::{ControlState, HistoryAction};
use presenting_ui::state::history::HistoryCommand;
use presenting_ui::state::toasts::ToastTone;
use serde_json::{Value, json};
use support::FakeBackend;

fn item_json(id: &str, title: &str) -> Value {
  json!({"id": id, "kind": "song", "title": title, "subtitle": "x", "songSlug": id})
}

fn item(id: &str, title: &str) -> ServiceItem {
  serde_json::from_value(item_json(id, title)).unwrap()
}

fn pl_json(id: &str, name: &str, items: Value) -> Value {
  json!({
    "schemaVersion": 1,
    "id": id,
    "name": name,
    "createdAt": "2026-12-01T00:00:00.000Z",
    "updatedAt": "2026-12-01T00:00:00.000Z",
    "items": items
  })
}

fn pl(id: &str, name: &str, items: Vec<ServiceItem>) -> ServicePlaylist {
  let items_val = serde_json::to_value(items).unwrap();
  serde_json::from_value(pl_json(id, name, items_val)).unwrap()
}

fn sm_json(id: &str, name: &str) -> Value {
  json!({
    "id": id,
    "name": name,
    "itemCount": 0,
    "updatedAt": "2026-12-01T00:00:00.000Z"
  })
}

fn sm(id: &str, name: &str) -> ServicePlaylistSummary {
  serde_json::from_value(sm_json(id, name)).unwrap()
}

fn bad_json(id: &str, name: &str) -> Value {
  json!({
    "id": id,
    "name": name,
    "itemCount": 0,
    "updatedAt": "2026-12-01T00:00:00.000Z",
    "corrupt": true
  })
}

fn push_history(ctl: &mut ControlState, scope: &str) {
  let idx = ctl.history.past.len();
  let action = HistoryAction::SongArrangement {
    slug: "x".to_string(),
    arrangement: None,
  };
  ctl.history.push(HistoryCommand {
    id: format!("cmd-{scope}-{idx}"),
    label: scope.to_string(),
    scope: Some(scope.to_string()),
    undo: action.clone(),
    redo: action,
  });
}

fn scopes(ctl: &ControlState) -> Vec<String> {
  ctl
    .history
    .past
    .iter()
    .filter_map(|cmd| cmd.scope.clone())
    .collect()
}

#[test]
fn control_playlists_load() {
  let mut ctl = ControlState::new();
  ctl.settings.library.reopen_last_on_startup = false;

  let be = FakeBackend::new();
  be.ok(
    "listPlaylists",
    json!({"playlists": [sm_json("pl-a", "A"), sm_json("pl-c", "C")], "corruptCount": 0}),
  );
  ctl.load_playlists(&be);
  assert_eq!(ctl.playlists.len(), 2);
  assert_eq!(be.call_names(), vec!["listPlaylists"]);
  assert!(ctl.toasts.toasts.is_empty());

  let be = FakeBackend::new();
  be.ok(
    "listPlaylists",
    json!({"playlists": [sm_json("pl-a", "A"), bad_json("pl-bad", "Bad"), sm_json("pl-c", "C")], "corruptCount": 1}),
  );
  ctl.load_playlists(&be);
  assert_eq!(ctl.playlists.len(), 3);
  assert!(ctl.active_playlist.is_none());
  assert_eq!(ctl.toasts.toasts.len(), 1);
  assert_eq!(ctl.toasts.toasts[0].tone, ToastTone::Warning);
  assert_eq!(ctl.toasts.toasts[0].title, "1 playlist file(s) flagged");
  assert_eq!(
    ctl.toasts.toasts[0].detail.as_deref(),
    Some("Corrupt playlist files were skipped without blocking service planning.")
  );

  let be = FakeBackend::new();
  be.fail("listPlaylists", "IO_ERROR", "x");
  ctl.load_playlists(&be);
  assert_eq!(ctl.playlists.len(), 3);
  let err_toasts: Vec<_> = ctl
    .toasts
    .toasts
    .iter()
    .filter(|t| t.tone == ToastTone::Error)
    .collect();
  assert_eq!(err_toasts.len(), 1);
  assert_eq!(err_toasts[0].title, "x");
  assert_eq!(err_toasts[0].detail.as_deref(), Some("[IO_ERROR]"));
}

#[test]
fn control_playlists_reopen() {
  let mut ctl = ControlState::new();
  ctl.settings.library.reopen_last_on_startup = true;
  let l3 = json!({
    "playlists": [sm_json("pl-a", "A"), bad_json("pl-bad", "Bad"), sm_json("pl-c", "C")],
    "corruptCount": 1
  });

  // (1)
  ctl.settings.machine.last_playlist_id = Some("pl-c".to_string());
  let be = FakeBackend::new();
  be.ok("listPlaylists", l3.clone());
  be.ok("readPlaylist", pl_json("pl-c", "C", json!([])));
  ctl.load_playlists(&be);
  assert_eq!(be.calls_to("readPlaylist"), vec![json!(["pl-c"])]);
  assert_eq!(ctl.active_playlist.as_ref().unwrap().id, "pl-c");
  assert_eq!(ctl.playlist_save_status, "Saved");
  assert_eq!(
    ctl.settings.machine.last_playlist_id.as_deref(),
    Some("pl-c")
  );

  // (2)
  ctl.active_playlist = None;
  ctl.settings.machine.last_playlist_id = Some("pl-gone".to_string());
  let be = FakeBackend::new();
  be.ok("listPlaylists", l3.clone());
  be.ok("readPlaylist", pl_json("pl-a", "A", json!([])));
  ctl.load_playlists(&be);
  assert_eq!(be.calls_to("readPlaylist"), vec![json!(["pl-a"])]);
  assert_eq!(ctl.active_playlist.as_ref().unwrap().id, "pl-a");
  assert_eq!(
    ctl.settings.machine.last_playlist_id.as_deref(),
    Some("pl-a")
  );

  // (3)
  ctl.active_playlist = None;
  ctl.settings.machine.last_playlist_id = None;
  let be = FakeBackend::new();
  be.ok("listPlaylists", l3.clone());
  be.ok("readPlaylist", pl_json("pl-a", "A", json!([])));
  ctl.load_playlists(&be);
  assert_eq!(be.calls_to("readPlaylist"), vec![json!(["pl-a"])]);

  // (4)
  let be = FakeBackend::new();
  be.ok("listPlaylists", l3);
  ctl.load_playlists(&be);
  assert!(be.calls_to("readPlaylist").is_empty());

  // (5)
  ctl.active_playlist = None;
  let be = FakeBackend::new();
  be.ok(
    "listPlaylists",
    json!({"playlists": [bad_json("pl-bad", "Bad")], "corruptCount": 1}),
  );
  ctl.load_playlists(&be);
  assert_eq!(be.call_names(), vec!["listPlaylists"]);
  assert!(ctl.active_playlist.is_none());
}

#[test]
fn control_playlists_reopen_prefers_the_crash_snapshot() {
  // (crash snapshot's playlist, playlist that opens); last playlist is always `pl-c`.
  let cases = [
    (Some("pl-a"), "pl-a"),
    (Some("pl-gone"), "pl-c"),
    (Some("pl-bad"), "pl-c"),
    (Some(""), "pl-c"),
    (None, "pl-c"),
  ];
  for (crashed, opened) in cases {
    let mut ctl = ControlState::new();
    ctl.settings.library.reopen_last_on_startup = true;
    ctl.settings.machine.last_playlist_id = Some("pl-c".to_string());
    ctl.recovery_snapshot = serde_json::from_value(json!({
      "schemaVersion": 1,
      "savedAt": "2026-12-20T10:00:00.000Z",
      "activePlaylistId": crashed,
      "activeServiceItemId": null,
      "activeDeckKind": null,
      "activeDeckSlug": null,
      "activeSlideIndex": null,
      "outputState": ctl.output.output_state
    }))
    .unwrap();
    let be = FakeBackend::new();
    be.ok(
      "listPlaylists",
      json!({
        "playlists": [bad_json("pl-bad", "Bad"), sm_json("pl-a", "A"), sm_json("pl-c", "C")],
        "corruptCount": 0
      }),
    );
    be.ok("readPlaylist", pl_json(opened, "Any", json!([])));
    ctl.load_playlists(&be);
    assert_eq!(
      be.calls_to("readPlaylist"),
      vec![json!([opened])],
      "crashed: {crashed:?}"
    );
    assert!(ctl.recovery_snapshot.is_some());
  }
}

#[test]
fn control_playlists_open() {
  let mut ctl = ControlState::new();
  push_history(&mut ctl, "playlist");
  push_history(&mut ctl, "song");
  ctl.active_playlist = Some(pl("pl-old", "Old", vec![]));
  ctl.active_service_item_id = Some("z".to_string());
  ctl.playlist_save_status = "Autosaved".to_string();

  // (1)
  let be = FakeBackend::new();
  be.ok(
    "readPlaylist",
    pl_json("pl-new", "New", json!([item_json("a", "A")])),
  );
  ctl.open_playlist(&be, "pl-new");
  assert_eq!(be.call_names(), vec!["readPlaylist", "saveMachineSettings"]);
  assert_eq!(be.calls_to("readPlaylist"), vec![json!(["pl-new"])]);
  assert_eq!(ctl.active_playlist.as_ref().unwrap().id, "pl-new");
  assert!(ctl.active_service_item_id.is_none());
  assert_eq!(ctl.playlist_save_status, "Saved");
  assert_eq!(ctl.status_message, "Ready");
  assert_eq!(
    ctl.settings.machine.last_playlist_id.as_deref(),
    Some("pl-new")
  );
  assert_eq!(scopes(&ctl), vec!["song"]);

  // (2)
  push_history(&mut ctl, "playlist");
  ctl.active_service_item_id = Some("a".to_string());
  let be = FakeBackend::new();
  be.ok(
    "readPlaylist",
    pl_json("pl-new", "New", json!([item_json("a", "A")])),
  );
  ctl.open_playlist(&be, "pl-new");
  assert!(ctl.active_service_item_id.is_none());
  assert_eq!(scopes(&ctl), vec!["song", "playlist"]);

  // (3)
  let be = FakeBackend::new();
  be.fail("readPlaylist", "NOT_FOUND", "missing");
  ctl.open_playlist(&be, "pl-zz");
  assert_eq!(ctl.active_playlist.as_ref().unwrap().id, "pl-new");
  assert_eq!(ctl.toasts.toasts.len(), 1);
  assert_eq!(ctl.toasts.toasts[0].tone, ToastTone::Error);
  assert_eq!(ctl.toasts.toasts[0].title, "missing");
  assert_eq!(ctl.toasts.toasts[0].detail.as_deref(), Some("[NOT_FOUND]"));
  assert_eq!(scopes(&ctl), vec!["song", "playlist"]);
}

#[test]
fn control_playlists_create() {
  let mut ctl = ControlState::new();
  push_history(&mut ctl, "playlist");
  push_history(&mut ctl, "song");

  // (1)
  let be = FakeBackend::new();
  be.ok(
    "createPlaylist",
    pl_json("pl-n", "Sunday Service", json!([item_json("a", "A")])),
  );
  be.ok(
    "listPlaylists",
    json!({"playlists": [sm_json("pl-n", "Sunday Service"), sm_json("pl-x", "X")], "corruptCount": 2}),
  );
  let created = ctl.create_playlist(&be, "Sunday Service", &[item("a", "A")]);
  assert_eq!(created.as_ref().map(|p| p.id.as_str()), Some("pl-n"));
  assert_eq!(
    be.call_names(),
    vec!["createPlaylist", "saveMachineSettings", "listPlaylists"]
  );
  assert_eq!(
    be.calls_to("createPlaylist"),
    vec![json!(["Sunday Service", [item_json("a", "A")]])]
  );
  assert_eq!(ctl.active_playlist.as_ref().unwrap().id, "pl-n");
  assert!(ctl.active_service_item_id.is_none());
  assert_eq!(ctl.playlist_save_status, "Saved");
  assert_eq!(ctl.status_message, "Created service: Sunday Service");
  assert_eq!(
    ctl.settings.machine.last_playlist_id.as_deref(),
    Some("pl-n")
  );
  assert_eq!(
    ctl
      .playlists
      .iter()
      .map(|p| p.id.as_str())
      .collect::<Vec<_>>(),
    vec!["pl-n", "pl-x"]
  );
  assert_eq!(scopes(&ctl), vec!["song"]);
  assert!(ctl.toasts.toasts.is_empty());

  // (2)
  let be = FakeBackend::new();
  be.ok("createPlaylist", pl_json("pl-e", "Empty", json!([])));
  ctl.create_playlist(&be, "Empty", &[]);
  assert_eq!(be.calls_to("createPlaylist"), vec![json!(["Empty", []])]);

  // (3)
  let be = FakeBackend::new();
  be.ok("createPlaylist", pl_json("pl-y", "Y", json!([])));
  be.fail("listPlaylists", "IO_ERROR", "x");
  ctl.playlists = vec![sm("keep", "Keep")];
  ctl.create_playlist(&be, "Y", &[]);
  assert_eq!(
    ctl
      .playlists
      .iter()
      .map(|p| p.id.as_str())
      .collect::<Vec<_>>(),
    vec!["keep"]
  );
  assert!(ctl.toasts.toasts.is_empty());

  // (4)
  let be = FakeBackend::new();
  be.fail("createPlaylist", "INVALID_INPUT", "Name required");
  ctl.active_playlist = Some(pl("pl-keep", "Keep", vec![]));
  ctl.status_message = "S".to_string();
  ctl.history.clear();
  push_history(&mut ctl, "song");
  push_history(&mut ctl, "playlist");
  let created = ctl.create_playlist(&be, "", &[]);
  assert!(created.is_none());
  assert_eq!(ctl.active_playlist.as_ref().unwrap().id, "pl-keep");
  assert_eq!(ctl.status_message, "S");
  assert_eq!(ctl.toasts.toasts.len(), 1);
  assert_eq!(ctl.toasts.toasts[0].tone, ToastTone::Error);
  assert_eq!(ctl.toasts.toasts[0].title, "Name required");
  assert_eq!(
    ctl.toasts.toasts[0].detail.as_deref(),
    Some("[INVALID_INPUT]")
  );
  assert_eq!(scopes(&ctl), vec!["song", "playlist"]);
}

#[test]
fn control_playlists_rename() {
  let mut ctl = ControlState::new();
  ctl.now_ms = 1_000_000;
  ctl.settings.library.autosave_interval_ms = 1500;

  let be = FakeBackend::new();
  ctl.rename_playlist(&be, "X");
  assert!(be.calls().is_empty());

  ctl.active_playlist = Some(pl("pl-a", "Sunday", vec![item("a", "A")]));
  ctl.playlists = vec![sm("pl-a", "Sunday")];
  ctl.active_service_item_id = Some("a".to_string());

  let be = FakeBackend::new();
  ctl.rename_playlist(&be, "   ");
  ctl.rename_playlist(&be, " Sunday ");
  assert!(be.calls().is_empty());
  assert!(ctl.history.past.is_empty());

  let be = FakeBackend::new();
  be.ok(
    "savePlaylist",
    pl_json("pl-a", "Evening", json!([item_json("a", "A")])),
  );
  ctl.rename_playlist(&be, "  Evening  ");
  assert_eq!(be.call_names(), vec!["savePlaylist"]);
  assert_eq!(be.calls_to("savePlaylist")[0][0]["name"], "Evening");
  assert_eq!(ctl.status_message, "Renamed service: Evening");
  assert_eq!(ctl.playlist_save_status, "Autosaved");
  assert_eq!(ctl.active_playlist.as_ref().unwrap().name, "Evening");
  assert_eq!(ctl.active_service_item_id.as_deref(), Some("a"));
  assert_eq!(ctl.history.past.len(), 1);
  assert_eq!(ctl.history.past[0].label, "Rename Service to \"Evening\"");
  assert_eq!(ctl.history.past[0].scope.as_deref(), Some("playlist"));
  let summaries: Vec<_> = ctl
    .playlists
    .iter()
    .map(|s| (s.id.as_str(), s.name.as_str(), s.item_count))
    .collect();
  assert_eq!(summaries, vec![("pl-a", "Evening", 1)]);
}

#[test]
fn control_playlists_delete() {
  let mut ctl = ControlState::new();
  ctl.active_playlist = Some(pl("pl-a", "A", vec![]));
  ctl.active_service_item_id = Some("q".to_string());
  ctl.playlists = vec![sm("pl-a", "A"), sm("pl-b", "B")];
  push_history(&mut ctl, "playlist");
  push_history(&mut ctl, "song");

  // (1)
  let be = FakeBackend::new();
  be.ok("deletePlaylist", Value::Null);
  be.ok(
    "listPlaylists",
    json!({"playlists": [bad_json("pl-bad", "Bad"), sm_json("pl-b", "B")], "corruptCount": 1}),
  );
  be.ok("readPlaylist", pl_json("pl-b", "B", json!([])));
  ctl.delete_playlist(&be, "pl-a");
  assert_eq!(
    be.call_names(),
    vec![
      "deletePlaylist",
      "listPlaylists",
      "readPlaylist",
      "saveMachineSettings"
    ]
  );
  assert_eq!(be.calls_to("deletePlaylist"), vec![json!(["pl-a"])]);
  assert_eq!(be.calls_to("readPlaylist"), vec![json!(["pl-b"])]);
  assert_eq!(ctl.active_playlist.as_ref().unwrap().id, "pl-b");
  assert!(ctl.active_service_item_id.is_none());
  assert_eq!(
    ctl.settings.machine.last_playlist_id.as_deref(),
    Some("pl-b")
  );
  assert_eq!(
    ctl
      .playlists
      .iter()
      .map(|p| p.id.as_str())
      .collect::<Vec<_>>(),
    vec!["pl-bad", "pl-b"]
  );
  assert_eq!(scopes(&ctl), vec!["song"]);

  // (2)
  push_history(&mut ctl, "playlist");
  let be = FakeBackend::new();
  be.ok("deletePlaylist", Value::Null);
  be.ok(
    "listPlaylists",
    json!({"playlists": [bad_json("pl-bad", "Bad"), sm_json("pl-b", "B")], "corruptCount": 1}),
  );
  be.ok("readPlaylist", pl_json("pl-b", "B", json!([])));
  ctl.delete_playlist(&be, "pl-zzz");
  assert_eq!(be.call_names(), vec!["deletePlaylist", "listPlaylists"]);
  assert_eq!(ctl.active_playlist.as_ref().unwrap().id, "pl-b");
  assert_eq!(scopes(&ctl), vec!["song", "playlist"]);

  // (3)
  let be = FakeBackend::new();
  be.ok("deletePlaylist", Value::Null);
  be.ok(
    "listPlaylists",
    json!({"playlists": [bad_json("pl-bad", "Bad")], "corruptCount": 1}),
  );
  ctl.settings.machine.last_playlist_id = Some("pl-b".to_string());
  ctl.delete_playlist(&be, "pl-b");
  assert_eq!(
    be.call_names(),
    vec!["deletePlaylist", "listPlaylists", "saveMachineSettings"]
  );
  assert!(ctl.active_playlist.is_none());
  assert!(ctl.active_service_item_id.is_none());
  assert!(ctl.settings.machine.last_playlist_id.is_none());
  assert_eq!(
    ctl
      .playlists
      .iter()
      .map(|p| p.id.as_str())
      .collect::<Vec<_>>(),
    vec!["pl-bad"]
  );

  // (4)
  ctl.active_playlist = Some(pl("pl-a", "A", vec![]));
  ctl.playlists = vec![sm("pl-a", "A")];
  ctl.settings.machine.last_playlist_id = Some("pl-a".to_string());
  let be = FakeBackend::new();
  be.ok("deletePlaylist", Value::Null);
  be.fail("listPlaylists", "IO_ERROR", "x");
  ctl.delete_playlist(&be, "pl-a");
  assert!(ctl.active_playlist.is_none());
  assert!(ctl.playlists.is_empty());
  assert!(ctl.settings.machine.last_playlist_id.is_none());
  assert!(ctl.toasts.toasts.is_empty());

  // (5)
  ctl.active_playlist = Some(pl("pl-a", "A", vec![]));
  ctl.playlists = vec![sm("pl-a", "A")];
  let be = FakeBackend::new();
  be.fail("deletePlaylist", "IO_ERROR", "denied");
  ctl.delete_playlist(&be, "pl-a");
  assert_eq!(be.call_names(), vec!["deletePlaylist", "logError"]);
  assert_eq!(ctl.active_playlist.as_ref().unwrap().id, "pl-a");
  assert_eq!(ctl.playlists.len(), 1);
  let err_toasts: Vec<_> = ctl
    .toasts
    .toasts
    .iter()
    .filter(|t| t.tone == ToastTone::Error)
    .collect();
  assert_eq!(err_toasts.len(), 1);
  assert_eq!(err_toasts[0].title, "denied");
  assert_eq!(err_toasts[0].detail.as_deref(), Some("[IO_ERROR]"));
}
