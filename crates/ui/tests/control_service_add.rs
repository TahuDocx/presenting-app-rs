#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use presenting_core::content::{PresentationSummary, SongSummary};
use presenting_core::media::MediaItem;
use presenting_core::service::{ServiceItem, ServicePlaylist};
use presenting_ui::state::control::ControlState;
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

fn setup_backend() -> FakeBackend {
  let be = FakeBackend::new();
  be.ok("savePlaylist", pl_json("pl-a", "A", json!([])));
  be.ok(
    "createPlaylist",
    pl_json("pl-n", "Sunday Service", json!([])),
  );
  be.ok("listPlaylists", json!({"playlists": [], "corruptCount": 0}));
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
  let playlist: ServicePlaylist = serde_json::from_value(pl_json(
    "pl-a",
    "A",
    json!([base_item("a", "A"), base_item("b", "B")]),
  ))
  .unwrap();
  ctl.active_playlist = Some(playlist);
  ctl.active_service_item_id = Some("a".to_string());
  ctl
}

fn titles(ctl: &ControlState) -> Vec<String> {
  ctl
    .active_playlist
    .as_ref()
    .unwrap()
    .items
    .iter()
    .map(|item| item.title.clone())
    .collect()
}

fn items_json(ctl: &ControlState) -> Vec<Value> {
  ctl
    .active_playlist
    .as_ref()
    .unwrap()
    .items
    .iter()
    .map(|item| serde_json::to_value(item).unwrap())
    .collect()
}

fn song_summary(slug: &str, title: &str, key: Option<&str>, slide_count: u32) -> SongSummary {
  SongSummary {
    slug: slug.to_string(),
    title: title.to_string(),
    key: key.map(ToString::to_string),
    slide_count,
    ..SongSummary::default()
  }
}

fn media_item(
  id: &str,
  name: &str,
  kind: &str,
  media_url: &str,
  duration_sec: Option<f64>,
) -> MediaItem {
  let mut val = json!({
    "id": id,
    "name": name,
    "filePath": "C:/m/photo.png",
    "kind": kind,
    "collections": [],
    "sizeBytes": 1,
    "codecStatus": "native",
    "addedAt": "",
    "mediaUrl": media_url,
    "isOutsideMediaFolder": false,
    "missingOnDisk": false
  });
  if let Some(duration) = duration_sec {
    val["durationSec"] = json!(duration);
  }
  serde_json::from_value(val).unwrap()
}

#[test]
fn control_service_add_song() {
  // (1) no playlist
  let mut ctl = fresh_state();
  let be = setup_backend();
  let grace = song_summary("grace", "Grace", Some("G"), 5);
  ctl.add_song_to_service(&be, &grace, None);
  assert_eq!(
    be.call_names(),
    vec!["createPlaylist", "saveMachineSettings", "listPlaylists"]
  );
  assert_eq!(
    be.calls_to("createPlaylist"),
    vec![json!([
      "Sunday Service",
      [{
        "id": "svc-42400001",
        "kind": "song",
        "title": "Grace",
        "subtitle": "Key G \u{b7} 5 slides",
        "songSlug": "grace"
      }]
    ])]
  );
  assert_eq!(ctl.status_message, "Created service: Sunday Service");

  // (2) base: add Grace at Some(1)
  let mut ctl = base_state();
  let be = setup_backend();
  ctl.add_song_to_service(&be, &grace, Some(1));
  assert_eq!(titles(&ctl), vec!["A", "Grace", "B"]);
  assert_eq!(
    items_json(&ctl)[1],
    json!({
      "id": "svc-42400001",
      "kind": "song",
      "title": "Grace",
      "subtitle": "Key G \u{b7} 5 slides",
      "songSlug": "grace"
    })
  );
  assert_eq!(ctl.status_message, "Added to service: Grace");
  assert_eq!(ctl.active_service_item_id.as_deref(), Some("a"));
  assert_eq!(ctl.history.past.len(), 1);
  assert_eq!(ctl.history.past[0].label, "Add Grace to Service");
  assert_eq!(be.call_names(), vec!["savePlaylist"]);

  // (3) key "" -> "2 slides", appended
  let hope = song_summary("hope", "Hope", Some(""), 2);
  ctl.add_song_to_service(&be, &hope, None);
  assert_eq!(titles(&ctl), vec!["A", "Grace", "B", "Hope"]);
  let item3 = &ctl.active_playlist.as_ref().unwrap().items[3];
  assert_eq!(item3.subtitle.as_deref(), Some("2 slides"));
  assert_eq!(item3.id, "svc-42400002");

  // (4) no key, Some(99) -> appended, "5 slides"
  let x = song_summary("x", "X", None, 5);
  ctl.add_song_to_service(&be, &x, Some(99));
  assert_eq!(titles(&ctl), vec!["A", "Grace", "B", "Hope", "X"]);
  let item4 = &ctl.active_playlist.as_ref().unwrap().items[4];
  assert_eq!(item4.subtitle.as_deref(), Some("5 slides"));

  // (5) corrupt song -> no new call, items unchanged
  let calls_before = be.calls().len();
  let items_before = ctl.active_playlist.as_ref().unwrap().items.clone();
  let mut corrupt = song_summary("bad", "Bad", None, 1);
  corrupt.corrupt = Some(true);
  ctl.add_song_to_service(&be, &corrupt, None);
  assert_eq!(be.calls().len(), calls_before);
  assert_eq!(ctl.active_playlist.as_ref().unwrap().items, items_before);
}

#[test]
fn control_service_add_media() {
  let mut ctl = base_state();
  let be = setup_backend();
  let m1 = media_item("m1", "Photo", "image", "media://local/photo.png", None);
  let m2 = media_item("m2", "Clip", "video", "media://local/clip.mp4", Some(12.5));
  let m3 = media_item("m3", "Song", "audio", "media://local/s.mp3", Some(200.0));

  ctl.add_media_to_service(&be, &m1, None);
  ctl.add_media_to_service(&be, &m2, Some(0));
  ctl.add_media_to_service(&be, &m3, Some(1));

  assert_eq!(titles(&ctl), vec!["Clip", "Song", "A", "B", "Photo"]);
  let media_items: Vec<ServiceItem> = ctl
    .active_playlist
    .as_ref()
    .unwrap()
    .items
    .iter()
    .filter(|item| item.media_id.is_some())
    .cloned()
    .collect();
  let expected: Vec<ServiceItem> = serde_json::from_value(json!([
    {
      "id": "svc-42400002",
      "kind": "media",
      "title": "Clip",
      "subtitle": "Video",
      "mediaId": "m2",
      "mediaKind": "video",
      "mediaSrc": "media://local/clip.mp4",
      "mediaName": "Clip",
      "durationSec": 12.5
    },
    {
      "id": "svc-42400003",
      "kind": "audio",
      "title": "Song",
      "subtitle": "Audio",
      "mediaId": "m3",
      "mediaKind": "audio",
      "mediaSrc": "media://local/s.mp3",
      "mediaName": "Song",
      "durationSec": 200
    },
    {
      "id": "svc-42400001",
      "kind": "media",
      "title": "Photo",
      "subtitle": "Image",
      "mediaId": "m1",
      "mediaKind": "image",
      "mediaSrc": "media://local/photo.png",
      "mediaName": "Photo"
    }
  ]))
  .unwrap();
  assert_eq!(media_items, expected);
  assert_eq!(ctl.status_message, "Added to service: Song");
  assert_eq!(
    ctl.history.past.last().unwrap().label,
    "Add Song to Service"
  );

  // No playlist + m2 video (url media://local/photo.png, 12.5)
  let mut ctl = fresh_state();
  let be = setup_backend();
  let m2_no_pl = media_item("m2", "Clip", "video", "media://local/photo.png", Some(12.5));
  ctl.add_media_to_service(&be, &m2_no_pl, None);
  assert_eq!(
    be.calls_to("createPlaylist")[0][1][0],
    json!({
      "id": "svc-42400001",
      "kind": "media",
      "title": "Clip",
      "subtitle": "Video",
      "mediaId": "m2",
      "mediaKind": "video",
      "mediaSrc": "media://local/photo.png",
      "mediaName": "Clip",
      "durationSec": 12.5
    })
  );
}

#[test]
fn control_service_add_note() {
  let mut ctl = base_state();
  let be = setup_backend();

  ctl.add_note_to_service(&be, "  Prayer  ", "  Pastor leads  ");
  assert_eq!(
    items_json(&ctl)[2],
    json!({
      "id": "svc-42400001",
      "kind": "note",
      "title": "Prayer",
      "subtitle": "Op only",
      "note": "Pastor leads"
    })
  );
  assert_eq!(ctl.status_message, "Added note: Prayer");
  assert_eq!(
    ctl.history.past.last().unwrap().label,
    "Add Note \"Prayer\""
  );

  ctl.add_note_to_service(&be, "   ", "   ");
  let fourth = items_json(&ctl)[3].clone();
  assert_eq!(
    fourth,
    json!({
      "id": "svc-42400002",
      "kind": "note",
      "title": "Service Note",
      "subtitle": "Op only"
    })
  );
  assert!(fourth.get("note").is_none());
  assert_eq!(ctl.status_message, "Added note: Service Note");
  assert_eq!(
    ctl.history.past.last().unwrap().label,
    "Add Note \"Service Note\""
  );

  // No playlist ("Hi", "")
  let mut ctl = fresh_state();
  let be = setup_backend();
  ctl.add_note_to_service(&be, "Hi", "");
  assert_eq!(
    be.calls_to("createPlaylist")[0][1][0],
    json!({
      "id": "svc-42400001",
      "kind": "note",
      "title": "Hi",
      "subtitle": "Op only"
    })
  );
}

#[test]
fn control_service_add_presentation() {
  let mut ctl = base_state();
  let be = setup_backend();
  let welcome: PresentationSummary = serde_json::from_value(json!({
    "slug": "welcome",
    "title": "Welcome",
    "tags": [],
    "collections": [],
    "slideCount": 3,
    "updatedAt": "2026-12-20T00:00:00.000Z"
  }))
  .unwrap();

  ctl.add_presentation_to_service(&be, &welcome, Some(0));
  assert_eq!(
    Value::Array(items_json(&ctl)),
    json!([
      {
        "id": "svc-42400001",
        "kind": "presentation",
        "title": "Welcome",
        "subtitle": "3 slides",
        "presentationSlug": "welcome"
      },
      base_item("a", "A"),
      base_item("b", "B")
    ])
  );
  assert_eq!(ctl.status_message, "Added to service: Welcome");
  assert_eq!(
    ctl.history.past.last().unwrap().label,
    "Add Welcome to Service"
  );

  // corrupt -> no new call
  let calls_before = be.calls().len();
  let items_before = ctl.active_playlist.as_ref().unwrap().items.clone();
  let corrupt = PresentationSummary {
    corrupt: Some(true),
    ..welcome
  };
  ctl.add_presentation_to_service(&be, &corrupt, None);
  assert_eq!(be.calls().len(), calls_before);
  assert_eq!(ctl.active_playlist.as_ref().unwrap().items, items_before);

  // no playlist
  let mut ctl = fresh_state();
  let be = setup_backend();
  let n_pres = PresentationSummary {
    slug: "n".to_string(),
    title: "N".to_string(),
    slide_count: 1,
    ..PresentationSummary::default()
  };
  ctl.add_presentation_to_service(&be, &n_pres, None);
  assert_eq!(
    be.calls_to("createPlaylist")[0][1][0]["subtitle"],
    "1 slides"
  );
}
