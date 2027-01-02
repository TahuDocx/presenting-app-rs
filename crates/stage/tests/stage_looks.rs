//! Two outputs from one renderer: each has its own look and fades, and a video is opened once (M12).
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use presenting_core::screens::{MAIN_SCREEN_ID, SECOND_SCREEN_ID, look_of_screen, state_with_look};
use presenting_core::settings::{ScreenBackground, ScreenSettings};
use presenting_core::stage_host::{StageFrame, StageRenderHost};
use presenting_core::types::{
  BackgroundKind, BackgroundSpec, OutputState, ScreenOverride, ShowState, Template, TickerMode,
  TickerPosition, TickerState,
};
use presenting_core::video::{VideoFrame, VideoInfo, VideoOpener, VideoReader};
use presenting_core::video_sync::start_playback;
use presenting_stage::renderer::StageRenderer;
use serde_json::Value;

const WIDTH: u32 = 480;

/// The song scene with a 300 ms fade.
fn song(line: &str) -> OutputState {
  let scenes: Vec<Value> = serde_json::from_str(include_str!("fixtures/text_scenes.json")).unwrap();
  let song = scenes.iter().find(|scene| scene["name"] == "song").unwrap();
  let mut state = song["state"].clone();
  state["template"]["transition"] = serde_json::json!({ "type": "fade", "durationMs": 300 });
  let mut state: OutputState = serde_json::from_value(state).unwrap();
  state.content.id = line.to_string();
  state.content.lines = vec![line.to_string()];
  state
}

/// The template of the song in the lower third.
fn lower_third() -> Template {
  let mut template = song("").template;
  template.id = "lower-third".to_string();
  for element in &mut template.elements {
    (element.y, element.h) = (0.7, 0.25);
  }
  template
}

fn look(change: impl FnOnce(&mut ScreenSettings)) -> ScreenOverride {
  let mut screen = ScreenSettings::new(SECOND_SCREEN_ID, "Livestream");
  change(&mut screen);
  look_of_screen(&screen, &[lower_third()])
}

/// `state` with `look` for the second output.
fn with(state: &OutputState, look: &ScreenOverride) -> OutputState {
  OutputState {
    screen_overrides: Some([(SECOND_SCREEN_ID.to_string(), look.clone())].into()),
    ..state.clone()
  }
}

fn stream(stage: &mut StageRenderer, now: i64) -> StageFrame {
  stage.render_screen(SECOND_SCREEN_ID, now, WIDTH)
}

/// Red, green and blue at a place given as shares of the frame.
fn color(frame: &StageFrame, x: f32, y: f32) -> [u8; 3] {
  let (x, y) = (
    (frame.width as f32 * x) as u32,
    (frame.height as f32 * y) as u32,
  );
  let at = ((y * frame.width + x) * 4) as usize;
  [frame.rgba[at], frame.rgba[at + 1], frame.rgba[at + 2]]
}

fn message() -> TickerState {
  TickerState {
    text: "Welcome".to_string(),
    position: TickerPosition::Bottom,
    mode: TickerMode::Scroll,
    speed_px_per_sec: Some(200.0),
    visible: true,
  }
}

/// Compares both outputs of one renderer, in the middle of a fade too, with a renderer for each.
fn assert_like_two_renderers(look: &ScreenOverride, states: &[OutputState]) {
  let mut both = StageRenderer::new();
  let (mut main, mut second) = (StageRenderer::new(), StageRenderer::new());
  for (index, state) in states.iter().enumerate() {
    both.set_state(&with(state, look));
    main.set_state(state);
    second.set_state(&state_with_look(state, look));
    for now in [0, 100, 150, 400, 700] {
      let now = index as i64 * 1000 + now;
      assert!(
        both.render(now, WIDTH) == main.render(now, WIDTH),
        "main {index} at {now}"
      );
      assert!(
        stream(&mut both, now) == second.render(now, WIDTH),
        "second {index} at {now}"
      );
      assert_eq!(
        both.needs_frame(now),
        main.needs_frame(now) || second.needs_frame(now),
        "{index} at {now}"
      );
    }
  }
}

#[test]
fn each_output_has_its_own_look_and_fades() {
  let green = look(|screen| {
    screen.template_id = Some("lower-third".to_string());
    screen.background = Some(ScreenBackground::Green);
    screen.safe_area_pct = Some(10.0);
  });
  let mut covered = song("three");
  covered.show_state = ShowState::Black;
  let mut talking = song("two");
  talking.message = Some(message());
  let mut cleared = song("two");
  cleared.cleared.content = true;
  let states = [
    song("one"),
    song("two"),
    talking,
    cleared,
    covered,
    song("four"),
  ];
  assert_like_two_renderers(&green, &states);
  assert_like_two_renderers(&look(|_| {}), &states);
}

#[test]
fn the_green_is_exact_and_goes_only_under_black() {
  let green = look(|screen| screen.background = Some(ScreenBackground::Green));
  let mut stage = StageRenderer::new();
  let mut state = song("one");
  let corner = |stage: &mut StageRenderer, state: &OutputState, now| {
    stage.set_state(&with(state, &green));
    stage.render(now, WIDTH);
    stream(stage, now);
    stage.render(now + 900, WIDTH);
    color(&stream(stage, now + 900), 0.01, 0.01)
  };
  assert_eq!(
    corner(&mut stage, &state, 0),
    [0, 255, 0],
    "at once, without a file"
  );
  state.cleared.bg = true;
  state.show_state = ShowState::Clear;
  assert_eq!(corner(&mut stage, &state, 1000), [0, 255, 0]);
  state.show_state = ShowState::Black;
  assert_eq!(corner(&mut stage, &state, 2000), [0, 0, 0]);
  assert_ne!(color(&stage.render(2900, WIDTH), 0.01, 0.01), [0, 255, 0]);
}

#[test]
fn only_the_output_with_a_new_look_fades() {
  let state = song("one");
  let mut stage = StageRenderer::new();
  stage.set_state(&with(&state, &look(|_| {})));
  let main = stage.render(0, WIDTH);
  assert!(stream(&mut stage, 0) == main);

  let lower = look(|screen| screen.template_id = Some("lower-third".to_string()));
  stage.set_state(&with(&state, &lower));
  assert!(stage.needs_frame(1000));
  assert!(stage.render(1000, WIDTH) == main);
  let start = stream(&mut stage, 1000);
  assert!(stage.render(1150, WIDTH) == main);
  let middle = stream(&mut stage, 1150);
  let end = stream(&mut stage, 1400);
  assert!(start == main && middle != start && end != middle);
  stream(&mut stage, 1500);
  stage.render(1500, WIDTH);
  assert!(!stage.needs_frame(1600));
}

#[test]
fn an_output_without_a_look_shows_the_main_one() {
  let green = look(|screen| screen.background = Some(ScreenBackground::Green));
  let mut stage = StageRenderer::new();
  stage.set_state(&with(&song("one"), &green));
  let main = stage.render(0, WIDTH);
  assert!(stream(&mut stage, 0) != main);
  assert!(stage.render_screen(MAIN_SCREEN_ID, 0, WIDTH) == main);
  assert!(stage.render_screen("output-7", 0, WIDTH) == main);
  stage.set_state(&song("one"));
  assert!(stream(&mut stage, 10) == main, "its look is gone");
}

#[test]
fn a_used_frame_leaves_nothing_behind() {
  let mut stage = StageRenderer::new();
  stage.set_state(&song("one"));
  let clean = stage.render(0, WIDTH);
  for width in [WIDTH, 320, WIDTH] {
    let mut used = stage.render(0, width);
    used.rgba.fill(77);
    stage.recycle(used);
  }
  assert!(stage.render(0, WIDTH) == clean);
  assert_eq!(stage.render(0, 320).rgba.len(), 320 * 180 * 4);
}

/// 10 pictures a second, all blue.
struct Blue;

impl VideoReader for Blue {
  fn info(&self) -> VideoInfo {
    VideoInfo {
      frames_per_sec: 10.0,
      duration_sec: Some(60.0),
    }
  }

  fn next_frame(&mut self) -> Option<VideoFrame> {
    Some(VideoFrame {
      width: 32,
      height: 18,
      rgba: [0, 0, 200, 255].repeat(32 * 18),
    })
  }
}

/// A renderer whose videos are blue, with the addresses it opened.
fn with_videos() -> (StageRenderer, Arc<Mutex<Vec<String>>>) {
  let opened = Arc::<Mutex<Vec<String>>>::default();
  let log = Arc::clone(&opened);
  let opener: VideoOpener = Arc::new(move |asked| {
    log.lock().unwrap().push(asked.src.clone());
    Ok(Box::new(Blue))
  });
  (StageRenderer::new().with_videos(opener), opened)
}

fn settle(stage: &StageRenderer) {
  let limit = Instant::now() + Duration::from_secs(20);
  while stage.is_loading() {
    assert!(Instant::now() < limit, "the workers never got ready");
    std::thread::sleep(Duration::from_millis(1));
  }
}

/// Draws both outputs ten times a second for two seconds; gives their last colors in a corner.
fn play(stage: &mut StageRenderer, from: i64) -> ([u8; 3], [u8; 3]) {
  let mut last = ([0; 3], [0; 3]);
  for step in 0..20 {
    let now = from + step * 100;
    last.0 = color(&stage.render(now, WIDTH), 0.01, 0.01);
    settle(stage);
    last.1 = color(&stream(stage, now + 50), 0.01, 0.01);
    settle(stage);
  }
  last
}

fn clip(src: &str) -> BackgroundSpec {
  BackgroundSpec {
    kind: BackgroundKind::Video,
    src: src.to_string(),
    fit: None,
    muted: None,
    loop_playback: Some(true),
  }
}

#[test]
fn a_background_video_is_opened_once_for_both_outputs() {
  let mut state = song("one");
  state.background = Some(clip("loop"));
  let (mut stage, opened) = with_videos();
  stage.set_state(&with(&state, &look(|_| {})));
  assert_eq!(play(&mut stage, 0), ([0, 0, 200], [0, 0, 200]));
  assert_eq!(*opened.lock().unwrap(), ["loop"]);

  // The second output leaves the video to the main one, or has one of its own.
  let green = look(|screen| screen.background = Some(ScreenBackground::Green));
  stage.set_state(&with(&state, &green));
  assert_eq!(play(&mut stage, 3000), ([0, 0, 200], [0, 255, 0]));
  assert_eq!(*opened.lock().unwrap(), ["loop"]);
  let media = serde_json::to_value(clip("own")).unwrap();
  let own = look(|screen| screen.background = Some(ScreenBackground::Media { media }));
  state.background = None;
  state.empty_background = None;
  stage.set_state(&with(&state, &own));
  assert_eq!(play(&mut stage, 6000), ([0, 0, 0], [0, 0, 200]));
  assert_eq!(*opened.lock().unwrap(), ["loop", "own"]);
}

#[test]
fn a_service_video_fills_both_outputs_and_is_opened_once() {
  let green = look(|screen| screen.background = Some(ScreenBackground::Green));
  let (mut stage, opened) = with_videos();
  let mut state = song("one");
  state.background = None;
  state.empty_background = None;
  stage.set_state(&with(&state, &green));
  play(&mut stage, 0);
  state.video_playback = Some(Some(start_playback("talk", 60.0, 0.0)));
  stage.set_state(&with(&state, &green));
  assert_eq!(play(&mut stage, 3000), ([0, 0, 200], [0, 0, 200]));
  assert_eq!(*opened.lock().unwrap(), ["talk"]);
  state.video_playback = Some(None);
  stage.set_state(&with(&state, &green));
  assert_eq!(play(&mut stage, 6000), ([0, 0, 0], [0, 255, 0]));
}

#[test]
fn colors_never_reach_the_picture_loader() {
  static ASKED: AtomicUsize = AtomicUsize::new(0);
  let mut stage = StageRenderer::with_loader(Arc::new(|_, _| {
    ASKED.fetch_add(1, Ordering::SeqCst);
    None
  }));
  let mut state = song("one");
  state.background = None;
  state.empty_background = None;
  let green = look(|screen| screen.background = Some(ScreenBackground::Green));
  stage.set_state(&with(&state, &green));
  stream(&mut stage, 0);
  assert!(!stage.is_loading());
  assert_eq!(ASKED.load(Ordering::SeqCst), 0);
}
