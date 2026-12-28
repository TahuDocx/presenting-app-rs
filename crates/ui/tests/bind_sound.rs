//! Sound on `ControlState` with fake players: the live sound follows the output, the preview pane of the
//! Media tab has its own.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use i_slint_backend_testing::ElementHandle;
use presenting_core::audio::{AudioEvent, AudioPlayer};
use presenting_core::types::{AudioState, AudioStatus};
use presenting_core::video::{ClipPlayer, VideoFrame};
use presenting_core::workspace::{BottomBinTabId, StudioMode};
use presenting_ui::bind::Studio;
use presenting_ui::{AudioBridge, ControlWindow, MediaBridge};
use serde_json::json;
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, LogicalSize, SharedString};
use support::FakeBackend;

use AudioStatus::{Idle, Paused, Playing};

/// What a fake player was told, and what it says.
#[derive(Default)]
struct Fake {
  state: Option<AudioState>,
  seeks: Vec<f64>,
  position: f64,
  event: Option<AudioEvent>,
}

#[derive(Clone, Default)]
struct FakePlayer(Rc<RefCell<Fake>>);

impl AudioPlayer for FakePlayer {
  fn apply(&mut self, state: &AudioState) {
    self.0.borrow_mut().state = Some(state.clone());
  }

  fn poll(&mut self) -> Option<AudioEvent> {
    self.0.borrow_mut().event.take()
  }

  fn seek(&mut self, seconds: f64) {
    let mut fake = self.0.borrow_mut();
    fake.seeks.push(seconds);
    fake.position = seconds;
  }

  fn position_sec(&self) -> f64 {
    self.0.borrow().position
  }
}

impl FakePlayer {
  /// Source, status and loop of the last state.
  fn told(&self) -> (Option<String>, AudioStatus, bool) {
    let state = self.0.borrow().state.clone().unwrap();
    let looping = state.loop_playback.unwrap_or(false);
    (state.src, state.status, looping)
  }

  fn status(&self) -> AudioStatus {
    self.told().1
  }

  fn say(&self, event: AudioEvent) {
    self.0.borrow_mut().event = Some(event);
  }
}

/// A clip player: a sound player with one picture at a time.
#[derive(Clone, Default)]
struct FakeClip {
  player: FakePlayer,
  /// Width of the next picture, 0 for none.
  picture: Rc<Cell<u32>>,
  is_moving: Rc<Cell<bool>>,
}

impl AudioPlayer for FakeClip {
  fn apply(&mut self, state: &AudioState) {
    self.player.apply(state);
  }

  fn poll(&mut self) -> Option<AudioEvent> {
    self.player.poll()
  }

  fn seek(&mut self, seconds: f64) {
    self.player.seek(seconds);
  }

  fn position_sec(&self) -> f64 {
    self.player.position_sec()
  }
}

impl ClipPlayer for FakeClip {
  fn take_picture(&mut self) -> Option<VideoFrame> {
    let width = self.picture.take();
    (width > 0).then(|| VideoFrame {
      width,
      height: 1,
      rgba: [9, 9, 9, 255].repeat(width as usize),
    })
  }

  fn is_moving(&self) -> bool {
    self.is_moving.get()
  }
}

struct Bench {
  backend: Arc<FakeBackend>,
  window: ControlWindow,
  studio: Rc<Studio>,
  live: FakePlayer,
  preview: FakePlayer,
  clip: FakeClip,
}

fn item(id: &str, name: &str, kind: &str, seconds: f64) -> serde_json::Value {
  json!({
    "id": id, "name": name, "filePath": format!("C:/media/{name}"), "kind": kind,
    "collections": [], "sizeBytes": 10, "codecStatus": "native", "addedAt": "2026-01-01",
    "mediaUrl": format!("media://{id}"), "isOutsideMediaFolder": false, "missingOnDisk": false,
    "durationSec": seconds
  })
}

/// The Media tab with two sounds (cards 0 and 1) and a video (card 2).
fn open() -> Bench {
  i_slint_backend_testing::init_no_event_loop();
  let backend = Arc::new(FakeBackend::new());
  let items = [
    item("a", "Song.mp3", "audio", 200.0),
    item("b", "Bell.wav", "audio", 0.4),
    item("v", "Clip.mp4", "video", 75.0),
  ];
  let snapshot = json!({"collections": [], "items": items, "mediaFolder": "C:/media"});
  backend.ok("listMedia", snapshot);
  let window = ControlWindow::new().unwrap();
  window.window().set_size(LogicalSize::new(1440.0, 900.0));
  let studio = Studio::new(&window, backend.clone());
  let (live, preview) = (FakePlayer::default(), FakePlayer::default());
  studio.set_sound(Box::new(live.clone()), Box::new(preview.clone()));
  let clip = FakeClip::default();
  studio.set_clip(Box::new(clip.clone()));
  studio.dispatch(|state, be| {
    state.set_bottom_tab(be, BottomBinTabId::Media);
    state.load_media(be);
    state.toasts.clear_toasts(); // the fake does not save the tab
  });
  Bench {
    backend,
    window,
    studio,
    live,
    preview,
    clip,
  }
}

impl Bench {
  fn bridge(&self) -> MediaBridge<'_> {
    self.window.global::<MediaBridge>()
  }

  fn live_status(&self) -> AudioStatus {
    self.studio.state().output.output_state.audio.status
  }

  /// Playing, slider, time text of the preview pane.
  fn pane(&self) -> (bool, f32, String) {
    let bridge = self.bridge();
    (
      bridge.get_preview_playing(),
      bridge.get_preview_position(),
      bridge.get_preview_time().into(),
    )
  }

  /// Click the button `label` with the mouse.
  fn press(&self, label: &str) {
    let button = ElementHandle::find_by_accessible_label(&self.window, label).next();
    let button = button.expect(label);
    let (at, size) = (button.absolute_position(), button.size());
    let position = LogicalPosition::new(at.x + size.width / 2.0, at.y + size.height / 2.0);
    let left = PointerEventButton::Left;
    for event in [
      WindowEvent::PointerMoved { position },
      WindowEvent::PointerPressed {
        position,
        button: left,
      },
      WindowEvent::PointerReleased {
        position,
        button: left,
      },
    ] {
      self.window.window().dispatch_event(event);
    }
  }
}

#[test]
fn the_live_sound_follows_the_output() {
  let b = open();
  assert_eq!(b.live.status(), Idle);
  b.bridge().invoke_card_double_clicked(0);
  assert_eq!(b.live.told(), (Some("media://a".into()), Playing, false));
  b.studio
    .dispatch(|state, be| state.set_media_item_loop(be, "a", true));
  assert_eq!(b.live.told().1, Playing);
  b.bridge().invoke_card_double_clicked(0);
  assert_eq!(b.live.status(), Paused);
  b.bridge().invoke_card_double_clicked(1);
  assert_eq!(b.live.told().0.as_deref(), Some("media://b"));
  let clear_audio = presenting_ui::state::output::ClearLayerTarget::Audio;
  b.studio
    .dispatch(move |state, be| state.output.clear_layer(be, clear_audio));
  assert_eq!(b.live.status(), Idle);
}

#[test]
fn the_end_of_the_live_sound_takes_the_live_badge_away() {
  let b = open();
  b.bridge().invoke_card_double_clicked(0);
  assert_eq!(b.live_status(), Playing);
  b.live.say(AudioEvent::Ended);
  b.studio.tick();
  assert_eq!((b.live_status(), b.live.status()), (Idle, Idle));
  assert!(b.studio.state().toasts.toasts.is_empty());
}

#[test]
fn a_live_sound_that_fails_says_so_once_and_stops() {
  let b = open();
  b.bridge().invoke_card_double_clicked(0);
  b.live
    .say(AudioEvent::Failed("FFmpeg was not found.".into()));
  b.studio.tick();
  b.studio.tick();
  assert_eq!(b.live_status(), Idle);
  let state = b.studio.state();
  let [toast] = state.toasts.toasts.as_slice() else {
    panic!("{:?}", state.toasts.toasts);
  };
  assert_eq!(toast.title, "Could not play \"Song.mp3\"");
  assert!(
    toast
      .detail
      .as_ref()
      .unwrap()
      .contains("FFmpeg was not found.")
  );
}

#[test]
fn the_preview_plays_beside_the_live_sound() {
  let b = open();
  b.bridge().invoke_card_double_clicked(1);
  b.bridge().invoke_card_clicked(0);
  assert_eq!(b.pane(), (false, 0.0, "0:00".into()));
  assert_eq!(b.bridge().get_preview_length(), 200.0);
  assert_eq!(b.preview.status(), Idle, "selecting is silent");

  let calls = b.backend.calls_to("broadcastOutput").len();
  b.press("Play Audio Preview");
  assert_eq!(b.preview.told(), (Some("media://a".into()), Playing, false));
  assert_eq!(b.live.told().0.as_deref(), Some("media://b"));
  assert_eq!(b.live.status(), Playing);
  b.preview.0.borrow_mut().position = 61.6;
  b.studio.tick();
  assert_eq!(b.pane(), (true, 62.0, "1:02".into()));

  b.press("Pause Audio Preview");
  assert_eq!(b.preview.status(), Paused);
  assert_eq!(b.pane(), (false, 62.0, "1:02".into()));
  assert_eq!(b.backend.calls_to("broadcastOutput").len(), calls);
}

#[test]
fn the_slider_moves_the_preview_in_whole_seconds() {
  let b = open();
  b.bridge().invoke_card_clicked(0);
  for value in [90.2, 90.4, 120.0] {
    b.bridge().invoke_preview_scrubbed(value);
  }
  assert_eq!(b.preview.0.borrow().seeks, [90.0, 120.0]);
  assert_eq!(
    b.preview.status(),
    Paused,
    "moving the slider does not play"
  );
  assert_eq!(b.pane(), (false, 120.0, "2:00".into()));
  b.bridge().invoke_card_clicked(1);
  assert_eq!(
    b.pane(),
    (false, 0.0, "0:00".into()),
    "another sound starts at 0"
  );
  assert_eq!(b.bridge().get_preview_length(), 1.0, "at least a second");
}

#[test]
fn the_slider_follows_the_mouse() {
  let b = open();
  b.bridge().invoke_card_clicked(0);
  b.press("Play Audio Preview");
  let button = ElementHandle::find_by_accessible_label(&b.window, "Pause Audio Preview");
  let at = button.last().unwrap().absolute_position();
  let y = at.y + 17.0;
  let button = PointerEventButton::Left;
  let send = |event| b.window.window().dispatch_event(event);
  let start = LogicalPosition::new(at.x + 80.0, y);
  send(WindowEvent::PointerMoved { position: start });
  send(WindowEvent::PointerPressed {
    position: start,
    button,
  });
  let mut last = b.pane().1;
  for step in 1..=5 {
    let position = LogicalPosition::new(start.x + 10.0 * step as f32, y);
    send(WindowEvent::PointerMoved { position });
    assert!(
      b.pane().1 > last,
      "step {step}: {:?} after {last}",
      b.pane()
    );
    last = b.pane().1;
    b.studio.tick();
  }
  send(WindowEvent::PointerReleased {
    position: LogicalPosition::new(start.x + 50.0, y),
    button,
  });
  assert!(
    last > 90.0 && b.preview.0.borrow().seeks.len() >= 5,
    "{last}"
  );
  assert_eq!(b.preview.status(), Playing);
}

#[test]
fn the_end_of_the_preview_shows_play_again() {
  let b = open();
  b.bridge().invoke_card_clicked(0);
  b.bridge().invoke_preview_play_clicked();
  b.preview.0.borrow_mut().position = 200.0;
  b.preview.say(AudioEvent::Ended);
  b.studio.tick();
  assert_eq!(b.pane(), (false, 200.0, "3:20".into()));
  assert_eq!(b.preview.status(), Paused);
  b.bridge().invoke_preview_play_clicked();
  assert_eq!(b.preview.status(), Playing);

  b.preview
    .say(AudioEvent::Failed("No sound device was found.".into()));
  b.studio.tick();
  assert!(!b.pane().0);
  assert_eq!(b.studio.state().toasts.toasts.len(), 1);
  assert_eq!(b.preview.status(), Idle, "the next Play tries again");
}

#[test]
fn a_video_plays_and_seeks_in_the_pane() {
  let b = open();
  let shown = || b.bridge().get_preview_clip().size().width;
  let frame = || i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(20));
  b.bridge().invoke_card_clicked(2);
  assert_eq!(b.pane(), (false, 0.0, "0:00".into()));
  assert_eq!(b.bridge().get_preview_length(), 75.0);
  assert_eq!(b.clip.player.status(), Idle, "selecting opens no file");

  let calls = b.backend.calls_to("broadcastOutput").len();
  b.clip.is_moving.set(true);
  b.press("Play Video Preview");
  let told = (Some("media://v".into()), Playing, true);
  assert_eq!(
    b.clip.player.told(),
    told,
    "videos loop unless told otherwise"
  );
  assert_eq!(b.preview.status(), Idle);
  assert_eq!(shown(), 0);
  // New pictures and the place show without waiting for the next tick.
  b.clip.picture.set(7);
  b.clip.player.0.borrow_mut().position = 3.0;
  frame();
  assert_eq!((shown(), b.pane()), (7, (true, 3.0, "0:03".into())));
  frame();
  assert_eq!(shown(), 7, "the last picture stays");

  b.press("Pause Video Preview");
  b.clip.is_moving.set(false);
  frame();
  b.clip.picture.set(8);
  frame();
  assert_eq!(shown(), 7, "no timer runs while nothing moves");
  b.bridge().invoke_preview_scrubbed(40.0);
  assert_eq!(b.clip.player.0.borrow().seeks, [40.0]);
  assert_eq!(b.clip.player.status(), Paused);
  assert_eq!((shown(), b.pane()), (8, (false, 40.0, "0:40".into())));
  assert_eq!(b.backend.calls_to("broadcastOutput").len(), calls);

  // Another item: the clip and its picture are gone, and the sound has its own player.
  b.bridge().invoke_card_clicked(0);
  assert_eq!((shown(), b.clip.player.status()), (0, Idle));
  b.press("Play Audio Preview");
  assert_eq!(b.preview.status(), Playing);
  assert_eq!(b.clip.player.status(), Idle);
  b.bridge().invoke_card_clicked(2);
  assert_eq!(b.preview.status(), Idle);
}

#[test]
fn a_video_that_fails_says_so_and_can_be_tried_again() {
  let b = open();
  b.bridge().invoke_card_clicked(2);
  b.press("Play Video Preview");
  let reason = "There is no picture in the file.".to_string();
  b.clip.player.say(AudioEvent::Failed(reason));
  b.studio.tick();
  assert!(!b.pane().0);
  assert_eq!(b.clip.player.status(), Idle);
  let title = b.studio.state().toasts.toasts[0].title.clone();
  assert_eq!(title, "Could not play \"Clip.mp4\"");
  b.press("Play Video Preview");
  assert_eq!(b.clip.player.status(), Playing);
}

#[test]
fn the_preview_stops_when_its_pane_goes_away_and_the_live_sound_does_not() {
  let b = open();
  b.bridge().invoke_card_double_clicked(1);
  let hide: [fn(&Studio); 5] = [
    |s| s.dispatch(|state, be| state.set_bottom_tab(be, BottomBinTabId::Songs)),
    |s| s.dispatch(|state, be| state.set_bottom_bin_collapsed(be, true)),
    |s| s.dispatch(|state, _| state.set_mode(StudioMode::Stage)),
    |s| s.dispatch(|state, _| state.set_preview_media_id(None)),
    |s| s.dispatch(|state, _| state.set_preview_media_id(Some("v".into()))),
  ];
  for (index, hide) in hide.into_iter().enumerate() {
    b.studio.dispatch(|state, be| {
      state.set_mode(StudioMode::Show);
      state.set_bottom_tab(be, BottomBinTabId::Media);
      state.set_preview_media_id(Some("a".into()));
    });
    b.bridge().invoke_preview_play_clicked();
    assert_eq!(b.preview.status(), Playing, "{index}");
    hide(&b.studio);
    assert_eq!(b.preview.status(), Idle, "{index}");
    assert!(!b.pane().0, "{index}");
    assert_eq!(b.live.status(), Playing, "{index}");
  }
}

/// Name, playing, time and length in the player of the live sound; `None` while it is not there.
fn player_row(b: &Bench) -> Option<(String, bool, String, String)> {
  let bridge = b.window.global::<AudioBridge>();
  let button = |label: &str| {
    let mut found = ElementHandle::find_by_accessible_label(&b.window, label);
    found.next().is_some()
  };
  assert_eq!(bridge.get_open(), button("Stop Audio"));
  bridge.get_open().then(|| {
    let playing = bridge.get_playing();
    assert_eq!(playing, button("Pause Audio"));
    assert_eq!(!playing, button("Resume Audio"));
    (
      bridge.get_title().into(),
      playing,
      bridge.get_elapsed().into(),
      bridge.get_total().into(),
    )
  })
}

fn row(
  name: &str,
  playing: bool,
  time: &str,
  length: &str,
) -> Option<(String, bool, String, String)> {
  Some((name.into(), playing, time.into(), length.into()))
}

fn volume(b: &Bench) -> f64 {
  b.live.0.borrow().state.as_ref().unwrap().volume
}

/// `x`, `y`, right and bottom of the element `label`.
fn edges(b: &Bench, label: &str) -> (f32, f32, f32, f32) {
  let found = ElementHandle::find_by_accessible_label(&b.window, label).next();
  let found = found.expect(label);
  let (at, size) = (found.absolute_position(), found.size());
  (at.x, at.y, at.x + size.width, at.y + size.height)
}

#[test]
fn the_player_shows_and_moves_the_live_sound() {
  let b = open();
  assert_eq!(player_row(&b), None);
  b.bridge().invoke_card_double_clicked(0);
  assert_eq!(player_row(&b), row("Song.mp3", true, "00:00", "03:20"));
  b.live.0.borrow_mut().position = 61.5;
  b.studio.tick();
  assert_eq!(player_row(&b), row("Song.mp3", true, "01:01", "03:20"));
  assert_eq!(b.window.global::<AudioBridge>().get_position(), 61.5);
  b.press("Pause Audio");
  assert_eq!(b.live.status(), Paused);
  assert_eq!(player_row(&b), row("Song.mp3", false, "01:01", "03:20"));

  b.press("Seek Audio"); // its middle
  assert_eq!(b.live.0.borrow().seeks, [100.0]);
  assert_eq!(b.live.status(), Paused, "it stays paused");
  assert_eq!(player_row(&b), row("Song.mp3", false, "01:40", "03:20"));
  b.press("Resume Audio");
  assert_eq!(b.live.status(), Playing);
  assert!(b.preview.0.borrow().seeks.is_empty(), "not the preview");

  b.press("Stop Audio");
  assert_eq!((b.live_status(), b.live.status()), (Idle, Idle));
  assert_eq!(player_row(&b), None);
  // A sound that ends by itself takes the player away too.
  b.bridge().invoke_card_double_clicked(1);
  assert!(player_row(&b).is_some());
  b.live.say(AudioEvent::Ended);
  b.studio.tick();
  assert_eq!(player_row(&b), None);
}

#[test]
fn the_player_sets_volume_mute_and_loop_of_the_live_sound() {
  let b = open();
  b.bridge().invoke_card_double_clicked(0);
  b.press("Audio Volume"); // its middle
  assert!((volume(&b) - 0.5).abs() < 0.001, "steps of 5 %");
  b.press("Mute Audio");
  assert_eq!(volume(&b), 0.0);
  assert_eq!(b.window.global::<AudioBridge>().get_volume(), 50.0);
  b.bridge().invoke_card_double_clicked(1);
  assert_eq!(volume(&b), 0.0, "the next sound is muted too");
  b.press("Unmute Audio");
  assert!((volume(&b) - 0.5).abs() < 0.001);
  assert_eq!(b.studio.state().video_volume, 1.0, "not the video's");

  // The loop of a library sound is the saved one, as in the menus.
  let mut saved = item("b", "Bell.wav", "audio", 0.4);
  saved["loop"] = json!(true);
  let snapshot = json!({"collections": [], "items": [saved], "mediaFolder": "C:/media"});
  b.backend.ok("setMediaLoop", snapshot);
  b.press("Loop Audio");
  assert_eq!(b.backend.calls_to("setMediaLoop"), [json!(["b", true])]);
  assert!(b.live.told().2);
  assert!(b.window.global::<AudioBridge>().get_looping());
}

#[test]
fn a_locked_output_keeps_the_sound_playing_or_paused() {
  let b = open();
  b.bridge().invoke_card_double_clicked(0);
  b.studio.dispatch(|state, _| state.output_locked = true);
  b.press("Pause Audio");
  assert_eq!(b.live.status(), Playing);
  let message = b.studio.state().status_message.clone();
  assert_eq!(message, "Output locked \u{2014} unlock to change audio");
}

/// A service with a video and a sound that is not in the library.
fn open_service() -> Bench {
  let b = open();
  let plan = json!({
    "schemaVersion": 1, "id": "p", "slug": "p", "name": "Sunday", "createdAt": "", "updatedAt": "",
    "items": [
      { "id": "v", "kind": "media", "title": "Baptism", "mediaKind": "video", "mediaId": "v", "mediaSrc": "media://v" },
      { "id": "s", "kind": "audio", "title": "Walk-in", "mediaKind": "audio", "mediaSrc": "media://walk" }
    ]
  });
  b.studio.dispatch(move |state, be| {
    state.active_playlist = Some(serde_json::from_value(plan).unwrap());
    state.select_service_item(be, "v", true);
    state.select_service_item(be, "s", true);
    state.toasts.clear_toasts();
  });
  b.window.show().unwrap();
  b
}

#[test]
fn the_player_stands_under_the_player_of_a_video() {
  let b = open_service();
  assert_eq!(player_row(&b), row("Walk-in", true, "00:00", "--:--"));
  let (left, top, right, bottom) = edges(&b, "Stop Audio");
  assert!(edges(&b, "Seek").3 <= top, "under the video's row");
  assert!(
    left > 260.0 && right < 1100.0,
    "in the center: {left} {right}"
  );
  assert!(bottom < 640.0, "above the bottom bin: {bottom}");
  b.press("Seek Audio");
  assert!(
    b.live.0.borrow().seeks.is_empty(),
    "the length is not known"
  );
  b.press("Loop Audio");
  assert!(b.live.told().2);
  assert!(
    b.backend.calls_to("setMediaLoop").is_empty(),
    "nothing to save"
  );
  b.press("Pause Audio");
  b.press("Stop Audio");
  let video = b.studio.state().output.output_state.video_playback.clone();
  assert!(video.flatten().is_some(), "the video goes on");
}

#[test]
fn the_keys_reach_the_video_after_a_click_in_the_player() {
  let b = open_service();
  let window = b.window.window();
  window.dispatch_event(WindowEvent::WindowActiveChanged(true));
  for label in ["Pause Audio", "Mute Audio", "Loop Audio", "Stop Audio"] {
    // The sound plays: at first by itself, then as the item after the video.
    b.studio
      .dispatch(|state, be| state.select_service_item(be, "v", true));
    b.press(label);
    let text = SharedString::from(Key::DownArrow);
    window.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
    window.dispatch_event(WindowEvent::KeyReleased { text });
    let state = b.studio.state();
    let selected = state.active_service_item_id.as_deref();
    assert_eq!(selected, Some("s"), "{label}: on to the next item");
    let video = state.output.output_state.video_playback.clone();
    assert!(video.flatten().is_none(), "{label}");
  }
}

#[test]
fn a_narrow_center_panel_keeps_every_button_of_the_player() {
  let b = open_service();
  b.window.set_left_col_width(700.0);
  assert_eq!(player_row(&b), row("Walk-in", true, "00:00", "--:--"));
  let end = 1440.0 - b.window.get_right_col_width();
  let labels = [
    "Pause Audio",
    "Seek Audio",
    "Loop Audio",
    "Mute Audio",
    "Stop Audio",
  ];
  let mut before = 700.0;
  for label in labels {
    let (left, _, right, _) = edges(&b, label);
    assert!(
      left >= before && right > left && right <= end,
      "{label}: {left} {right}"
    );
    before = right;
  }
}
