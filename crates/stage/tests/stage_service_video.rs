//! The live service video on the stage: over background and lyrics, under message, overlays and covers.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;
use std::time::{Duration, Instant};

use presenting_core::stage_host::{StageFrame, StageRenderHost, WallClock};
use presenting_core::types::{
  BackgroundKind, BackgroundSpec, OutputState, ShowState, TransitionKind, VideoPlaybackStatus,
};
use presenting_core::video::{VideoFrame, VideoInfo, VideoOpener, VideoReader};
use presenting_core::video_sync::start_playback;
use presenting_stage::dissolve::ease_out;
use presenting_stage::media::PictureSource;
use presenting_stage::renderer::StageRenderer;
use serde_json::Value;
use skia_safe::{Color, EncodedImageFormat, surfaces};

const WIDTH: u32 = 480;

/// A tall video, 10 pictures a second, 3 s long: 100, 101, 102 ... in green, or in blue.
struct Fake {
  next: u8,
  is_blue: bool,
}

impl VideoReader for Fake {
  fn info(&self) -> VideoInfo {
    VideoInfo {
      frames_per_sec: 10.0,
      duration_sec: Some(3.0),
    }
  }

  fn next_frame(&mut self) -> Option<VideoFrame> {
    let light = 100 + self.next;
    self.next += 1;
    let (green, blue) = if self.is_blue { (0, light) } else { (light, 0) };
    (light < 130).then(|| VideoFrame {
      width: 18,
      height: 32,
      rgba: [0, green, blue, 255].repeat(18 * 32),
    })
  }
}

/// A renderer with moving videos; every still picture is plain white, `red` is a red picture.
fn renderer() -> StageRenderer {
  let opener: VideoOpener = Arc::new(|request| {
    if request.src == "gone" {
      return Err("no such file".to_string());
    }
    Ok(Box::new(Fake {
      next: (request.start_sec * 10.0).round() as u8,
      is_blue: request.src == "blue",
    }))
  });
  let stills = Arc::new(|src: &str, _: PictureSource| {
    let mut surface = surfaces::raster_n32_premul((18, 32)).unwrap();
    let color = if src == "red" {
      Color::RED
    } else {
      Color::WHITE
    };
    surface.canvas().clear(color);
    let image = surface.image_snapshot();
    let data = image.encode(None, EncodedImageFormat::PNG, None).unwrap();
    Some(data.as_bytes().to_vec())
  });
  StageRenderer::with_loader(stills).with_videos(opener)
}

/// The song scene over a red picture, without a fade; `is_live` puts the video on it.
fn scene(is_live: bool) -> OutputState {
  let scenes: Vec<Value> = serde_json::from_str(include_str!("fixtures/text_scenes.json")).unwrap();
  let song = scenes.iter().find(|scene| scene["name"] == "song").unwrap();
  let mut state = song["state"].clone();
  state["template"]["transition"] = serde_json::json!({ "type": "none", "durationMs": 0 });
  let mut state: OutputState = serde_json::from_value(state).unwrap();
  state.background = Some(BackgroundSpec {
    kind: BackgroundKind::Image,
    src: "red".to_string(),
    fit: None,
    muted: None,
    loop_playback: None,
  });
  if is_live {
    let mut video = start_playback("tall", 1.0, 0.0);
    video.duration_sec = 3.0;
    state.video_playback = Some(Some(video));
  }
  state
}

/// Red, green and blue at a share of the frame's width and height.
fn pixel(frame: &StageFrame, x: f64, y: f64) -> [u8; 3] {
  let column = (f64::from(frame.width) * x) as u32;
  let row = (f64::from(frame.height) * y) as u32;
  let at = ((row * frame.width + column) * 4) as usize;
  [frame.rgba[at], frame.rgba[at + 1], frame.rgba[at + 2]]
}

/// The frame of `state` at `now_ms`, once files and videos had time to be ready.
fn frame(stage: &mut StageRenderer, state: &OutputState, now_ms: i64) -> StageFrame {
  let mut frame = StageFrame::black(WIDTH);
  for _ in 0..4 {
    stage.set_clock(WallClock {
      epoch_ms: now_ms,
      ..WallClock::default()
    });
    stage.set_state(state);
    frame = stage.render(now_ms, WIDTH);
    let limit = Instant::now() + Duration::from_secs(20);
    while stage.is_loading() {
      assert!(Instant::now() < limit, "a file never got ready");
      std::thread::sleep(Duration::from_millis(1));
    }
  }
  frame
}

#[test]
fn service_video_replaces_background_and_lyrics() {
  let mut stage = renderer();
  let before = frame(&mut stage, &scene(false), 0);
  assert_eq!(pixel(&before, 0.05, 0.05), [255, 0, 0]);
  assert!(!stage.is_playing());

  let mut live = scene(true);
  live.rev += 1;
  let first = frame(&mut stage, &live, 0);
  assert_eq!(pixel(&first, 0.5, 0.5), [0, 100, 0], "the whole height");
  assert_eq!(pixel(&first, 0.5, 0.01), [0, 100, 0]);
  assert_eq!(pixel(&first, 0.1, 0.5), [0, 0, 0], "black beside it");
  assert!(first.rgba.chunks_exact(4).all(|p| p[0] == 0), "no lyrics");
  assert!(stage.is_playing());
  for now_ms in (100..=500).step_by(100) {
    frame(&mut stage, &live, now_ms);
  }
  let later = frame(&mut stage, &live, 600);
  assert_eq!(pixel(&later, 0.5, 0.5), [0, 106, 0]);
  assert!(!stage.needs_frame(600), "the same picture still shows");

  if let Some(Some(video)) = &mut live.video_playback {
    video.status = VideoPlaybackStatus::Paused;
    video.position_sec = 0.6;
  }
  frame(&mut stage, &live, 600);
  let paused = frame(&mut stage, &live, 700);
  assert_eq!(pixel(&paused, 0.5, 0.5), [0, 106, 0]);
  assert!(!stage.is_playing() && !stage.needs_frame(700));

  live.video_playback = Some(None);
  let after = frame(&mut stage, &live, 800);
  assert_eq!(
    pixel(&after, 0.05, 0.05),
    [255, 0, 0],
    "the background is back"
  );
}

#[test]
fn service_video_is_under_overlays_and_covers() {
  let mut stage = renderer();
  let mut live = scene(true);
  live.show_state = ShowState::Clear;
  let cleared = frame(&mut stage, &live, 0);
  assert_eq!(
    pixel(&cleared, 0.5, 0.5),
    [0, 100, 0],
    "Clear keeps the video"
  );
  live.show_state = ShowState::Black;
  live.rev += 1;
  let black = frame(&mut stage, &live, 100);
  assert_eq!(pixel(&black, 0.5, 0.5), [0, 0, 0]);
  assert!(stage.is_playing(), "it goes on behind the cover");
  live.show_state = ShowState::Program;
  live.rev += 1;
  live.alert = serde_json::from_value(serde_json::json!({
    "text": "CAR 1234", "visible": true
  }))
  .unwrap();
  let alert = frame(&mut stage, &live, 200);
  let has_text = |frame: &StageFrame| frame.rgba.chunks_exact(4).any(|p| p[0] > 100);
  assert!(has_text(&alert), "the alert is over the video");
}

#[test]
fn service_video_on_a_card_is_a_still_picture() {
  let mut stage = renderer();
  let mut state = scene(true);
  state.show_state = ShowState::Program;
  let limit = Instant::now() + Duration::from_secs(20);
  let mut card = stage.render_thumbnail(&state, WIDTH);
  assert!(!card.is_complete, "the still is being read");
  while !card.is_complete {
    assert!(Instant::now() < limit, "the still never came");
    std::thread::sleep(Duration::from_millis(5));
    stage.thumbnails_changed();
    card = stage.render_thumbnail(&state, WIDTH);
  }
  assert_eq!(pixel(&card.frame, 0.5, 0.5), [255, 255, 255]);
  assert_eq!(
    pixel(&card.frame, 0.1, 0.5),
    [0x14, 0x12, 0x0F],
    "React's dark area"
  );
  assert!(!stage.is_playing(), "a card never plays");
}

/// `scene` with React's default fade of 300 ms.
fn fading(is_live: bool) -> OutputState {
  let mut state = scene(is_live);
  state.template.transition.transition_type = TransitionKind::Fade;
  state.template.transition.duration_ms = 300.0;
  state.rev += u64::from(is_live);
  state
}

/// `fading` with the video `src` in place of "tall".
fn fading_to(src: &str) -> OutputState {
  let mut state = fading(true);
  if let Some(Some(video)) = &mut state.video_playback {
    video.src = src.to_string();
  }
  state
}

/// `from` and `to` mixed as after half of a fade.
fn half(from: u8, to: u8) -> f32 {
  let share = ease_out(0.5);
  f32::from(from) * (1.0 - share) + f32::from(to) * share
}

fn assert_near(pixel: [u8; 3], wanted: [f32; 3], what: &str) {
  let is_near = pixel
    .iter()
    .zip(wanted)
    .all(|(is, wanted)| (f32::from(*is) - wanted).abs() <= 2.0);
  assert!(is_near, "{what}: {pixel:?}, not {wanted:?}");
}

#[test]
fn service_video_fades_in_over_the_slide() {
  let mut stage = renderer();
  let slide = frame(&mut stage, &fading(false), 0);
  let live = fading(true);
  let start = frame(&mut stage, &live, 1000);
  assert!(start.rgba == slide.rgba, "nothing changes before the fade");
  let middle = frame(&mut stage, &live, 1150);
  let bar = pixel(&middle, 0.05, 0.05);
  assert_near(bar, [half(255, 0), 0.0, 0.0], "red to the black bar");
  let picture = pixel(&middle, 0.5, 0.01);
  assert_near(picture, [half(255, 0), half(0, 111), 0.0], "red to green");
  assert!(stage.needs_frame(1150));
  let end = frame(&mut stage, &live, 1300);
  assert_eq!(pixel(&end, 0.5, 0.01), [0, 113, 0]);
  assert!(end.rgba.chunks_exact(4).all(|p| p[0] == 0), "no slide left");
  frame(&mut stage, &live, 1700);
  assert!(!stage.needs_frame(1700), "only the video's next picture");
}

#[test]
fn service_video_fades_out_over_the_next_slide_and_goes_on_moving() {
  let mut stage = renderer();
  let slide = frame(&mut renderer(), &fading(false), 0);
  frame(&mut stage, &fading(true), 0);
  let before = frame(&mut stage, &fading(true), 1000);
  assert_eq!(pixel(&before, 0.5, 0.01), [0, 110, 0]);
  let mut next = fading(false);
  next.rev += 2;
  let start = frame(&mut stage, &next, 1000);
  assert!(start.rgba == before.rgba, "nothing changes before the fade");
  let middle = frame(&mut stage, &next, 1150);
  let picture = pixel(&middle, 0.5, 0.01);
  assert_near(picture, [half(0, 255), half(111, 0), 0.0], "green to red");
  assert!(stage.is_playing(), "the old picture moves");
  let end = frame(&mut stage, &next, 1300);
  assert!(end.rgba == slide.rgba, "only the slide");
  frame(&mut stage, &next, 1700);
  assert!(!stage.is_playing() && !stage.needs_frame(1700));
}

#[test]
fn service_video_fades_to_another_video_without_the_slide() {
  let mut stage = renderer();
  frame(&mut stage, &fading(false), 0);
  frame(&mut stage, &fading(true), 0);
  frame(&mut stage, &fading(true), 1000);
  let other = fading_to("blue");
  frame(&mut stage, &other, 1400);
  let middle = frame(&mut stage, &other, 1550);
  let picture = pixel(&middle, 0.5, 0.01);
  assert_near(picture, [0.0, half(115, 0), half(0, 115)], "green to blue");
  assert!(middle.rgba.chunks_exact(4).all(|p| p[0] == 0), "no slide");
  let end = frame(&mut stage, &other, 1700);
  assert_eq!(pixel(&end, 0.5, 0.01), [0, 0, 117]);
}

#[test]
fn service_video_without_a_picture_keeps_the_slide_for_half_a_second() {
  let mut stage = renderer();
  let slide = frame(&mut stage, &fading(false), 0);
  let gone = fading_to("gone");
  for now_ms in [1000, 1499] {
    let waiting = frame(&mut stage, &gone, now_ms);
    assert!(waiting.rgba == slide.rgba, "{now_ms}");
    assert!(stage.needs_frame(now_ms));
  }
  frame(&mut stage, &gone, 1500);
  let end = frame(&mut stage, &gone, 1800);
  assert_eq!(pixel(&end, 0.05, 0.05), [0, 0, 0]);
}

#[test]
fn service_video_under_black_is_there_when_black_goes() {
  let mut stage = renderer();
  let with_black = |mut state: OutputState| {
    state.show_state = ShowState::Black;
    state
  };
  frame(&mut stage, &with_black(fading(false)), 0);
  frame(&mut stage, &with_black(fading(true)), 1000);
  frame(&mut stage, &fading(true), 1100);
  let middle = frame(&mut stage, &fading(true), 1250);
  let picture = pixel(&middle, 0.5, 0.01);
  assert_near(picture, [0.0, half(0, 112), 0.0], "black to the video");
  assert!(middle.rgba.chunks_exact(4).all(|p| p[0] == 0), "no slide");
}
