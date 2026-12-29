//! Items of the Service Plan that do not take the place of a video: a sound, a note, a countdown and the
//! preview of a picture leave the player and the live video alone (user, 2026-12-28; React stops the video).
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use presenting_core::group_colors::TransportDirection;
use presenting_core::types::{AudioStatus, VideoPlaybackState};
use presenting_ui::state::control::ControlState;
use serde_json::json;
use support::FakeBackend;

/// A plan with a sound before the video `vid`, and one item of every kind after it.
fn open() -> (FakeBackend, ControlState) {
  let media = |id: &str, kind: &str| {
    json!({
      "id": id, "name": id, "filePath": format!("C:/{id}"), "mediaUrl": format!("media://{id}"),
      "kind": kind, "collections": [], "sizeBytes": 0, "codecStatus": "native",
      "isOutsideMediaFolder": false, "missingOnDisk": false, "addedAt": ""
    })
  };
  let row = |id: &str, kind: &str, media_kind: &str| {
    json!({ "id": id, "kind": kind, "title": id, "mediaKind": media_kind, "mediaId": id,
      "mediaSrc": format!("media://{id}") })
  };
  let plan = json!({
    "schemaVersion": 1, "id": "p", "name": "Sunday", "createdAt": "", "updatedAt": "",
    "items": [
      row("early", "audio", "audio"), row("vid", "media", "video"), row("song", "audio", "audio"),
      row("bell", "media", "audio"), row("pic", "media", "image"), row("vid2", "media", "video"),
      { "id": "note", "kind": "note", "title": "Prayer" },
      { "id": "count", "kind": "countdown", "title": "Countdown" },
      { "id": "hymn", "kind": "song", "title": "Hymn", "songSlug": "hymn" }
    ]
  });
  let mut state = ControlState::new();
  state.active_deck = None;
  state.now_ms = 1_000_000;
  let library = json!([
    media("early", "audio"),
    media("vid", "video"),
    media("song", "audio"),
    media("bell", "audio"),
    media("pic", "image"),
    media("vid2", "video")
  ]);
  state.media_items = serde_json::from_value(library).unwrap();
  state.active_playlist = Some(serde_json::from_value(plan).unwrap());
  (FakeBackend::new(), state)
}

fn live(state: &ControlState) -> Option<VideoPlaybackState> {
  state.output.output_state.video_playback.clone().flatten()
}

fn selected(state: &ControlState) -> Option<&str> {
  state.active_service_item_id.as_deref()
}

#[test]
fn a_sound_starts_and_pauses_beside_the_live_video() {
  for sound in ["early", "song", "bell"] {
    let (be, mut state) = open();
    state.select_service_item(&be, "vid", true);
    let video = live(&state).unwrap();
    let audio = |state: &ControlState| state.output.output_state.audio.clone();
    state.select_service_item(&be, sound, false);
    assert_eq!(
      audio(&state).status,
      AudioStatus::Idle,
      "one click only previews"
    );
    assert_eq!(state.preview_media_id.as_deref(), Some(sound));
    state.select_service_item(&be, sound, true);
    assert_eq!(audio(&state).status, AudioStatus::Playing);
    assert_eq!(audio(&state).src, Some(format!("media://{sound}")));
    state.select_service_item(&be, sound, true);
    assert_eq!(audio(&state).status, AudioStatus::Paused);
    assert_eq!(live(&state), Some(video), "{sound}: the video goes on");
    assert_eq!(selected(&state), Some("vid"), "{sound}: the player stays");
  }
}

#[test]
fn notes_countdowns_and_previews_leave_the_player_alone() {
  for present in [false, true] {
    let (be, mut state) = open();
    state.select_service_item(&be, "vid", present);
    let video = live(&state);
    assert_eq!(video.is_some(), present);
    for (id, twice) in [("note", true), ("count", true), ("pic", false)] {
      state.select_service_item(&be, id, twice);
      assert_eq!(live(&state), video, "{id}");
      assert_eq!(selected(&state), Some("vid"), "{id}");
    }
  }
  // Without a video every item is selected as before.
  let (be, mut state) = open();
  state.select_service_item(&be, "song", true);
  assert_eq!(selected(&state), Some("song"));
}

#[test]
fn what_takes_the_place_of_the_video_still_stops_it() {
  for (id, twice) in [("pic", true), ("hymn", true)] {
    let (be, mut state) = open();
    state.select_service_item(&be, "vid", true);
    state.select_service_item(&be, id, twice);
    assert_eq!(live(&state), None, "{id}");
    assert_eq!(selected(&state), Some(id));
  }
}

#[test]
fn the_next_item_counts_from_the_video_and_leaves_it() {
  let (be, mut state) = open();
  state.select_service_item(&be, "vid", true);
  state.select_service_item(&be, "early", true); // an earlier row must not lead back
  state.video_advance_item(&be);
  assert_eq!((selected(&state), live(&state)), (Some("song"), None));
  let audio = &state.output.output_state.audio;
  assert_eq!(audio.src.as_deref(), Some("media://song"));
  assert_eq!(audio.status, AudioStatus::Playing);

  // The next item is a sound that plays beside the video already: it goes on.
  let (be, mut state) = open();
  state.select_service_item(&be, "vid", true);
  state.select_service_item(&be, "song", true);
  state.video_advance_item(&be);
  assert_eq!((selected(&state), live(&state)), (Some("song"), None));
  let audio = &state.output.output_state.audio;
  assert_eq!(audio.status, AudioStatus::Playing);

  // The same from a video that is not live.
  let (be, mut state) = open();
  state.select_service_item(&be, "vid", false);
  state.video_advance_item(&be);
  assert_eq!(selected(&state), Some("song"));
}

#[test]
fn another_video_can_be_looked_at_while_one_is_live() {
  let (be, mut state) = open();
  state.select_service_item(&be, "vid", true);
  let video = live(&state);
  state.select_service_item(&be, "vid2", false);
  assert_eq!(live(&state), video, "it goes on");
  assert_eq!(selected(&state), Some("vid2"));
  state.select_service_item(&be, "song", true);
  assert_eq!(live(&state), video);
  assert_eq!(selected(&state), Some("vid2"), "a sound changes neither");
  state.select_service_item(&be, "vid", false);
  assert_eq!((live(&state), selected(&state)), (video, Some("vid")));

  state.select_service_item(&be, "vid2", false);
  state.select_service_item(&be, "vid2", true);
  assert_eq!(live(&state).unwrap().src, "media://vid2", "presented");
}

#[test]
fn the_next_item_counts_from_the_live_video_not_from_the_one_looked_at() {
  let (be, mut state) = open();
  state.select_service_item(&be, "vid", true);
  state.select_service_item(&be, "vid2", false);
  state.step_slide(&be, TransportDirection::NextGroup);
  assert_eq!((selected(&state), live(&state)), (Some("song"), None));

  // A video that is not live any more does not count.
  let (be, mut state) = open();
  state.select_service_item(&be, "vid", true);
  state.select_service_item(&be, "vid2", false);
  state.video_stop(&be);
  state.video_advance_item(&be);
  assert_eq!(selected(&state), Some("count"));
}
