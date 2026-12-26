#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use presenting_core::types::{
  AudioStatus, BackgroundPriority, BackgroundSource, BackgroundSpec, InitialOutputMode,
  LayerClearedFlags, ShowState, SlideContent,
};
use presenting_ui::state::output::{ClearLayerTarget, OutputStore, PresentSlideOptions};
use serde_json::json;
use support::FakeBackend;

#[test]
fn state_output_core_initial() {
  let store = OutputStore::new();
  assert_eq!(store.output_state.background, None);
  assert_eq!(store.output_state.background_source, None);
  assert_eq!(store.output_state.rev, 0);
  assert_eq!(store.output_state.show_state, ShowState::Program);
  assert_eq!(
    store.output_state.background_priority,
    BackgroundPriority::Slide
  );
}

#[test]
fn state_output_core_clear_bg() {
  let fake = FakeBackend::new();
  let mut store = OutputStore::new();

  let slide1: SlideContent = serde_json::from_value(json!({
    "id": "slide-1",
    "lines": ["Great is Thy faithfulness"],
    "elements": [{
      "id": "slide-bg",
      "type": "media",
      "x": 0,
      "y": 0,
      "w": 1,
      "h": 1,
      "z": 0,
      "src": "media://slide-bg.mp4",
      "isBackground": true,
      "style": {}
    }]
  }))
  .unwrap();
  store.present_slide(&fake, slide1, None, &PresentSlideOptions::default());

  let expected_slide_bg: BackgroundSpec = serde_json::from_value(json!({
    "kind": "video",
    "src": "media://slide-bg.mp4",
    "fit": "cover",
    "muted": true,
    "loop": true
  }))
  .unwrap();
  assert_eq!(store.output_state.background, Some(expected_slide_bg));
  assert_eq!(
    store.output_state.background_source,
    Some(BackgroundSource::Slide)
  );

  let played_bg: BackgroundSpec = serde_json::from_value(json!({
    "kind": "video",
    "src": "media://played-bg.mp4"
  }))
  .unwrap();
  store.set_background(&fake, Some(played_bg), &PresentSlideOptions::default());
  assert_eq!(
    store.output_state.background_source,
    Some(BackgroundSource::Media)
  );

  let calls_before = fake.calls_to("broadcastOutput").len();
  let rev_before = store.output_state.rev;
  store.clear_layer(&fake, ClearLayerTarget::Bg);

  assert_eq!(store.output_state.background, None);
  assert_eq!(store.output_state.background_source, None);
  assert!(store.output_state.cleared.bg);
  assert!(!store.output_state.cleared.content);
  assert_eq!(store.output_state.content.id, "slide-1");
  assert_eq!(
    store.output_state.content.lines,
    vec!["Great is Thy faithfulness"]
  );
  assert_eq!(
    store.output_state.content.elements.as_ref().unwrap().len(),
    1
  );
  assert_eq!(store.output_state.rev, rev_before + 1);

  let calls = fake.calls_to("broadcastOutput");
  assert_eq!(calls.len(), calls_before + 1);
  assert_eq!(calls.last().unwrap(), &json!([store.output_state]));

  let slide2: SlideContent = serde_json::from_value(json!({
    "id": "slide-2",
    "lines": ["Morning by morning"]
  }))
  .unwrap();
  store.present_slide(&fake, slide2, None, &PresentSlideOptions::default());
  assert!(!store.output_state.cleared.bg);
  assert_eq!(store.output_state.background, None);
}

#[test]
fn state_output_core_targets() {
  let fake = FakeBackend::new();
  let mut store = OutputStore::new();

  store.set_output(&fake, |s| {
    s.show_state = ShowState::Logo;
    s.cleared = serde_json::from_value(json!({
      "bg": false,
      "content": true,
      "message": false,
      "overlay": false,
      "audio": false
    }))
    .unwrap();
  });
  assert_eq!(store.output_state.show_state, ShowState::Logo);
  assert_eq!(store.output_state.rev, 1);

  let s1: SlideContent =
    serde_json::from_value(json!({ "id": "s1", "lines": ["Line 1"] })).unwrap();
  let s2: SlideContent =
    serde_json::from_value(json!({ "id": "s2", "lines": ["Next line"] })).unwrap();
  store.present_slide(&fake, s1, Some(s2), &PresentSlideOptions::default());

  assert_eq!(store.output_state.show_state, ShowState::Logo);
  assert!(!store.output_state.cleared.content);
  assert_eq!(store.output_state.content.id, "s1");
  assert_eq!(store.output_state.next_preview.as_ref().unwrap().id, "s2");
  assert_eq!(store.output_state.rev, 2);

  store.set_show_state(&fake, ShowState::Program);
  assert_eq!(store.output_state.show_state, ShowState::Program);

  store.set_background_priority(&fake, BackgroundPriority::Media);
  assert_eq!(
    store.output_state.background_priority,
    BackgroundPriority::Media
  );

  store.clear_layer(&fake, ClearLayerTarget::Content);
  assert!(store.output_state.cleared.content);

  store.clear_layer(&fake, ClearLayerTarget::Message);
  assert!(store.output_state.cleared.message);

  store.clear_layer(&fake, ClearLayerTarget::Overlay);
  assert!(store.output_state.cleared.overlay);

  store.set_output(&fake, |s| {
    s.audio = serde_json::from_value(json!({
      "src": "media://song.mp3",
      "status": "playing",
      "volume": 0.8
    }))
    .unwrap();
  });
  store.clear_layer(&fake, ClearLayerTarget::Audio);
  assert!(store.output_state.cleared.audio);
  assert_eq!(store.output_state.audio.status, AudioStatus::Idle);

  let bg: BackgroundSpec =
    serde_json::from_value(json!({ "kind": "image", "src": "media://bg.jpg" })).unwrap();
  store.set_background(&fake, Some(bg), &PresentSlideOptions::default());
  store.clear_layer(&fake, ClearLayerTarget::All);
  assert_eq!(store.output_state.background, None);
  assert_eq!(
    store.output_state.cleared,
    LayerClearedFlags {
      bg: true,
      content: true,
      message: true,
      overlay: true,
      audio: true,
    }
  );
}

#[test]
fn state_output_core_empty_bg() {
  let fake = FakeBackend::new();
  let mut store = OutputStore::new();

  assert_eq!(store.output_state.empty_background, None);

  let custom_fallback: BackgroundSpec = serde_json::from_value(json!({
    "kind": "image",
    "src": "media://logos/church.png",
    "fit": "contain"
  }))
  .unwrap();
  store.set_empty_background(&fake, Some(custom_fallback.clone()));
  assert_eq!(
    store.output_state.empty_background,
    Some(custom_fallback.clone())
  );
  assert_eq!(store.output_state.rev, 1);

  let played_bg: BackgroundSpec =
    serde_json::from_value(json!({ "kind": "video", "src": "media://played.mp4" })).unwrap();
  store.set_background(&fake, Some(played_bg), &PresentSlideOptions::default());
  store.clear_layer(&fake, ClearLayerTarget::Bg);

  assert_eq!(store.output_state.background, None);
  assert_eq!(store.output_state.empty_background, Some(custom_fallback));
}

#[test]
fn state_output_core_own_bg() {
  let fake = FakeBackend::new();
  let mut store = OutputStore::new();

  let own_bg_slide: SlideContent = serde_json::from_value(json!({
    "id": "own-bg",
    "lines": ["Holy, holy, holy"],
    "elements": [{
      "id": "own-bg-el",
      "type": "image",
      "x": 0,
      "y": 0,
      "w": 1,
      "h": 1,
      "z": 0,
      "src": "media://own-bg.png",
      "isBackground": true,
      "style": {}
    }]
  }))
  .unwrap();
  let plain_slide: SlideContent =
    serde_json::from_value(json!({ "id": "plain-1", "lines": ["Amazing grace"] })).unwrap();

  // 1) Open Own-BG slide -> promotes its background to OutputState.background
  store.present_slide(
    &fake,
    own_bg_slide.clone(),
    None,
    &PresentSlideOptions::default(),
  );
  assert_eq!(
    store.output_state.background.as_ref().unwrap().src,
    "media://own-bg.png"
  );
  assert_eq!(
    store.output_state.background_source,
    Some(BackgroundSource::Slide)
  );

  // 2) Open Sample Slide 1 (no own bg) -> keeps Own-BG slide's background
  store.present_slide(
    &fake,
    plain_slide.clone(),
    None,
    &PresentSlideOptions::default(),
  );
  assert_eq!(
    store.output_state.background.as_ref().unwrap().src,
    "media://own-bg.png"
  );
  assert_eq!(
    store.output_state.background_source,
    Some(BackgroundSource::Slide)
  );

  // 3) Clear Background -> sets background = None, then open plain slide -> stays empty
  store.clear_layer(&fake, ClearLayerTarget::Bg);
  assert_eq!(store.output_state.background, None);
  store.present_slide(&fake, plain_slide, None, &PresentSlideOptions::default());
  assert_eq!(store.output_state.background, None);
  assert_eq!(store.output_state.background_source, None);

  // 4) D22: backgroundPriority='media' keeps active Media Bin background even when Own-BG slide is presented
  store.set_background_priority(&fake, BackgroundPriority::Media);
  let worship_bg: BackgroundSpec =
    serde_json::from_value(json!({ "kind": "video", "src": "media://worship.mp4" })).unwrap();
  store.set_background(&fake, Some(worship_bg), &PresentSlideOptions::default());
  store.present_slide(
    &fake,
    own_bg_slide.clone(),
    None,
    &PresentSlideOptions::default(),
  );
  assert_eq!(
    store.output_state.background.as_ref().unwrap().src,
    "media://worship.mp4"
  );
  assert_eq!(
    store.output_state.background_source,
    Some(BackgroundSource::Media)
  );

  // After clearing Media Bin background, Own-BG slide restores its background again
  store.clear_layer(&fake, ClearLayerTarget::Bg);
  store.present_slide(&fake, own_bg_slide, None, &PresentSlideOptions::default());
  assert_eq!(
    store.output_state.background.as_ref().unwrap().src,
    "media://own-bg.png"
  );
  assert_eq!(
    store.output_state.background_source,
    Some(BackgroundSource::Slide)
  );
}

#[test]
fn state_output_core_holds() {
  let fake = FakeBackend::new();
  let mut store = OutputStore::new();

  let slide_a: SlideContent =
    serde_json::from_value(json!({ "id": "hold-a", "lines": ["Amazing grace"] })).unwrap();
  let slide_b: SlideContent =
    serde_json::from_value(json!({ "id": "hold-b", "lines": ["How sweet the sound"] })).unwrap();

  // 1) Black holds across default presentSlide AND releaseClear: true
  store.set_show_state(&fake, ShowState::Black);
  store.present_slide(
    &fake,
    slide_a.clone(),
    Some(slide_b.clone()),
    &PresentSlideOptions::default(),
  );
  assert_eq!(store.output_state.show_state, ShowState::Black);
  assert_eq!(store.output_state.content.id, "hold-a");
  assert_eq!(
    store.output_state.next_preview.as_ref().unwrap().id,
    "hold-b"
  );

  store.present_slide(
    &fake,
    slide_b.clone(),
    None,
    &PresentSlideOptions {
      release_clear: true,
      ..PresentSlideOptions::default()
    },
  );
  assert_eq!(store.output_state.show_state, ShowState::Black);
  assert_eq!(store.output_state.content.id, "hold-b");

  // 2) Logo holds across default presentSlide AND releaseClear: true
  store.set_show_state(&fake, ShowState::Logo);
  store.present_slide(
    &fake,
    slide_a.clone(),
    Some(slide_b.clone()),
    &PresentSlideOptions::default(),
  );
  assert_eq!(store.output_state.show_state, ShowState::Logo);
  store.present_slide(
    &fake,
    slide_b.clone(),
    None,
    &PresentSlideOptions {
      release_clear: true,
      ..PresentSlideOptions::default()
    },
  );
  assert_eq!(store.output_state.show_state, ShowState::Logo);

  // 3) Clear holds across default presentSlide, and returns to program ONLY when releaseClear: true
  store.set_show_state(&fake, ShowState::Clear);
  store.present_slide(
    &fake,
    slide_a,
    Some(slide_b.clone()),
    &PresentSlideOptions::default(),
  );
  assert_eq!(store.output_state.show_state, ShowState::Clear);
  assert_eq!(store.output_state.content.id, "hold-a");

  store.present_slide(
    &fake,
    slide_b,
    None,
    &PresentSlideOptions {
      release_clear: true,
      ..PresentSlideOptions::default()
    },
  );
  assert_eq!(store.output_state.show_state, ShowState::Program);
  assert_eq!(store.output_state.content.id, "hold-b");
}

#[test]
fn state_output_core_idle() {
  let fake = FakeBackend::new();
  let mut store = OutputStore::new();

  assert_eq!(
    store.output_state.idle_output,
    Some(Some(InitialOutputMode::Black))
  );

  store.set_output(&fake, |s| {
    s.idle_output = Some(Some(InitialOutputMode::Logo));
  });
  assert_eq!(
    store.output_state.idle_output,
    Some(Some(InitialOutputMode::Logo))
  );

  // Presenting a slide clears idleOutput permanently until reset.
  let first_slide: SlideContent =
    serde_json::from_value(json!({ "id": "first-slide", "lines": ["Welcome"] })).unwrap();
  store.present_slide(&fake, first_slide, None, &PresentSlideOptions::default());
  assert_eq!(store.output_state.idle_output, Some(None));

  // Resetting and presenting a media background also clears idleOutput.
  store.reset_output();
  store.set_output(&fake, |s| {
    s.idle_output = Some(Some(InitialOutputMode::Logo));
  });
  let bg: BackgroundSpec = serde_json::from_value(json!({
    "kind": "image",
    "src": "media://bg.jpg",
    "fit": "cover"
  }))
  .unwrap();
  store.set_background(&fake, Some(bg), &PresentSlideOptions::default());
  assert_eq!(store.output_state.idle_output, Some(None));
}

#[test]
fn state_output_core_priority() {
  let fake = FakeBackend::new();
  let mut store = OutputStore::new();

  let song_bg: BackgroundSpec = serde_json::from_value(json!({
    "kind": "image",
    "src": "media://song-bg.png",
    "fit": "cover"
  }))
  .unwrap();
  let media_bg: BackgroundSpec = serde_json::from_value(json!({
    "kind": "video",
    "src": "media://live-loop.mp4",
    "fit": "cover"
  }))
  .unwrap();
  let song_slide: SlideContent = serde_json::from_value(json!({
    "id": "song-s1",
    "lines": ["Amazing grace"],
    "background": song_bg
  }))
  .unwrap();

  // D22 default ('slide'): presenting a song slide with its own background overrides Media Bin bg.
  store.set_background_priority(&fake, BackgroundPriority::Slide);
  store.set_background(
    &fake,
    Some(media_bg.clone()),
    &PresentSlideOptions::default(),
  );
  store.present_slide(
    &fake,
    song_slide.clone(),
    None,
    &PresentSlideOptions::default(),
  );
  assert_eq!(store.output_state.background, Some(song_bg));
  assert_eq!(
    store.output_state.background_source,
    Some(BackgroundSource::Slide)
  );

  // D22 ('media'): active Media Bin background stays on air even when song slide has slideBackground.
  store.set_background_priority(&fake, BackgroundPriority::Media);
  store.set_background(
    &fake,
    Some(media_bg.clone()),
    &PresentSlideOptions::default(),
  );
  store.present_slide(&fake, song_slide, None, &PresentSlideOptions::default());
  assert_eq!(store.output_state.background, Some(media_bg));
  assert_eq!(
    store.output_state.background_source,
    Some(BackgroundSource::Media)
  );
}
