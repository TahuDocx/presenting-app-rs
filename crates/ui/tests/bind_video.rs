//! The service video on `ControlState`: its sound, which is the clock, and the player panel in place of the
//! slides (React `VideoPlaybackHost.tsx`, `VideoPlayerPanel.tsx`).
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use i_slint_backend_testing::{ElementHandle, mock_elapsed_time};
use presenting_core::audio::{AudioEvent, AudioPlayer};
use presenting_core::stage_host::{StageFrame, StageRenderHost, Thumbnail, WallClock};
use presenting_core::types::{AudioState, AudioStatus, OutputState, VideoPlaybackState};
use presenting_core::types::{ShowState, VideoPlaybackStatus};
use presenting_ui::bind::Studio;
use presenting_ui::state::control::ControlState;
use presenting_ui::{ControlWindow, VideoBridge};
use serde_json::json;
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, LogicalSize};
use support::FakeBackend;

use AudioStatus::{Idle, Paused, Playing};

const T: i64 = 1_766_200_000_000;

thread_local! {
  static NOW: Cell<i64> = const { Cell::new(T) };
}

/// What the fake sound player was told, and what it says.
#[derive(Default)]
struct Fake {
  state: Option<AudioState>,
  seeks: Vec<f64>,
  position: f64,
  length: Option<f64>,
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

  fn duration_sec(&self) -> Option<f64> {
    self.0.borrow().length
  }
}

/// A renderer that notes the widths of its frames and the states of its still pictures.
#[derive(Clone, Default)]
struct FakeStage {
  frames: Rc<RefCell<Vec<u32>>>,
  stills: Rc<RefCell<Vec<OutputState>>>,
  is_stale: Rc<Cell<bool>>,
  /// The service video it was given last.
  video: Rc<RefCell<Option<VideoPlaybackState>>>,
}

impl StageRenderHost for FakeStage {
  fn set_state(&mut self, state: &OutputState) {
    self.is_stale.set(true);
    *self.video.borrow_mut() = state.video_playback.clone().flatten();
  }

  fn set_clock(&mut self, _clock: WallClock) {}

  fn needs_frame(&self, _now_ms: i64) -> bool {
    self.is_stale.get()
  }

  fn render(&mut self, _now_ms: i64, width: u32) -> StageFrame {
    self.is_stale.set(false);
    self.frames.borrow_mut().push(width);
    StageFrame::black(width)
  }

  fn render_thumbnail(&mut self, state: &OutputState, width: u32) -> Thumbnail {
    self.stills.borrow_mut().push(state.clone());
    Thumbnail {
      frame: StageFrame::black(width),
      is_complete: true,
    }
  }
}

struct Bench {
  window: ControlWindow,
  studio: Rc<Studio>,
  sound: FakePlayer,
  stage: FakeStage,
  backend: Arc<FakeBackend>,
}

/// A service with a video, an image and a video that is gone; the first is selected, not live.
fn open() -> Bench {
  i_slint_backend_testing::init_no_event_loop();
  NOW.set(T);
  let backend = Arc::new(FakeBackend::new());
  let window = ControlWindow::new().unwrap();
  window.window().set_size(LogicalSize::new(1440.0, 900.0));
  let studio = Studio::new(&window, backend.clone());
  studio.set_clock(|| NOW.get());
  let (sound, stage) = (FakePlayer::default(), FakeStage::default());
  studio.set_stage(Box::new(stage.clone()));
  studio.set_video_sound(Box::new(sound.clone()));
  window.show().unwrap();
  let media = |id: &str, missing: bool| {
    json!({
      "id": id, "name": format!("{id}.mp4"), "filePath": format!("C:/{id}.mp4"),
      "mediaUrl": format!("media://{id}"), "kind": "video", "collections": [], "sizeBytes": 0,
      "codecStatus": "native", "isOutsideMediaFolder": false, "missingOnDisk": missing, "addedAt": ""
    })
  };
  let row = |id: &str, title: &str, kind: &str| {
    json!({ "id": id, "kind": "media", "title": title, "mediaKind": kind, "mediaId": id,
      "mediaSrc": format!("media://{id}") })
  };
  let library = json!([media("clip", false), media("gone", true)]);
  let playlist = json!({
    "schemaVersion": 1, "id": "p", "slug": "p", "name": "Sunday", "createdAt": "", "updatedAt": "",
    "items": [row("clip", "Baptism", "video"), row("pic", "Poster", "image"), row("gone", "Lost", "video")]
  });
  studio.dispatch(move |state, be| {
    state.active_deck = None;
    state.media_items = serde_json::from_value(library).unwrap();
    state.active_playlist = Some(serde_json::from_value(playlist).unwrap());
    state.select_service_item(be, "clip", false);
    state.toasts.clear_toasts();
  });
  Bench {
    window,
    studio,
    sound,
    stage,
    backend,
  }
}

impl Bench {
  fn bridge(&self) -> VideoBridge<'_> {
    self.window.global::<VideoBridge>()
  }

  fn live(&self) -> Option<VideoPlaybackState> {
    let state = self.studio.state();
    state.output.output_state.video_playback.clone().flatten()
  }

  /// Source, status, volume and loop the sound player was told last.
  fn told(&self) -> (Option<String>, AudioStatus, f64, bool) {
    let state = self.sound.0.borrow().state.clone().unwrap();
    let looping = state.loop_playback == Some(true);
    (state.src, state.status, state.volume, looping)
  }

  /// Let the clock and Slint's timers go on.
  fn wait(&self, ms: u32) {
    NOW.set(NOW.get() + i64::from(ms));
    mock_elapsed_time(Duration::from_millis(u64::from(ms)));
  }

  /// `ms` pass; the sound goes on by the same time and the app looks at it.
  fn play(&self, ms: u32) {
    self.sound.0.borrow_mut().position += f64::from(ms) / 1000.0;
    self.wait(ms);
    self.studio.tick();
  }

  fn button(&self, label: &str) -> Option<ElementHandle> {
    ElementHandle::find_by_accessible_label(&self.window, label).next()
  }

  fn press(&self, label: &str) {
    let button = self.button(label).expect(label);
    self.press_at(&button, 0.5);
  }

  /// Click at a share of the element's width.
  fn press_at(&self, element: &ElementHandle, share: f32) {
    let (at, size) = (element.absolute_position(), element.size());
    let position = LogicalPosition::new(at.x + size.width * share, at.y + size.height / 2.0);
    let button = PointerEventButton::Left;
    for event in [
      WindowEvent::PointerMoved { position },
      WindowEvent::PointerPressed { position, button },
      WindowEvent::PointerReleased { position, button },
    ] {
      self.window.window().dispatch_event(event);
    }
  }

  /// Present the video and let it play for a quarter of a second; it is 60 s long.
  fn present(&self) {
    self.press("Present");
    self.sound.0.borrow_mut().length = Some(60.0);
    self.play(250);
  }
}

#[test]
fn the_sound_does_what_the_live_video_says() {
  let b = open();
  assert_eq!(b.told().1, Idle, "selected, not live: no sound");
  b.press("Present");
  assert_eq!(b.told(), (Some("media://clip".into()), Playing, 1.0, false));
  b.sound.0.borrow_mut().length = Some(60.0);
  b.studio.tick();
  assert_eq!(b.live().unwrap().duration_sec, 60.0);
  b.studio.dispatch(|state, be| {
    state.video_set_volume(be, 0.4);
    state.video_set_loop(be, true);
  });
  assert_eq!(b.told(), (Some("media://clip".into()), Playing, 0.4, true));
  b.studio
    .dispatch(|state, be| state.video_set_muted(be, true));
  assert_eq!(b.told().2, 0.0);
  b.studio.dispatch(|state, be| state.video_pause(be));
  assert_eq!(b.told().1, Paused);
  assert!(
    b.sound.0.borrow().seeks.is_empty(),
    "nobody asked for another place"
  );
  b.studio.dispatch(|state, be| state.video_seek(be, 12.5));
  b.studio.dispatch(|state, be| state.video_play(be));
  assert_eq!(b.sound.0.borrow().seeks, [12.5], "once");
  // The same video from the start.
  b.studio.dispatch(|state, be| {
    let item = state.active_playlist.as_ref().unwrap().items[0].clone();
    state.video_present(be, &item);
  });
  assert_eq!(b.sound.0.borrow().seeks, [12.5, 0.0]);
  b.studio.dispatch(|state, be| state.video_stop(be));
  assert_eq!((b.told().0, b.told().1), (None, Idle));
}

#[test]
fn the_published_clock_follows_the_sound() {
  let b = open();
  b.press("Present");
  // The sound needs 180 ms to begin; the app looks often until then.
  b.wait(180);
  assert_eq!(b.live().unwrap().sent_at, T as f64, "nothing is known yet");
  b.sound.0.borrow_mut().position = 0.01;
  b.wait(20);
  let video = b.live().unwrap();
  assert_eq!(
    (video.position_sec, video.sent_at),
    (0.01, (T + 200) as f64)
  );
  assert_eq!(b.sound.0.borrow().seeks.len(), 0, "a correction is no jump");

  let rev = b.studio.state().output.output_state.rev;
  for _ in 0..8 {
    b.play(250);
  }
  assert_eq!(
    b.studio.state().output.output_state.rev,
    rev,
    "in step: no news"
  );
  // 60 ms behind after a hiccup.
  b.wait(60);
  for _ in 0..4 {
    b.play(250);
  }
  let video = b.live().unwrap();
  assert!((video.position_sec - 3.01).abs() < 0.3, "{video:?}");
  let now_sec = (NOW.get() as f64 - video.sent_at) / 1000.0 + video.position_sec;
  let heard = b.sound.0.borrow().position;
  assert!((now_sec - heard).abs() < 0.005, "{now_sec} {heard}");
}

#[test]
fn the_picture_waits_for_the_sound() {
  let b = open();
  let drawn = || {
    let video = b.stage.video.borrow();
    let video = video.as_ref().expect("a video on the stage");
    (video.status, video.position_sec)
  };
  b.press("Present");
  b.wait(300);
  assert_eq!(drawn(), (VideoPlaybackStatus::Paused, 0.0));
  assert_eq!(b.live().unwrap().status, VideoPlaybackStatus::Playing);
  b.sound.0.borrow_mut().position = 0.02;
  b.wait(16);
  assert_eq!(drawn(), (VideoPlaybackStatus::Playing, 0.02));

  // The sound of another place begins at once: no correction is needed, and the picture goes on too.
  b.studio.dispatch(|state, be| state.video_seek(be, 30.0));
  assert_eq!(drawn(), (VideoPlaybackStatus::Paused, 30.0));
  b.sound.0.borrow_mut().position = 30.016;
  b.wait(16);
  assert_eq!(drawn(), (VideoPlaybackStatus::Playing, 30.0));
}

#[test]
fn a_loop_passes_the_end_without_a_correction() {
  let b = open();
  b.press("Present");
  b.sound.0.borrow_mut().length = Some(2.0);
  b.play(250);
  b.studio
    .dispatch(|state, be| state.video_set_loop(be, true));
  let rev = b.studio.state().output.output_state.rev;
  for _ in 0..20 {
    b.play(250);
    let mut sound = b.sound.0.borrow_mut();
    sound.position %= 2.0;
  }
  assert_eq!(b.studio.state().output.output_state.rev, rev);
}

#[test]
fn the_end_and_a_failure_are_told() {
  let b = open();
  b.present();
  b.sound.0.borrow_mut().event = Some(AudioEvent::Ended);
  b.studio.tick();
  assert_eq!(b.live().unwrap().status, VideoPlaybackStatus::Ended);
  assert!(b.button("Replay").is_some() && b.button("Pause").is_none());
  assert_eq!(b.bridge().get_badge(), "Ended");
  assert_eq!(b.bridge().get_elapsed(), "01:00");
  b.press("Replay");
  assert_eq!(b.live().unwrap().status, VideoPlaybackStatus::Playing);
  assert_eq!(b.sound.0.borrow().seeks, [0.0]);
  assert_eq!(b.bridge().get_elapsed(), "00:00");

  b.sound.0.borrow_mut().event = Some(AudioEvent::Failed("no such file".into()));
  b.studio.tick();
  assert_eq!(b.live(), None);
  assert_eq!(b.bridge().get_error(), "Video could not be played");
  assert!(b.button("Present").is_none() && b.button("Loop").is_none());
  let state = b.studio.state();
  let toast = format!("{:?}", state.toasts);
  assert!(
    toast.contains("Baptism") && toast.contains("no such file"),
    "{toast}"
  );
}

#[test]
fn the_player_takes_the_place_of_the_slides() {
  let b = open();
  assert!(b.bridge().get_open());
  assert_eq!(b.bridge().get_title(), "Baptism");
  assert_eq!(b.bridge().get_badge(), "");
  assert!(
    b.button("+ Quick Slide").is_none(),
    "no slides behind the player"
  );
  assert!(b.live().is_none(), "nothing goes live by itself");
  for label in ["Play", "Loop", "Mute"] {
    b.press(label);
  }
  assert!(b.live().is_none(), "the buttons are off");
  let revision = b.bridge().get_poster_revision();
  assert!(revision > 0, "the picture is asked for");
  let poster = b.bridge().invoke_poster(400.0, revision); // the headless window draws nothing
  assert_eq!(poster.size().width, 400);
  let still = b
    .stage
    .stills
    .borrow()
    .last()
    .cloned()
    .expect("the first picture");
  let video = still.video_playback.flatten().unwrap();
  assert_eq!(
    (video.src.as_str(), video.status),
    ("media://clip", VideoPlaybackStatus::Paused)
  );
  assert_eq!(still.show_state, ShowState::Program);

  let before = *b.stage.frames.borrow().last().unwrap();
  b.present();
  assert_eq!(b.bridge().get_badge(), "Live");
  let wide = *b.stage.frames.borrow().last().unwrap();
  assert!(
    wide > before,
    "drawn for the larger picture: {before} {wide}"
  );
  assert!(b.button("Present").is_none());

  // One click on an image only previews it; presented, it takes the place of the video.
  b.studio
    .dispatch(|state, be| state.select_service_item(be, "pic", false));
  assert!(b.bridge().get_open());
  assert_eq!(
    (b.bridge().get_badge(), b.told().1),
    ("Live".into(), Playing)
  );
  b.studio
    .dispatch(|state, be| state.select_service_item(be, "pic", true));
  assert!(!b.bridge().get_open());
  assert!(b.button("+ Quick Slide").is_some());
  assert_eq!(b.told().1, Idle);
  assert_eq!(*b.stage.frames.borrow().last().unwrap(), before);
}

#[test]
fn the_buttons_and_sliders_work_while_it_is_live() {
  let b = open();
  b.present();
  assert_eq!(
    (b.bridge().get_elapsed(), b.bridge().get_total()),
    ("00:00".into(), "01:00".into())
  );
  for _ in 0..8 {
    b.play(250);
  }
  assert_eq!(b.bridge().get_elapsed(), "00:02");
  assert!((b.bridge().get_position() - 2.25).abs() < 0.05);
  b.press("Pause");
  assert_eq!(b.live().unwrap().status, VideoPlaybackStatus::Paused);
  b.press("Play");
  assert_eq!(b.live().unwrap().status, VideoPlaybackStatus::Playing);
  b.press("Loop");
  assert!(b.live().unwrap().loop_playback);
  b.press("Loop");
  assert!(!b.live().unwrap().loop_playback);
  b.press("Mute");
  assert!(b.live().unwrap().muted);
  b.press("Unmute");
  assert!(!b.live().unwrap().muted);

  let seek = b.button("Seek").unwrap();
  b.press_at(&seek, 0.5);
  b.wait(50);
  let video = b.live().unwrap();
  assert!((video.position_sec - 30.0).abs() < 0.5, "{video:?}");
  assert_eq!(b.bridge().get_elapsed(), "00:30");
  let volume = b.button("Volume").unwrap();
  b.press_at(&volume, 0.5);
  let heard = b.live().unwrap().volume;
  assert!((heard - 0.5).abs() < 0.001, "steps of 5 %: {heard}");

  assert!(b.button("Next Item").is_none(), "user, 2026-12-29");
  b.studio.dispatch(ControlState::video_advance_item);
  assert_eq!(
    b.studio.state().active_service_item_id.as_deref(),
    Some("pic")
  );
  assert!(b.live().is_none());
}

#[test]
fn a_dragged_seek_bar_asks_only_for_the_newest_place() {
  let b = open();
  b.present();
  let seek = b.button("Seek").unwrap();
  let (at, size) = (seek.absolute_position(), seek.size());
  let place =
    |share: f32| LogicalPosition::new(at.x + size.width * share, at.y + size.height / 2.0);
  let button = PointerEventButton::Left;
  let position = place(0.2);
  b.window
    .window()
    .dispatch_event(WindowEvent::PointerPressed { position, button });
  for step in 0..=30 {
    let position = place(0.2 + step as f32 / 50.0);
    b.window
      .window()
      .dispatch_event(WindowEvent::PointerMoved { position });
  }
  b.window
    .window()
    .dispatch_event(WindowEvent::PointerReleased {
      position: place(0.8),
      button,
    });
  b.wait(50);
  let seeks = b.sound.0.borrow().seeks.clone();
  assert!(seeks.len() <= 2, "{seeks:?}");
  assert!((seeks.last().unwrap() - 48.0).abs() < 1.0, "{seeks:?}");
}

#[test]
fn a_video_that_is_gone_says_so_when_it_is_presented() {
  let b = open();
  b.studio
    .dispatch(|state, be| state.select_service_item(be, "gone", false));
  assert!(b.bridge().get_open());
  b.press("Present");
  assert_eq!(b.bridge().get_error(), "Video file is missing: Lost");
  assert!(b.live().is_none() && b.told().1 == Idle);
}

#[test]
fn another_video_can_be_looked_at_and_the_live_one_shows_its_time_again() {
  let b = open();
  b.present();
  b.play(3000);
  let live = b.live();
  b.studio
    .dispatch(|state, be| state.select_service_item(be, "gone", false));
  assert_eq!(b.live(), live, "it goes on");
  let bridge = b.bridge();
  assert_eq!(
    (bridge.get_title(), bridge.get_badge()),
    ("Lost".into(), "".into())
  );
  assert_eq!(bridge.get_elapsed(), "00:00");
  assert!(b.button("Present").is_some());
  let volume = b.button("Volume").unwrap();
  b.press_at(&volume, 0.5);
  assert_eq!(b.live(), live, "the slider is not for the live video");
  b.play(2000);
  b.studio
    .dispatch(|state, be| state.select_service_item(be, "clip", false));
  assert_eq!(bridge.get_badge(), "Live");
  assert_eq!(bridge.get_elapsed(), "00:05");
  assert!(b.button("Present").is_none());

  // A failure is told with the name of the live video, not in the player of the other one.
  b.studio
    .dispatch(|state, be| state.select_service_item(be, "gone", false));
  b.sound.0.borrow_mut().event = Some(AudioEvent::Failed("disk is gone".into()));
  b.studio.tick();
  assert_eq!((b.live(), bridge.get_error()), (None, "".into()));
  let toast = format!("{:?}", b.studio.state().toasts);
  assert!(toast.contains("Baptism"), "{toast}");
}

#[test]
fn a_song_of_the_library_can_be_looked_at_over_the_player() {
  let b = open();
  b.present();
  let live = b.live();
  let song = json!({
    "schemaVersion": 1, "slug": "grace", "title": "Grace", "tags": [], "collections": [], "lyricsRaw": "",
    "sections": [{ "id": "s", "label": "Verse 1", "type": "verse",
      "slides": [{ "id": "1", "lines": ["Amazing grace"] }] }]
  });
  b.backend.ok("readSong", song);
  b.studio
    .dispatch(|state, be| state.select_song(be, "grace", false));
  assert!(!b.bridge().get_open(), "its slides show");
  assert!(b.button("+ Quick Slide").is_some());
  assert_eq!(b.live(), live);
  assert_eq!(b.told().1, Playing);
  b.studio
    .dispatch(|state, be| state.select_service_item(be, "clip", false));
  assert!(b.bridge().get_open());
  assert_eq!(b.bridge().get_badge(), "Live");
}
