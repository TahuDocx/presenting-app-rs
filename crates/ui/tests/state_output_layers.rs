#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use presenting_core::types::{BackgroundSpec, ShowState, SlideContent, VideoPlaybackState};
use presenting_ui::state::output::{
  ClearLayerTarget, OutputStore, PresentSlideOptions, ScreenTarget,
};
use serde_json::json;
use support::FakeBackend;

fn live_video() -> VideoPlaybackState {
  serde_json::from_value(json!({
    "src": "media://clip.mp4",
    "status": "playing",
    "positionSec": 0,
    "sentAt": 1000,
    "durationSec": 30,
    "loop": false,
    "volume": 1,
    "muted": false,
    "seekRev": 0
  }))
  .unwrap()
}

#[test]
fn state_output_layers_clear_vs_black_logo() {
  let fake = FakeBackend::new();
  let mut store = OutputStore::new();

  // 1) Black -> Logo turns Black off and shows Logo; Logo -> Black turns Logo off and shows Black
  store.toggle_screen_override(&fake, ScreenTarget::Black);
  assert_eq!(store.output_state.show_state, ShowState::Black);

  store.toggle_screen_override(&fake, ScreenTarget::Logo);
  assert_eq!(store.output_state.show_state, ShowState::Logo);

  store.toggle_screen_override(&fake, ScreenTarget::Black);
  assert_eq!(store.output_state.show_state, ShowState::Black);

  // 2) Toggling Clear ON while Black is active sets clearHeld without turning Black off
  store.toggle_clear_hold(&fake);
  assert_eq!(store.output_state.clear_held, Some(true));
  assert_eq!(store.output_state.show_state, ShowState::Black);

  // Switching Black -> Logo preserves clearHeld
  store.toggle_screen_override(&fake, ScreenTarget::Logo);
  assert_eq!(store.output_state.clear_held, Some(true));
  assert_eq!(store.output_state.show_state, ShowState::Logo);

  // Turning Logo off falls back to 'clear' while clearHeld is true
  store.toggle_screen_override(&fake, ScreenTarget::Logo);
  assert_eq!(store.output_state.clear_held, Some(true));
  assert_eq!(store.output_state.show_state, ShowState::Clear);

  // Releasing Clear via double-click option returns to 'program' and clears clearHeld
  let reveal_slide: SlideContent =
    serde_json::from_value(json!({ "id": "reveal-1", "lines": ["Show again"] })).unwrap();
  store.present_slide(
    &fake,
    reveal_slide,
    None,
    &PresentSlideOptions {
      release_clear: true,
      ..PresentSlideOptions::default()
    },
  );
  assert_eq!(store.output_state.clear_held, Some(false));
  assert_eq!(store.output_state.show_state, ShowState::Program);

  // 3) Toggling Clear OFF while Black is active turns clearHeld false without turning Black off
  store.toggle_clear_hold(&fake);
  store.toggle_screen_override(&fake, ScreenTarget::Black);
  assert_eq!(store.output_state.clear_held, Some(true));
  assert_eq!(store.output_state.show_state, ShowState::Black);

  store.toggle_clear_hold(&fake);
  assert_eq!(store.output_state.clear_held, Some(false));
  assert_eq!(store.output_state.show_state, ShowState::Black);

  store.toggle_screen_override(&fake, ScreenTarget::Black);
  assert_eq!(store.output_state.show_state, ShowState::Program);
}

#[test]
fn state_output_layers_release_on_background() {
  let fake = FakeBackend::new();
  let mut store = OutputStore::new();
  let bg_clip: BackgroundSpec = serde_json::from_value(json!({
    "kind": "video",
    "src": "media://worship.mp4",
    "fit": "cover"
  }))
  .unwrap();

  // Default setBackground preserves Clear hold
  store.set_output(&fake, |s| {
    s.show_state = ShowState::Clear;
  });
  store.set_background(
    &fake,
    Some(bg_clip.clone()),
    &PresentSlideOptions::default(),
  );
  assert_eq!(
    store
      .output_state
      .background
      .as_ref()
      .map(|b| b.src.as_str()),
    Some("media://worship.mp4")
  );
  assert_eq!(store.output_state.show_state, ShowState::Clear);

  // Explicit releaseClear: true exits Clear hold back to program
  store.set_background(
    &fake,
    Some(bg_clip.clone()),
    &PresentSlideOptions {
      release_clear: true,
      ..PresentSlideOptions::default()
    },
  );
  assert_eq!(store.output_state.clear_held, Some(false));
  assert_eq!(store.output_state.show_state, ShowState::Program);

  // Black and Logo overrides hold even when releaseClear: true
  store.set_output(&fake, |s| {
    s.show_state = ShowState::Black;
  });
  store.set_background(
    &fake,
    Some(bg_clip.clone()),
    &PresentSlideOptions {
      release_clear: true,
      ..PresentSlideOptions::default()
    },
  );
  assert_eq!(store.output_state.show_state, ShowState::Black);

  store.set_output(&fake, |s| {
    s.show_state = ShowState::Logo;
  });
  store.set_background(
    &fake,
    Some(bg_clip),
    &PresentSlideOptions {
      release_clear: true,
      ..PresentSlideOptions::default()
    },
  );
  assert_eq!(store.output_state.show_state, ShowState::Logo);
}

#[test]
fn state_output_layers_video_set() {
  let fake = FakeBackend::new();
  let mut store = OutputStore::new();

  assert!(store.output_state.idle_output.flatten().is_some());
  store.set_video_playback(&fake, Some(live_video()));
  assert_eq!(
    store
      .output_state
      .video_playback
      .as_ref()
      .and_then(|v| v.as_ref())
      .map(|v| v.src.as_str()),
    Some("media://clip.mp4")
  );
  assert_eq!(store.output_state.idle_output, Some(None));
  assert_eq!(store.output_state.rev, 1);

  let calls = fake.calls_to("broadcastOutput");
  assert_eq!(calls.len(), 1);
  assert_eq!(
    calls[0][0]["videoPlayback"]["src"],
    json!("media://clip.mp4")
  );
}

#[test]
fn state_output_layers_video_null() {
  let fake = FakeBackend::new();
  let mut store = OutputStore::new();

  store.set_video_playback(&fake, Some(live_video()));
  store.set_video_playback(&fake, None);
  assert_eq!(store.output_state.video_playback, Some(None));
  assert_eq!(store.output_state.idle_output, Some(None));
}

#[test]
fn state_output_layers_video_present_clears() {
  let fake = FakeBackend::new();
  let mut store = OutputStore::new();

  store.set_video_playback(&fake, Some(live_video()));
  let slide: SlideContent =
    serde_json::from_value(json!({ "id": "s1", "lines": ["Hello"] })).unwrap();
  store.present_slide(&fake, slide, None, &PresentSlideOptions::default());
  assert_eq!(store.output_state.video_playback, Some(None));
}

#[test]
fn state_output_layers_video_clear_all() {
  let fake = FakeBackend::new();
  let mut store = OutputStore::new();

  store.set_video_playback(&fake, Some(live_video()));
  store.clear_layer(&fake, ClearLayerTarget::All);
  assert_eq!(store.output_state.video_playback, Some(None));
}

#[test]
fn state_output_layers_video_clear_hold() {
  let fake = FakeBackend::new();
  let mut store = OutputStore::new();

  store.set_video_playback(&fake, Some(live_video()));
  store.toggle_clear_hold(&fake);
  assert_eq!(store.output_state.show_state, ShowState::Clear);
  assert_eq!(store.output_state.video_playback, Some(None));
  store.toggle_clear_hold(&fake);
  assert_eq!(store.output_state.video_playback, Some(None));
}

#[test]
fn state_output_layers_video_black() {
  let fake = FakeBackend::new();
  let mut store = OutputStore::new();

  store.set_video_playback(&fake, Some(live_video()));
  store.toggle_screen_override(&fake, ScreenTarget::Black);
  assert_eq!(store.output_state.show_state, ShowState::Black);
  assert_eq!(
    store
      .output_state
      .video_playback
      .as_ref()
      .and_then(|v| v.as_ref())
      .map(|v| v.src.as_str()),
    Some("media://clip.mp4")
  );
  store.toggle_screen_override(&fake, ScreenTarget::Black);
  assert_eq!(
    store
      .output_state
      .video_playback
      .as_ref()
      .and_then(|v| v.as_ref())
      .map(|v| v.src.as_str()),
    Some("media://clip.mp4")
  );
}
