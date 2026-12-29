#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use presenting_core::media::MediaItem;
use presenting_core::service::{ServiceItem, ServicePlaylist};
use presenting_core::types::{AudioStatus, VideoPlaybackState, VideoPlaybackStatus};
use presenting_ui::state::control::ControlState;
use serde_json::{Value, json};
use support::FakeBackend;

const NOW_MS: i64 = 1_766_200_000_000;

fn media_items_fixture() -> Vec<MediaItem> {
  serde_json::from_value(json!([
    {
      "id": "v1",
      "name": "v1",
      "filePath": "C:/Media/v1",
      "mediaUrl": "media://local/v1.mp4",
      "kind": "video",
      "collections": [],
      "sizeBytes": 0,
      "codecStatus": "native",
      "isOutsideMediaFolder": false,
      "missingOnDisk": false,
      "addedAt": ""
    },
    {
      "id": "v2",
      "name": "v2",
      "filePath": "C:/Media/v2",
      "mediaUrl": "media://local/v2.mp4",
      "kind": "video",
      "collections": [],
      "sizeBytes": 0,
      "codecStatus": "native",
      "isOutsideMediaFolder": false,
      "missingOnDisk": false,
      "addedAt": ""
    },
    {
      "id": "a1",
      "name": "a1",
      "filePath": "C:/Media/a1",
      "mediaUrl": "media://local/a1.mp4",
      "kind": "audio",
      "collections": [],
      "sizeBytes": 0,
      "codecStatus": "native",
      "isOutsideMediaFolder": false,
      "missingOnDisk": false,
      "addedAt": ""
    }
  ]))
  .unwrap()
}

fn vid1_json() -> Value {
  json!({
    "id": "item-1",
    "kind": "media",
    "title": "Clip One",
    "mediaKind": "video",
    "mediaId": "v1",
    "mediaSrc": "media://local/old-1.mp4"
  })
}

fn vid2_json() -> Value {
  json!({
    "id": "item-2",
    "kind": "media",
    "title": "Clip Two",
    "mediaKind": "video",
    "mediaId": "v2",
    "mediaSrc": "media://local/old-2.mp4"
  })
}

fn note_json() -> Value {
  json!({
    "id": "item-n",
    "kind": "note",
    "title": "Remember"
  })
}

fn img_json() -> Value {
  json!({
    "id": "item-3",
    "kind": "media",
    "title": "Photo",
    "mediaKind": "image",
    "mediaSrc": "media://local/p.png"
  })
}

fn aud_json() -> Value {
  json!({
    "id": "item-4",
    "kind": "audio",
    "title": "Song Audio",
    "mediaKind": "audio",
    "mediaId": "a1",
    "mediaSrc": "media://local/a1.mp3"
  })
}

fn song_item_json() -> Value {
  json!({
    "id": "item-5",
    "kind": "song",
    "title": "How Great Thou Art",
    "songSlug": "how-great"
  })
}

fn playlist_from(items: Vec<Value>) -> ServicePlaylist {
  serde_json::from_value(json!({
    "schemaVersion": 1,
    "id": "sunday-1",
    "name": "Sunday",
    "createdAt": "2026-12-13T00:00:00.000Z",
    "updatedAt": "2026-12-13T00:00:00.000Z",
    "items": items
  }))
  .unwrap()
}

fn setup_state(
  be: &FakeBackend,
  playlist: Option<ServicePlaylist>,
  active_service_item_id: Option<&str>,
) -> ControlState {
  let mut ctl = ControlState::new();
  ctl.now_ms = NOW_MS;
  ctl.media_items = media_items_fixture();
  ctl.active_playlist = playlist;
  ctl.active_service_item_id = active_service_item_id.map(str::to_string);
  ctl.active_song_slug = Some("old".to_string());
  let vid1: ServiceItem = serde_json::from_value(vid1_json()).unwrap();
  ctl.video_present(be, &vid1);
  assert_eq!(
    live(&ctl).as_ref().map(|pb| pb.src.as_str()),
    Some("media://local/v1.mp4")
  );
  assert_eq!(ctl.output.output_state.rev, 1);
  ctl.status_message = "X".to_string();
  ctl
}

fn live(ctl: &ControlState) -> Option<VideoPlaybackState> {
  ctl.output.output_state.video_playback.clone().flatten()
}

#[test]
fn control_vidadv_end() {
  let be = FakeBackend::new();
  let mut ctl = setup_state(&be, None, None);
  ctl.video_advance_item(&be);
  assert_eq!(ctl.status_message, "End of service playlist");
  assert_eq!(
    live(&ctl).as_ref().map(|pb| pb.src.as_str()),
    Some("media://local/v1.mp4")
  );
  assert_eq!(ctl.output.output_state.rev, 1);
  assert_eq!(ctl.active_service_item_id, None);

  let be = FakeBackend::new();
  let mut ctl = setup_state(
    &be,
    Some(playlist_from(vec![vid2_json(), vid1_json()])),
    Some("item-1"), // the live one is the last
  );
  ctl.video_advance_item(&be);
  assert_eq!(ctl.status_message, "End of service playlist");
  assert_eq!(
    live(&ctl).as_ref().map(|pb| pb.src.as_str()),
    Some("media://local/v1.mp4")
  );
  assert_eq!(ctl.output.output_state.rev, 1);
  assert_eq!(ctl.active_service_item_id.as_deref(), Some("item-1"));

  let be = FakeBackend::new();
  let mut ctl = setup_state(
    &be,
    Some(playlist_from(vec![
      vid1_json(),
      json!({"id": "item-9", "kind": "note", "title": "Only note"}),
    ])),
    Some("item-1"),
  );
  ctl.video_advance_item(&be);
  assert_eq!(ctl.status_message, "End of service playlist");
  assert_eq!(
    live(&ctl).as_ref().map(|pb| pb.src.as_str()),
    Some("media://local/v1.mp4")
  );
  assert_eq!(ctl.output.output_state.rev, 1);
  assert_eq!(ctl.active_service_item_id.as_deref(), Some("item-1"));
}

#[test]
fn control_vidadv_next_video() {
  let be = FakeBackend::new();
  let mut ctl = setup_state(
    &be,
    Some(playlist_from(vec![vid1_json(), note_json(), vid2_json()])),
    Some("item-1"),
  );
  ctl.video_advance_item(&be);
  assert_eq!(ctl.active_service_item_id.as_deref(), Some("item-2"));
  assert_eq!(ctl.status_message, "Advanced to: Clip Two");
  assert_eq!(ctl.active_song_slug, None);
  assert_eq!(ctl.video_error, None);
  let pb = live(&ctl).unwrap();
  assert_eq!(pb.src, "media://local/v2.mp4");
  assert_eq!(pb.status, VideoPlaybackStatus::Playing);
  assert_eq!(pb.sent_at, 1_766_200_000_000.0);
  assert_eq!(pb.seek_rev, 0);
  assert_eq!(ctl.output.output_state.rev, 3);
}

#[test]
fn control_vidadv_next_other() {
  let be = FakeBackend::new();
  let mut ctl = setup_state(
    &be,
    Some(playlist_from(vec![vid1_json(), img_json()])),
    Some("item-1"),
  );
  ctl.video_advance_item(&be);
  assert_eq!(ctl.status_message, "Advanced to: Photo");
  assert_eq!(live(&ctl), None);
  assert_eq!(ctl.active_service_item_id.as_deref(), Some("item-3"));
  assert_eq!(
    serde_json::to_value(&ctl.output.output_state.background).unwrap(),
    json!({
      "kind": "image",
      "src": "media://local/p.png",
      "fit": "cover",
      "muted": true,
      "loop": true
    })
  );
  assert_eq!(ctl.active_song_slug.as_deref(), Some("old"));

  let be = FakeBackend::new();
  let mut ctl = setup_state(
    &be,
    Some(playlist_from(vec![vid1_json(), aud_json()])),
    Some("item-1"),
  );
  ctl.video_advance_item(&be);
  assert_eq!(ctl.status_message, "Advanced to: Song Audio");
  assert_eq!(live(&ctl), None);
  assert_eq!(ctl.output.output_state.audio.status, AudioStatus::Playing);
  assert_eq!(ctl.active_service_item_id.as_deref(), Some("item-4"));
}

#[test]
fn control_vidadv_next_song() {
  let song_json = json!({
    "schemaVersion": 1,
    "slug": "how-great",
    "title": "How Great Thou Art",
    "tags": [],
    "collections": [],
    "lyricsRaw": "",
    "sections": [
      {
        "id": "sec-v1",
        "label": "Verse 1",
        "type": "verse",
        "slides": [
          {"id": "hg-1", "lines": ["a"]},
          {"id": "hg-2", "lines": ["b"]}
        ]
      }
    ]
  });
  let mut marked_song_json = song_json.clone();
  marked_song_json["lastPresentedAt"] = json!("2026-12-20T10:00:00.000Z");

  let be = FakeBackend::new();
  be.ok("readSong", song_json);
  be.ok("markSongPresented", marked_song_json);

  let mut ctl = setup_state(
    &be,
    Some(playlist_from(vec![vid1_json(), song_item_json()])),
    Some("item-1"),
  );
  ctl.video_advance_item(&be);
  assert_eq!(ctl.status_message, "Live: Slide 1/3");
  assert_eq!(ctl.active_service_item_id.as_deref(), Some("item-5"));
  assert_eq!(ctl.active_song_slug.as_deref(), Some("how-great"));
  assert_eq!(ctl.active_slide_index, Some(0));
  assert_eq!(live(&ctl), None);
  let calls: Vec<String> = be
    .call_names()
    .into_iter()
    .filter(|name| name != "broadcastOutput")
    .collect();
  assert_eq!(calls, vec!["readSong", "markSongPresented"]);

  let be = FakeBackend::new();
  be.fail("readSong", "NOT_FOUND", "x");
  let mut ctl = setup_state(
    &be,
    Some(playlist_from(vec![vid1_json(), song_item_json()])),
    Some("item-1"),
  );
  ctl.video_advance_item(&be);
  assert_eq!(ctl.status_message, "Advanced to: How Great Thou Art");
  assert_eq!(ctl.active_service_item_id.as_deref(), Some("item-5"));
  assert_eq!(ctl.active_song_slug.as_deref(), Some("old"));
  assert_eq!(live(&ctl), None);
}
