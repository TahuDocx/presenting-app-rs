#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use presenting_core::group_colors::TransportDirection;
use presenting_core::service::ServicePlaylist;
use presenting_core::settings::EndOfDeckAction;
use presenting_core::types::VideoPlaybackState;
use presenting_ui::state::control::ControlState;
use presenting_ui::state::output::PresentSlideOptions;
use serde_json::{Value, json};
use support::FakeBackend;

fn playlist_fixture() -> ServicePlaylist {
  serde_json::from_value(json!({
    "schemaVersion": 1,
    "id": "sunday-1",
    "name": "Sunday",
    "createdAt": "2026-12-13T00:00:00.000Z",
    "updatedAt": "2026-12-13T00:00:00.000Z",
    "items": [
      {
        "id": "item-1",
        "kind": "song",
        "title": "Amazing Grace",
        "songSlug": "amazing-grace"
      },
      {
        "id": "item-2",
        "kind": "song",
        "title": "How Great Thou Art",
        "songSlug": "how-great",
        "subtitle": "Key of A"
      }
    ]
  }))
  .unwrap()
}

fn song_json_fixture() -> Value {
  json!({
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
          { "id": "hg-1", "lines": ["a"] },
          { "id": "hg-2", "lines": ["b"] }
        ]
      }
    ]
  })
}

fn marked_song_json_fixture() -> Value {
  let mut val = song_json_fixture();
  val["lastPresentedAt"] = json!("2026-12-20T10:00:00.000Z");
  val
}

fn video_fixture() -> VideoPlaybackState {
  serde_json::from_value(json!({
    "src": "a.mp4",
    "status": "playing",
    "positionSec": 0,
    "sentAt": 0,
    "durationSec": 10,
    "loop": false,
    "volume": 1,
    "muted": false,
    "seekRev": 0
  }))
  .unwrap()
}

#[test]
fn control_deck_step_transport() {
  let be = FakeBackend::new();
  let mut ctl = ControlState::new();

  ctl.step_slide(&be, TransportDirection::Next);
  assert_eq!(ctl.active_slide_index, Some(0));
  assert_eq!(ctl.selected_slide_index, Some(0));
  assert_eq!(ctl.status_message, "Live: Slide 1/6");

  ctl.step_slide(&be, TransportDirection::Prev);
  assert_eq!(ctl.active_slide_index, Some(0));
  assert_eq!(ctl.status_message, "At first slide");

  ctl.step_slide(&be, TransportDirection::NextGroup);
  assert_eq!(ctl.active_slide_index, Some(2));
  assert_eq!(ctl.selected_slide_index, Some(2));
  assert_eq!(ctl.status_message, "Live: Slide 3/6");

  ctl.step_slide(&be, TransportDirection::Next);
  assert_eq!(ctl.active_slide_index, Some(3));
  assert_eq!(ctl.selected_slide_index, Some(3));

  ctl.step_slide(&be, TransportDirection::Prev);
  assert_eq!(ctl.active_slide_index, Some(2));
  assert_eq!(ctl.selected_slide_index, Some(2));

  ctl.step_slide(&be, TransportDirection::PrevGroup);
  assert_eq!(ctl.active_slide_index, Some(0));
  assert_eq!(ctl.selected_slide_index, Some(0));
  assert_eq!(ctl.status_message, "Live: Slide 1/6");

  ctl.present_slide_at(&be, 5, &PresentSlideOptions::default());

  ctl.step_slide(&be, TransportDirection::Next);
  assert_eq!(ctl.active_slide_index, Some(5));
  assert_eq!(ctl.status_message, "End of deck");

  ctl.step_slide(&be, TransportDirection::NextGroup);
  assert_eq!(ctl.active_slide_index, Some(5));
  assert_eq!(ctl.status_message, "End of deck");

  ctl.settings.library.end_of_deck_action = EndOfDeckAction::Advance;

  ctl.step_slide(&be, TransportDirection::NextGroup);
  assert_eq!(ctl.active_slide_index, Some(5));
  assert_eq!(ctl.status_message, "End of service playlist");

  ctl.step_slide(&be, TransportDirection::Next);
  assert_eq!(ctl.active_slide_index, Some(5));
  assert_eq!(ctl.status_message, "End of service playlist");

  ctl.settings.library.end_of_deck_action = EndOfDeckAction::Clear;

  ctl.step_slide(&be, TransportDirection::Next);
  assert_eq!(ctl.active_slide_index, None);
  assert_eq!(ctl.selected_slide_index, Some(5));
  assert_eq!(ctl.status_message, "End of deck (cleared)");
  assert!(ctl.live_slide.is_none());
  assert!(ctl.output.output_state.cleared.content);

  ctl.step_slide(&be, TransportDirection::Prev);
  assert_eq!(ctl.active_slide_index, Some(0));
  assert_eq!(ctl.selected_slide_index, Some(0));
  assert_eq!(ctl.status_message, "Live: Slide 1/6");
}

#[test]
fn control_deck_step_locked() {
  let be = FakeBackend::new();
  let mut ctl = ControlState::new();
  ctl.output_locked = true;
  ctl.status_message = "X".to_string();
  let rev = ctl.output.output_state.rev;

  ctl.step_slide(&be, TransportDirection::Next);
  assert_eq!(ctl.active_slide_index, None);
  assert_eq!(ctl.selected_slide_index, None);
  assert_eq!(
    ctl.status_message,
    "Output locked \u{2014} unlock to advance"
  );
  assert_eq!(ctl.output.output_state.rev, rev);
}

#[test]
fn control_deck_step_video() {
  let be = FakeBackend::new();
  let mut ctl = ControlState::new();
  ctl.present_slide_at(&be, 1, &PresentSlideOptions::default());
  let video = video_fixture();
  ctl
    .output
    .set_output(&be, |s| s.video_playback = Some(Some(video)));
  let rev = ctl.output.output_state.rev;

  ctl.step_slide(&be, TransportDirection::Next);
  assert_eq!(ctl.active_slide_index, Some(1));
  assert_eq!(ctl.selected_slide_index, Some(1));
  assert_eq!(
    ctl.status_message,
    "Video playing \u{2014} use the player controls (Space, \u{2190}/\u{2192})"
  );
  assert_eq!(ctl.output.output_state.rev, rev);

  ctl.step_slide(&be, TransportDirection::Prev);
  assert_eq!(ctl.active_slide_index, Some(1));
  assert_eq!(ctl.selected_slide_index, Some(1));
  assert_eq!(
    ctl.status_message,
    "Video playing \u{2014} use the player controls (Space, \u{2190}/\u{2192})"
  );
  assert_eq!(ctl.output.output_state.rev, rev);
}

#[test]
fn control_deck_step_advance_item() {
  let be = FakeBackend::new();
  be.ok("readSong", song_json_fixture());
  be.ok("markSongPresented", marked_song_json_fixture());

  let mut ctl = ControlState::new();
  ctl.active_playlist = Some(playlist_fixture());
  ctl.active_service_item_id = Some("item-1".to_string());
  ctl.settings.library.end_of_deck_action = EndOfDeckAction::Advance;
  ctl.present_slide_at(&be, 5, &PresentSlideOptions::default());
  ctl.status_message = "X".to_string();

  ctl.step_slide(&be, TransportDirection::Next);
  assert_eq!(be.calls_to("readSong"), vec![json!(["how-great"])]);
  assert_eq!(be.calls_to("markSongPresented"), vec![json!(["how-great"])]);
  assert_eq!(ctl.active_service_item_id.as_deref(), Some("item-2"));
  assert_eq!(ctl.active_song_slug.as_deref(), Some("how-great"));
  assert_eq!(
    ctl.active_deck.as_ref().map(|d| d.id.as_str()),
    Some("how-great")
  );
  assert_eq!(ctl.active_slide_index, Some(0));
  assert_eq!(ctl.selected_slide_index, Some(0));
  assert_eq!(ctl.status_message, "Live: Slide 1/3");

  let be2 = FakeBackend::new();
  let mut ctl2 = ControlState::new();
  ctl2.active_playlist = Some(playlist_fixture());
  ctl2.active_service_item_id = Some("item-2".to_string());
  ctl2.settings.library.end_of_deck_action = EndOfDeckAction::Advance;
  ctl2.present_slide_at(&be2, 5, &PresentSlideOptions::default());
  ctl2.status_message = "X".to_string();

  ctl2.step_slide(&be2, TransportDirection::Next);
  assert_eq!(ctl2.status_message, "End of service playlist");
  assert_eq!(ctl2.active_slide_index, Some(5));
  assert!(be2.calls_to("readSong").is_empty());
  assert_eq!(ctl2.active_service_item_id.as_deref(), Some("item-2"));
}

#[test]
fn control_deck_step_video_advance() {
  let be = FakeBackend::new();
  be.ok("readSong", song_json_fixture());
  be.ok("markSongPresented", marked_song_json_fixture());

  let mut ctl = ControlState::new();
  ctl.active_playlist = Some(playlist_fixture());
  ctl.active_service_item_id = Some("item-1".to_string());
  ctl.present_slide_at(&be, 1, &PresentSlideOptions::default());
  let video = video_fixture();
  ctl
    .output
    .set_output(&be, |s| s.video_playback = Some(Some(video)));

  ctl.step_slide(&be, TransportDirection::NextGroup);
  assert!(
    ctl
      .output
      .output_state
      .video_playback
      .clone()
      .flatten()
      .is_none()
  );
  assert_eq!(be.calls_to("readSong"), vec![json!(["how-great"])]);
  assert_eq!(ctl.active_service_item_id.as_deref(), Some("item-2"));
  assert_eq!(ctl.active_song_slug.as_deref(), Some("how-great"));
  assert_eq!(ctl.active_slide_index, Some(0));
  assert_eq!(ctl.status_message, "Live: Slide 1/3");

  let be2 = FakeBackend::new();
  let mut ctl2 = ControlState::new();
  ctl2.active_playlist = Some(playlist_fixture());
  ctl2.active_service_item_id = Some("item-2".to_string());
  ctl2.present_slide_at(&be2, 1, &PresentSlideOptions::default());
  let video2 = video_fixture();
  ctl2
    .output
    .set_output(&be2, |s| s.video_playback = Some(Some(video2)));
  ctl2.status_message = "X".to_string();

  ctl2.step_slide(&be2, TransportDirection::NextGroup);
  assert_eq!(ctl2.status_message, "End of service playlist");
  assert!(
    ctl2
      .output
      .output_state
      .video_playback
      .as_ref()
      .is_some_and(Option::is_some)
  );
  assert_eq!(ctl2.active_slide_index, Some(1));
  assert!(be2.calls_to("readSong").is_empty());
}

#[test]
fn control_deck_step_jump() {
  let be = FakeBackend::new();
  let mut ctl = ControlState::new();

  ctl.jump_to_section(&be, "sec-bridge");
  assert_eq!(ctl.active_slide_index, Some(5));
  assert_eq!(ctl.selected_slide_index, Some(5));
  assert_eq!(ctl.status_message, "Live: Slide 6/6");

  ctl.jump_to_section(&be, "sec-chorus");
  assert_eq!(ctl.active_slide_index, Some(2));
  assert_eq!(ctl.selected_slide_index, Some(2));
  assert_eq!(ctl.status_message, "Live: Slide 3/6");

  ctl.jump_to_section(&be, "nope");
  assert_eq!(ctl.active_slide_index, Some(2));
  assert_eq!(ctl.selected_slide_index, Some(2));
  assert_eq!(ctl.status_message, "Live: Slide 3/6");

  ctl.output_locked = true;
  ctl.jump_to_section(&be, "sec-verse-2");
  assert_eq!(ctl.selected_slide_index, Some(3));
  assert_eq!(ctl.active_slide_index, Some(2));
  assert_eq!(
    ctl.status_message,
    "Output locked \u{2014} unlock to change live slide"
  );
}
