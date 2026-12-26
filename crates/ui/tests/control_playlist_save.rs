#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use presenting_core::service::{ServicePlaylist, ServicePlaylistSummary};
use presenting_ui::state::control::{
  ControlState, HistoryAction, PlaylistMutationOptions, sync_playlist_summary_in_list,
};
use presenting_ui::state::toasts::ToastTone;
use serde_json::{Value, json};
use support::FakeBackend;

fn item_json(id: &str, title: &str) -> Value {
  json!({"id": id, "kind": "song", "title": title, "subtitle": "x", "songSlug": id})
}

fn pl() -> ServicePlaylist {
  serde_json::from_value(json!({
    "schemaVersion": 1,
    "id": "pl1",
    "name": "Sunday",
    "createdAt": "2026-12-01T00:00:00.000Z",
    "updatedAt": "2026-12-01T00:00:00.000Z",
    "items": [item_json("a", "A"), item_json("b", "B")]
  }))
  .unwrap()
}

fn sum() -> ServicePlaylistSummary {
  serde_json::from_value(json!({
    "id": "pl1",
    "name": "Sunday",
    "itemCount": 2,
    "updatedAt": "2026-12-01T00:00:00.000Z"
  }))
  .unwrap()
}

fn other() -> ServicePlaylistSummary {
  serde_json::from_value(json!({
    "id": "pl9",
    "name": "Other",
    "itemCount": 0,
    "updatedAt": "z"
  }))
  .unwrap()
}

fn r1() -> ServicePlaylist {
  let mut p = pl();
  p.name = "Evening".to_string();
  p.updated_at = "2026-12-20T10:00:00.000Z".to_string();
  p
}

fn r2() -> ServicePlaylist {
  let mut p = pl();
  p.name = "Late".to_string();
  p.updated_at = "2026-12-20T11:00:00.000Z".to_string();
  p
}

fn setup() -> ControlState {
  let mut ctl = ControlState::new();
  ctl.now_ms = 1_000_000;
  ctl.settings.library.autosave_interval_ms = 1500;
  ctl.active_playlist = Some(pl());
  ctl.playlists = vec![sum(), other()];
  ctl.active_service_item_id = Some("a".to_string());
  ctl
}

fn rename(ctl: &mut ControlState, be: &FakeBackend, name: &str) {
  let before = ctl.active_playlist.clone().unwrap();
  let mut after = before.clone();
  after.name = name.to_string();
  let opts = PlaylistMutationOptions {
    status_message: Some(format!("Renamed service: {name}")),
    ..PlaylistMutationOptions::default()
  };
  ctl.apply_playlist_mutation(
    be,
    &format!("Rename Service to \"{name}\""),
    &before,
    after,
    opts,
  );
}

fn summary_tuples(list: &[ServicePlaylistSummary]) -> Vec<(&str, &str, u32, &str)> {
  list
    .iter()
    .map(|s| {
      (
        s.id.as_str(),
        s.name.as_str(),
        s.item_count,
        s.updated_at.as_str(),
      )
    })
    .collect()
}

#[test]
fn control_playlist_save_leading() {
  let mut ctl = setup();
  let be = FakeBackend::new();
  be.ok("savePlaylist", serde_json::to_value(r1()).unwrap());

  rename(&mut ctl, &be, "Evening");

  let calls = be.calls_to("savePlaylist");
  assert_eq!(calls.len(), 1);
  assert_eq!(calls[0][0]["name"], "Evening");
  assert_eq!(calls[0][0]["updatedAt"], "1970-01-01T00:16:40.000Z");
  assert_eq!(ctl.playlist_save_status, "Autosaved");
  assert_eq!(ctl.status_message, "Renamed service: Evening");
  let active = ctl.active_playlist.as_ref().unwrap();
  assert_eq!(active.updated_at, "2026-12-20T10:00:00.000Z");
  assert_eq!(active.name, "Evening");
  assert_eq!(ctl.active_service_item_id.as_deref(), Some("a"));
  assert_eq!(
    summary_tuples(&ctl.playlists),
    vec![
      ("pl1", "Evening", 2, "2026-12-20T10:00:00.000Z"),
      ("pl9", "Other", 0, "z"),
    ]
  );
  assert_eq!(ctl.history.past.len(), 1);
  let entry = &ctl.history.past[0];
  assert_eq!(entry.label, "Rename Service to \"Evening\"");
  assert_eq!(entry.scope.as_deref(), Some("playlist"));
  assert!(entry.id.starts_with("playlist-pl1-1000000-"));
  assert_eq!(
    entry.undo,
    HistoryAction::Playlist {
      playlist: pl(),
      item_id: Some("a".to_string()),
      status_message: "Undo: Rename Service to \"Evening\"".to_string(),
    }
  );
  match &entry.redo {
    HistoryAction::Playlist {
      playlist,
      item_id,
      status_message,
    } => {
      assert_eq!(playlist.name, "Evening");
      assert_eq!(playlist.updated_at, "1970-01-01T00:16:40.000Z");
      assert_eq!(item_id.as_deref(), Some("a"));
      assert_eq!(status_message, "Redo: Rename Service to \"Evening\"");
    }
    other => panic!("expected HistoryAction::Playlist, got {other:?}"),
  }
  assert_eq!(ctl.playlist_runtime.timer_due_at_ms, None);
}

#[test]
fn control_playlist_save_trailing() {
  let mut ctl = setup();
  let be = FakeBackend::new();
  be.ok("savePlaylist", serde_json::to_value(r1()).unwrap());
  be.ok("savePlaylist", serde_json::to_value(r2()).unwrap());

  rename(&mut ctl, &be, "Evening");

  ctl.now_ms = 1_000_500;
  rename(&mut ctl, &be, "Night");
  assert_eq!(be.calls_to("savePlaylist").len(), 1);
  assert_eq!(ctl.playlist_save_status, "Saving\u{2026}");
  assert_eq!(ctl.playlist_runtime.timer_due_at_ms, Some(1_001_500));
  let active = ctl.active_playlist.as_ref().unwrap();
  assert_eq!(active.name, "Night");
  assert_eq!(active.updated_at, "1970-01-01T00:16:40.500Z");

  ctl.now_ms = 1_000_600;
  rename(&mut ctl, &be, "Late");
  assert_eq!(be.calls_to("savePlaylist").len(), 1);
  assert_eq!(ctl.playlist_runtime.timer_due_at_ms, Some(1_001_500));

  ctl.now_ms = 1_001_499;
  ctl.tick_playlist_autosave(&be);
  assert_eq!(be.calls_to("savePlaylist").len(), 1);

  ctl.now_ms = 1_001_500;
  ctl.tick_playlist_autosave(&be);
  let calls = be.calls_to("savePlaylist");
  assert_eq!(calls.len(), 2);
  assert_eq!(calls[1][0]["name"], "Late");
  assert_eq!(calls[1][0]["updatedAt"], "1970-01-01T00:16:40.600Z");
  assert_eq!(ctl.playlist_save_status, "Autosaved");
  assert_eq!(
    ctl.active_playlist.as_ref().unwrap().updated_at,
    "2026-12-20T11:00:00.000Z"
  );
  assert_eq!(ctl.playlist_runtime.timer_due_at_ms, None);
  assert_eq!(
    summary_tuples(&ctl.playlists)[0],
    ("pl1", "Late", 2, "2026-12-20T11:00:00.000Z")
  );

  ctl.tick_playlist_autosave(&be);
  assert_eq!(be.calls_to("savePlaylist").len(), 2);
}

#[test]
fn control_playlist_save_flush() {
  let mut ctl = setup();
  let be = FakeBackend::new();
  be.ok("savePlaylist", serde_json::to_value(r1()).unwrap());
  be.ok("savePlaylist", serde_json::to_value(r2()).unwrap());

  rename(&mut ctl, &be, "Evening");

  ctl.now_ms = 1_000_100;
  rename(&mut ctl, &be, "Late");
  assert_eq!(ctl.playlist_save_status, "Saving\u{2026}");
  assert_eq!(be.calls_to("savePlaylist").len(), 1);

  ctl.flush_pending_autosave(&be);
  let calls = be.calls_to("savePlaylist");
  assert_eq!(calls.len(), 2);
  assert_eq!(calls[1][0]["name"], "Late");
  assert_eq!(calls[1][0]["updatedAt"], "1970-01-01T00:16:40.100Z");
  assert_eq!(ctl.playlist_save_status, "Autosaved");
  assert_eq!(
    ctl.active_playlist.as_ref().unwrap().updated_at,
    "2026-12-20T11:00:00.000Z"
  );
  assert_eq!(ctl.playlist_runtime.timer_due_at_ms, None);

  ctl.flush_pending_autosave(&be);
  assert_eq!(be.calls_to("savePlaylist").len(), 2);
}

#[test]
fn control_playlist_save_fail() {
  let mut ctl = setup();
  let be = FakeBackend::new();
  be.fail("savePlaylist", "IO_ERROR", "disk full");

  rename(&mut ctl, &be, "Broken");

  assert_eq!(ctl.playlist_save_status, "Save failed");
  assert_eq!(ctl.active_playlist.as_ref().unwrap().name, "Broken");
  assert_eq!(ctl.toasts.toasts.len(), 1);
  assert_eq!(ctl.toasts.toasts[0].tone, ToastTone::Error);
  assert_eq!(ctl.toasts.toasts[0].title, "disk full");
  assert_eq!(ctl.toasts.toasts[0].detail.as_deref(), Some("[IO_ERROR]"));
}

#[test]
fn control_playlist_save_other_active() {
  let mut ctl = setup();
  let be = FakeBackend::new();
  let mut r_pend = r2();
  r_pend.name = "Pend".to_string();
  r_pend.updated_at = "2026-12-20T12:00:00.000Z".to_string();
  be.ok("savePlaylist", serde_json::to_value(r1()).unwrap());
  be.ok("savePlaylist", serde_json::to_value(r_pend).unwrap());

  rename(&mut ctl, &be, "Evening");

  ctl.now_ms = 1_000_100;
  rename(&mut ctl, &be, "Pend");

  let mut pl2 = pl();
  pl2.id = "pl2".to_string();
  pl2.name = "Two".to_string();
  ctl.active_playlist = Some(pl2);

  ctl.flush_pending_autosave(&be);

  assert_eq!(ctl.playlist_save_status, "Saving\u{2026}");
  let active = ctl.active_playlist.as_ref().unwrap();
  assert_eq!(active.id, "pl2");
  assert_eq!(active.updated_at, "2026-12-01T00:00:00.000Z");
  assert_eq!(
    summary_tuples(&ctl.playlists),
    vec![
      ("pl1", "Pend", 2, "2026-12-20T12:00:00.000Z"),
      ("pl9", "Other", 0, "z"),
    ]
  );
}

#[test]
fn control_playlist_save_summary() {
  let mut pl3 = pl();
  pl3.id = "pl3".to_string();
  pl3.name = "Three2".to_string();
  pl3.updated_at = "2026-12-20T13:00:00.000Z".to_string();
  let out = sync_playlist_summary_in_list(&[sum()], &pl3);
  assert_eq!(
    summary_tuples(&out),
    vec![
      ("pl3", "Three2", 2, "2026-12-20T13:00:00.000Z"),
      ("pl1", "Sunday", 2, "2026-12-01T00:00:00.000Z"),
    ]
  );
}

#[test]
fn control_playlist_save_ids() {
  let mut ctl = setup();
  ctl.now_ms = 1_000_000;
  assert_eq!(ctl.new_service_item_id(), "svc-42400001");
  assert_eq!(ctl.new_service_item_id(), "svc-42400002");
  assert_eq!(ctl.new_service_item_id(), "svc-42400003");
  ctl.now_ms = 1_000_001;
  assert_eq!(ctl.new_service_item_id(), "svc-42410004");
}
