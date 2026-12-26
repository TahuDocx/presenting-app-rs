#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use presenting_core::content::{Song, SongSummary};
use presenting_core::library_types::SaveSongInput;
use presenting_core::service::{ServicePlaylist, ServicePlaylistSummary};
use presenting_ui::state::control::{ControlState, PlaylistMutationOptions};
use serde_json::{Value, json};
use support::FakeBackend;

const GRACE_LYRICS: &str = "Title: Grace\n[Verse 1]\nAmazing grace";
const SAVED_LYRICS: &str = "Title: Grace 2\n[Verse 1]\nNew line\n[Chorus]\nC";

fn item(id: &str, title: &str) -> Value {
  json!({
    "id": id,
    "kind": "song",
    "title": title,
    "subtitle": "x",
    "songSlug": id
  })
}

fn pl_json() -> Value {
  json!({
    "schemaVersion": 1,
    "id": "pl1",
    "name": "Sunday",
    "createdAt": "2026-12-01T00:00:00.000Z",
    "updatedAt": "2026-12-01T00:00:00.000Z",
    "items": [item("a", "A"), item("b", "B")]
  })
}

fn sum_json() -> Value {
  json!({
    "id": "pl1",
    "name": "Sunday",
    "itemCount": 2,
    "updatedAt": "2026-12-01T00:00:00.000Z"
  })
}

fn r1_json() -> Value {
  let mut r1 = pl_json();
  r1["name"] = json!("Evening");
  r1["updatedAt"] = json!("2026-12-20T10:00:00.000Z");
  r1
}

fn grace_json() -> Value {
  json!({
    "schemaVersion": 1,
    "slug": "grace",
    "title": "Grace",
    "author": "John Newton",
    "tags": ["Hymn"],
    "collections": ["Sunday"],
    "arrangement": ["Verse 1"],
    "maxLinesPerSlide": 2,
    "lyricsRaw": "Title: Grace\n[Verse 1]\nAmazing grace",
    "sections": [
      {
        "id": "sec-1-verse-1",
        "label": "Verse 1",
        "type": "verse",
        "slides": [{"id": "a", "lines": ["Amazing grace"]}]
      }
    ]
  })
}

fn saved_json() -> Value {
  json!({
    "schemaVersion": 1,
    "slug": "grace",
    "title": "Grace 2",
    "author": "John Newton",
    "tags": ["Hymn"],
    "collections": ["Sunday"],
    "arrangement": ["Verse 1"],
    "maxLinesPerSlide": 2,
    "lyricsRaw": "Title: Grace 2\n[Verse 1]\nNew line\n[Chorus]\nC",
    "sections": [
      {
        "id": "sec-1-verse-1",
        "label": "Verse 1",
        "type": "verse",
        "slides": [{"id": "a", "lines": ["New line"]}]
      },
      {
        "id": "sec-2-chorus",
        "label": "Chorus",
        "type": "chorus",
        "slides": [{"id": "b", "lines": ["C"]}]
      }
    ]
  })
}

fn state_with_grace() -> (ControlState, Song) {
  let mut s = ControlState::new();
  let grace: Song = serde_json::from_value(grace_json()).unwrap();
  s.active_song_slug = Some("grace".to_string());
  s.active_song = Some(grace.clone());
  s.songs = vec![SongSummary {
    slug: "grace".to_string(),
    title: "Grace".to_string(),
    author: Some("John Newton".to_string()),
    key: None,
    ccli: None,
    tags: vec!["Hymn".to_string()],
    collections: vec!["Sunday".to_string()],
    slide_count: 1,
    last_presented_at: None,
    corrupt: None,
    error_message: None,
  }];
  (s, grace)
}

fn labels(ctl: &ControlState) -> (Vec<&str>, Vec<&str>) {
  (
    ctl.history.past.iter().map(|c| c.label.as_str()).collect(),
    ctl
      .history
      .future
      .iter()
      .map(|c| c.label.as_str())
      .collect(),
  )
}

#[test]
fn control_dispatch_history_empty() {
  let mut ctl = ControlState::new();
  let be = FakeBackend::new();
  assert!(!ctl.undo(&be));
  assert!(!ctl.redo(&be));
  assert!(be.call_names().is_empty());
}

#[test]
fn control_dispatch_history_playlist() {
  let mut ctl = ControlState::new();
  let pl: ServicePlaylist = serde_json::from_value(pl_json()).unwrap();
  let sum: ServicePlaylistSummary = serde_json::from_value(sum_json()).unwrap();
  let other: ServicePlaylistSummary =
    serde_json::from_value(json!({"id":"pl9","name":"Other","itemCount":0,"updatedAt":"z"}))
      .unwrap();
  ctl.active_playlist = Some(pl.clone());
  ctl.playlists = vec![sum, other];
  ctl.active_service_item_id = Some("a".to_string());
  ctl.now_ms = 1_000_000;

  let be = FakeBackend::new();
  be.ok("savePlaylist", r1_json());

  let before = pl.clone();
  let mut after = pl;
  after.name = "Evening".to_string();
  let opts = PlaylistMutationOptions {
    status_message: Some("Renamed service: Evening".into()),
    ..PlaylistMutationOptions::default()
  };
  ctl.apply_playlist_mutation(&be, "Rename Service to \"Evening\"", &before, after, opts);

  ctl.now_ms = 1_000_100;
  assert!(ctl.undo(&be));
  assert_eq!(
    labels(&ctl),
    (vec![], vec!["Rename Service to \"Evening\""])
  );
  assert_eq!(ctl.status_message, "Undo: Rename Service to \"Evening\"");
  assert_eq!(ctl.active_playlist.as_ref().unwrap().name, "Sunday");
  assert_eq!(
    ctl.active_playlist.as_ref().unwrap().updated_at,
    "2026-12-01T00:00:00.000Z"
  );
  assert_eq!(ctl.active_service_item_id.as_deref(), Some("a"));

  assert!(!ctl.undo(&be));
  assert_eq!(
    labels(&ctl),
    (vec![], vec!["Rename Service to \"Evening\""])
  );

  assert!(ctl.redo(&be));
  assert_eq!(
    labels(&ctl),
    (vec!["Rename Service to \"Evening\""], vec![])
  );
  assert_eq!(ctl.status_message, "Redo: Rename Service to \"Evening\"");
  assert_eq!(ctl.active_playlist.as_ref().unwrap().name, "Evening");
  assert_eq!(ctl.active_service_item_id.as_deref(), Some("a"));

  assert!(!ctl.redo(&be));
  assert_eq!(be.calls_to("savePlaylist").len(), 1);
}

#[test]
fn control_dispatch_history_arrangement() {
  let (mut ctl, _) = state_with_grace();
  let mut g2 = grace_json();
  g2["arrangement"] = json!(["Verse 1", "Verse 1"]);
  let mut g0 = grace_json();
  g0.as_object_mut().unwrap().remove("arrangement");

  let be = FakeBackend::new();
  be.ok("setSongArrangement", g2.clone());
  be.ok("setSongArrangement", g0);
  be.ok("setSongArrangement", g2);

  assert!(ctl.set_song_arrangement(
    &be,
    "grace",
    Some(&["Verse 1".to_string(), "Verse 1".to_string()])
  ));
  assert_eq!(labels(&ctl), (vec!["Change Arrangement"], vec![]));
  assert_eq!(ctl.status_message, "Updated arrangement (2 sections)");

  assert!(ctl.undo(&be));
  assert_eq!(labels(&ctl), (vec![], vec!["Change Arrangement"]));
  assert_eq!(
    ctl.status_message,
    "Reset song arrangement to default order"
  );
  assert_eq!(ctl.active_song.as_ref().unwrap().arrangement, None);

  assert!(ctl.redo(&be));
  assert_eq!(labels(&ctl), (vec!["Change Arrangement"], vec![]));
  assert_eq!(ctl.status_message, "Updated arrangement (2 sections)");

  assert_eq!(
    be.calls_to("setSongArrangement"),
    vec![
      json!(["grace", ["Verse 1", "Verse 1"]]),
      json!(["grace", ["Verse 1"]]),
      json!(["grace", ["Verse 1", "Verse 1"]])
    ]
  );
}

#[test]
fn control_dispatch_history_quick_edit() {
  let (mut ctl, _) = state_with_grace();
  let be = FakeBackend::new();
  be.ok("saveSong", saved_json());
  be.ok("saveSong", grace_json());
  be.ok("saveSong", saved_json());

  assert!(ctl.save_quick_edit_lyrics(&be, "grace", SAVED_LYRICS));
  assert_eq!(labels(&ctl), (vec!["Quick Edit Grace 2"], vec![]));
  assert_eq!(ctl.status_message, "Saved lyrics: Grace 2");

  assert!(ctl.undo(&be));
  assert_eq!(labels(&ctl), (vec![], vec!["Quick Edit Grace 2"]));
  assert_eq!(ctl.status_message, "Saved lyrics: Grace");
  assert_eq!(ctl.active_song.as_ref().unwrap().title, "Grace");

  assert!(ctl.redo(&be));
  assert_eq!(labels(&ctl), (vec!["Quick Edit Grace 2"], vec![]));
  assert_eq!(ctl.status_message, "Saved lyrics: Grace 2");
  assert_eq!(ctl.active_song.as_ref().unwrap().title, "Grace 2");

  let calls = be.calls_to("saveSong");
  let parsed: Vec<(String, String)> = calls
    .iter()
    .map(|c| {
      let input: SaveSongInput = serde_json::from_value(c[0].clone()).unwrap();
      (input.meta.title, input.lyrics_raw)
    })
    .collect();
  assert_eq!(
    parsed,
    vec![
      ("Grace 2".to_string(), SAVED_LYRICS.to_string()),
      ("Grace".to_string(), GRACE_LYRICS.to_string()),
      ("Grace 2".to_string(), SAVED_LYRICS.to_string())
    ]
  );
}

#[test]
fn control_dispatch_history_failed_apply() {
  let (mut ctl, _) = state_with_grace();
  let be = FakeBackend::new();
  be.ok("saveSong", saved_json());
  assert!(ctl.save_quick_edit_lyrics(&be, "grace", SAVED_LYRICS));

  let be2 = FakeBackend::new();
  be2.fail("saveSong", "IO_ERROR", "Disk full");
  assert!(ctl.undo(&be2));
  assert_eq!(labels(&ctl), (vec![], vec!["Quick Edit Grace 2"]));
  assert_eq!(ctl.status_message, "Saved lyrics: Grace 2");
  assert_eq!(ctl.active_song.as_ref().unwrap().title, "Grace 2");
  assert_eq!(ctl.toasts.toasts.len(), 1);
  assert_eq!(format!("{:?}", ctl.toasts.toasts[0].tone), "Error");
  assert_eq!(ctl.toasts.toasts[0].title, "Disk full");
  assert_eq!(ctl.toasts.toasts[0].detail.as_deref(), Some("[IO_ERROR]"));
}
