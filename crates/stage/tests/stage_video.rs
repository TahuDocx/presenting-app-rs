//! Moving video backgrounds with a fake reader. Time comes from the test.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use presenting_core::stage_host::{StageFrame, StageRenderHost};
use presenting_core::types::{
  BackgroundKind, BackgroundSpec, LayoutElementType, OutputState, ShowState,
};
use presenting_core::video::{VideoFrame, VideoInfo, VideoOpener, VideoReader, VideoRequest};
use presenting_stage::media::PictureSource;
use presenting_stage::renderer::StageRenderer;
use serde_json::Value;

const WIDTH: u32 = 480;

/// What the reader was asked for, and how many files are open.
#[derive(Default)]
struct Log {
  asked: Mutex<Vec<VideoRequest>>,
  open: AtomicUsize,
}

/// 10 pictures per second: green 200, 201, 202 ... for `green`, blue for `blue`. Ends after 3 pictures
/// unless it loops.
struct Fake {
  log: Arc<Log>,
  request: VideoRequest,
  next: u8,
}

impl VideoReader for Fake {
  fn info(&self) -> VideoInfo {
    VideoInfo {
      frames_per_sec: 10.0,
      duration_sec: Some(0.3),
    }
  }

  fn next_frame(&mut self) -> Option<VideoFrame> {
    if self.next == 3 && !self.request.is_looping {
      return None;
    }
    let bright = 200 + self.next % 3;
    self.next += 1;
    let pixel = if self.request.src == "blue" {
      [0, 0, bright, 255]
    } else {
      [0, bright, 0, 255]
    };
    Some(VideoFrame {
      width: 32,
      height: 18,
      rgba: pixel.repeat(32 * 18),
    })
  }
}

impl Drop for Fake {
  fn drop(&mut self) {
    self.log.open.fetch_sub(1, Ordering::SeqCst);
  }
}

fn renderer() -> (StageRenderer, Arc<Log>) {
  let log = Arc::new(Log::default());
  let shared = Arc::clone(&log);
  let opener: VideoOpener = Arc::new(move |request| {
    shared.asked.lock().unwrap().push(request.clone());
    if request.src == "gone" {
      return Err("no such file".to_string());
    }
    shared.open.fetch_add(1, Ordering::SeqCst);
    Ok(Box::new(Fake {
      log: Arc::clone(&shared),
      request: request.clone(),
      next: (request.start_sec * 10.0).round() as u8,
    }))
  });
  let stills = Arc::new(|_: &str, _: PictureSource| None);
  (StageRenderer::with_loader(stills).with_videos(opener), log)
}

/// The song scene with a 300 ms fade over the video `src`.
fn scene(src: Option<&str>, is_looping: bool) -> OutputState {
  let scenes: Vec<Value> = serde_json::from_str(include_str!("fixtures/text_scenes.json")).unwrap();
  let song = scenes.iter().find(|scene| scene["name"] == "song").unwrap();
  let mut state = song["state"].clone();
  state["template"]["transition"] = serde_json::json!({ "type": "fade", "durationMs": 300 });
  let mut state: OutputState = serde_json::from_value(state).unwrap();
  state.background = src.map(|src| BackgroundSpec {
    kind: BackgroundKind::Video,
    src: src.to_string(),
    fit: None,
    muted: None,
    loop_playback: Some(is_looping),
  });
  state
}

/// Red, green and blue of a corner without text.
fn corner(frame: &StageFrame) -> [u8; 3] {
  let at = ((10 * frame.width + 10) * 4) as usize;
  [frame.rgba[at], frame.rgba[at + 1], frame.rgba[at + 2]]
}

/// Waits until the workers have the next pictures ready.
fn settle(stage: &StageRenderer) {
  let limit = Instant::now() + Duration::from_secs(20);
  while stage.is_loading() {
    assert!(Instant::now() < limit, "the workers never got ready");
    std::thread::sleep(Duration::from_millis(1));
  }
}

/// The corner at `now`; the workers are ready before and after it.
fn at(stage: &mut StageRenderer, now: i64) -> [u8; 3] {
  settle(stage);
  let color = corner(&stage.render(now, WIDTH));
  settle(stage);
  color
}

fn wait_for_open(log: &Log, count: usize) {
  let limit = Instant::now() + Duration::from_secs(5);
  while log.open.load(Ordering::SeqCst) != count {
    assert!(Instant::now() < limit, "{count} files were never open");
    std::thread::sleep(Duration::from_millis(5));
  }
}

#[test]
fn stage_video_moves_and_loops_under_the_lyrics() {
  let (mut stage, log) = renderer();
  stage.set_state(&scene(Some("green"), true));
  assert!(!stage.is_playing(), "nothing was drawn yet");
  stage.render(0, WIDTH);
  assert!(stage.is_playing());
  // The video starts at the first frame that has a picture. A quick worker has it in the frame above already,
  // so this one is drawn at the same time.
  assert_eq!(at(&mut stage, 0), [0, 200, 0]);
  assert!(!stage.needs_frame(50), "the same picture still shows");
  assert!(stage.needs_frame(100));
  let seen: Vec<u8> = (1..12).map(|n| at(&mut stage, n * 100)[1]).collect();
  assert_eq!(
    seen,
    [201, 202, 200, 201, 202, 200, 201, 202, 200, 201, 202]
  );
  let asked = log.asked.lock().unwrap().clone();
  let [request] = asked.as_slice() else {
    panic!("{asked:?}");
  };
  assert_eq!((request.width, request.is_looping), (640, true));

  // Another slide over the same background: the video goes on.
  let mut next = scene(Some("green"), true);
  next.content.lines = vec!["Another line".to_string()];
  stage.set_state(&next);
  assert_eq!(at(&mut stage, 1200), [0, 200, 0]);
  assert_eq!(log.asked.lock().unwrap().len(), 1);
}

#[test]
fn stage_video_without_a_loop_keeps_its_last_picture() {
  let (mut stage, log) = renderer();
  stage.set_state(&scene(Some("green"), false));
  stage.render(0, WIDTH);
  for now in [0, 100, 200] {
    at(&mut stage, now);
  }
  assert_eq!(at(&mut stage, 300), [0, 202, 0]);
  assert!(!stage.is_playing());
  assert!(!stage.needs_frame(5000));
  wait_for_open(&log, 0);
}

#[test]
fn stage_video_fades_in_when_its_first_picture_is_there() {
  let (mut stage, log) = renderer();
  stage.set_state(&scene(Some("green"), true));
  stage.render(0, WIDTH);
  at(&mut stage, 0);
  stage.set_state(&scene(Some("blue"), true));
  let first = stage.render(100, WIDTH);
  let [_, green, blue] = corner(&first);
  assert!(
    green >= 199 && blue == 0,
    "the old video stays: {green} {blue}"
  );
  at(&mut stage, 200); // the first picture of `blue` is there: the fade begins
  let [_, green, blue] = at(&mut stage, 300);
  assert!(green > 40 && blue > 40, "{green} {blue}");
  // Both moved on during the fade, and the old one is closed after it.
  let [_, green, blue] = at(&mut stage, 600);
  assert!(green == 0 && blue >= 200, "{green} {blue}");
  at(&mut stage, 700);
  wait_for_open(&log, 1);

  stage.set_state(&scene(None, true));
  stage.render(800, WIDTH);
  stage.render(1200, WIDTH);
  assert_eq!(at(&mut stage, 1300), [0, 0, 0]);
  wait_for_open(&log, 0);
  assert!(!stage.is_playing());
}

#[test]
fn stage_video_is_read_again_for_a_wider_frame_only() {
  let (mut stage, log) = renderer();
  stage.set_state(&scene(Some("green"), true));
  stage.render(0, WIDTH);
  at(&mut stage, 0);
  at(&mut stage, 100);
  stage.render(110, 1000);
  assert_eq!(corner(&stage.render(120, 1000)), [0, 201, 0], "no gap");
  stage.render(130, 300);
  settle(&stage);
  let asked = log.asked.lock().unwrap().clone();
  let widths: Vec<_> = asked.iter().map(|request| request.width).collect();
  assert_eq!(widths, [640, 1280]);
  assert!((asked[1].start_sec - 0.1).abs() < 1e-9, "{asked:?}");
}

#[test]
fn stage_video_goes_on_when_its_loop_is_switched() {
  let (mut stage, log) = renderer();
  stage.set_state(&scene(Some("green"), true));
  stage.render(0, WIDTH);
  at(&mut stage, 0);
  assert_eq!(at(&mut stage, 100), [0, 201, 0]);
  stage.set_state(&scene(Some("green"), false));
  // No fade and no start from the beginning; then it stops at its end.
  for (now, bright) in [(110, 201), (120, 201), (220, 202), (320, 202), (900, 202)] {
    assert_eq!(at(&mut stage, now), [0, bright, 0], "{now}");
  }
  assert!(!stage.is_playing());
  let asked = log.asked.lock().unwrap().clone();
  assert_eq!(asked.len(), 2);
  assert!((asked[1].start_sec - 0.1).abs() < 1e-9 && !asked[1].is_looping);

  // Switched on again after the end: it starts again.
  stage.set_state(&scene(Some("green"), true));
  assert_eq!(at(&mut stage, 1000), [0, 202, 0], "no black in between");
  assert_eq!(at(&mut stage, 1010), [0, 200, 0]);
  assert_eq!(at(&mut stage, 1110), [0, 201, 0]);
}

#[test]
fn stage_video_moves_inside_a_slide() {
  for is_background in [true, false] {
    let (mut stage, log) = renderer();
    let mut state = scene(None, true);
    let element = &mut state.template.elements[0];
    element.element_type = LayoutElementType::Media;
    element.is_background = Some(is_background);
    element.src = Some("green".to_string());
    (element.x, element.y, element.w, element.h) = (0.0, 0.0, 1.0, 1.0);
    stage.set_state(&state);
    stage.render(0, WIDTH);
    let seen: Vec<u8> = (0..4).map(|n| at(&mut stage, n * 100)[1]).collect();
    assert_eq!(seen, [200, 201, 202, 200], "background: {is_background}");
    assert_eq!(log.asked.lock().unwrap().len(), 1);
  }
}

#[test]
fn stage_video_that_fails_shows_the_dark_area_and_is_tried_again() {
  let (mut stage, log) = renderer();
  stage.set_state(&scene(Some("gone"), true));
  stage.render(0, WIDTH);
  assert_eq!(at(&mut stage, 10), [0x14, 0x12, 0x0F]);
  assert!(!stage.is_playing());
  at(&mut stage, 20);
  assert_eq!(log.asked.lock().unwrap().len(), 1, "not in every frame");
  stage.set_state(&scene(None, true));
  at(&mut stage, 1000);
  at(&mut stage, 1500);
  stage.set_state(&scene(Some("gone"), true));
  at(&mut stage, 2000);
  assert_eq!(log.asked.lock().unwrap().len(), 2);
}

#[test]
fn stage_video_goes_on_under_black_and_never_plays_in_thumbnails() {
  let (mut stage, log) = renderer();
  let state = scene(Some("green"), true);
  stage.render_thumbnail(&state, 200);
  assert!(log.asked.lock().unwrap().is_empty());
  stage.set_state(&state);
  stage.render(0, WIDTH);
  at(&mut stage, 0);
  let mut black = state.clone();
  black.show_state = ShowState::Black;
  stage.set_state(&black);
  at(&mut stage, 100);
  assert_eq!(at(&mut stage, 500), [0, 0, 0]);
  stage.set_state(&state);
  at(&mut stage, 600);
  assert!(at(&mut stage, 1000)[1] >= 200);
  assert_eq!(log.asked.lock().unwrap().len(), 1);
}
