//! Message, alert, timers and props: boxes equal React's `OutputView` in Chromium, then fades and time.
//! `fixtures/overlay_scenes.json` is written by `tools/node/stage/overlay-page.tsx` (branch `wire`).
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;
use std::time::{Duration, Instant};

use presenting_core::stage_host::{StageFrame, StageRenderHost, WallClock};
use presenting_core::types::{
  InitialOutputMode, LayoutElementType, OutputState, ShowState, TimerKind, TimerStatus,
};
use presenting_stage::elements::{Tools, place_text, with_timer_text};
use presenting_stage::layers::safe_area;
use presenting_stage::media::{PictureLoader, PictureStore};
use presenting_stage::overlays::{Item, Overlay, place_message, place_overlays, timer_text};
use presenting_stage::renderer::StageRenderer;
use presenting_stage::text::FontBook;
use serde_json::Value;
use skia_safe::{Color, EncodedImageFormat, surfaces};

/// Stage pixels a box may be off from Chromium.
const TOLERANCE: f64 = 1.5;
const WIDTH: u32 = 1920;

fn scenes() -> Vec<Value> {
  serde_json::from_str(include_str!("fixtures/overlay_scenes.json")).unwrap()
}

/// State and time of the scene `name`.
fn scene(name: &str) -> (OutputState, WallClock) {
  let scenes = scenes();
  let scene = scenes.iter().find(|scene| scene["name"] == name).unwrap();
  let state = serde_json::from_value(scene["state"].clone()).unwrap();
  (state, clock(scene))
}

fn clock(scene: &Value) -> WallClock {
  WallClock {
    epoch_ms: scene["now"].as_i64().unwrap(),
    utc_offset_minutes: scene["utcOffset"].as_i64().unwrap() as i32,
    ..WallClock::default()
  }
}

/// Every picture is red, 300 x 240, except `broken`.
fn loader() -> PictureLoader {
  Arc::new(|src, _| {
    let mut surface = surfaces::raster_n32_premul((300, 240)).unwrap();
    surface.canvas().clear(Color::RED);
    let image = surface.image_snapshot();
    let data = image.encode(None, EncodedImageFormat::PNG, None).unwrap();
    (src != "broken").then(|| data.as_bytes().to_vec())
  })
}

fn assert_box(what: &str, got: [f32; 4], origin: (f32, f32), want: &Value) {
  let got = [got[0] + origin.0, got[1] + origin.1, got[2], got[3]];
  for (side, got) in got.into_iter().enumerate() {
    let want = want[side].as_f64().unwrap();
    let off = (f64::from(got) - want).abs();
    assert!(off <= TOLERANCE, "{what} side {side}: {got} is not {want}");
  }
}

#[test]
fn stage_overlays_boxes_equal_react() {
  let mut tools = Tools {
    videos: Default::default(),
    fonts: FontBook::new(),
    pictures: PictureStore::new(loader(), WIDTH),
  };
  let mut checked = 0;
  for scene in scenes() {
    let name = scene["name"].as_str().unwrap();
    let state: OutputState = serde_json::from_value(scene["state"].clone()).unwrap();
    let (left, top, width, height) = safe_area(&state);
    for prop in state.props.iter().flatten() {
      if let Some(src) = &prop.src {
        let kind = presenting_core::types::BackgroundKind::Image;
        tools.pictures.request(src, kind);
      }
    }
    while tools.pictures.is_loading() {
      std::thread::sleep(Duration::from_millis(2));
    }
    tools.pictures.collect();

    let mut got: Vec<Overlay> = Vec::new();
    got.extend(place_message(&mut tools, &state, width, height));
    let clock = clock(&scene);
    got.extend(place_overlays(&mut tools, &state, &clock, width, height));
    let mut want: Vec<&Value> = scene["boxes"].as_array().unwrap().iter().collect();
    if name == "timer-element" {
      let expected = want.remove(0);
      let element = &state.template.elements[0];
      let element = with_timer_text(element, &timer_text(&state, &clock));
      let block = place_text(&mut tools.fonts, &element, &state.content, width, height).unwrap();
      let origin = (element.x as f32 * width, element.y as f32 * height);
      assert_box(name, block.line_boxes()[0], origin, &expected["lines"][0]);
    }
    assert_eq!(got.len(), want.len(), "{name}: number of boxes");
    for (got, want) in got.iter().zip(want) {
      let what = format!("{name} {:?}", want["text"].as_str().unwrap());
      let area = got.area;
      let sides = [area.left, area.top, area.width(), area.height()];
      assert_box(&what, sides, (left, top), &want["rect"]);
      match &got.item {
        Item::Text(at, paragraph) => {
          let lines = paragraph.line_boxes();
          let expected = want["lines"].as_array().unwrap();
          assert_eq!(lines.len(), expected.len(), "{what} lines");
          for (line, want) in lines.into_iter().zip(expected) {
            assert_box(&what, line, (left + at.x, top + at.y), want);
          }
        }
        Item::Picture(area, _) => {
          let sides = [area.left, area.top, area.width(), area.height()];
          assert_box(&what, sides, (left, top), &want["picture"]);
        }
      }
      checked += 1;
    }
  }
  assert_eq!(checked, 19);
}

fn pixel(frame: &StageFrame, x: u32, y: u32) -> [u8; 3] {
  let at = ((y * frame.width + x) * 4) as usize;
  [frame.rgba[at], frame.rgba[at + 1], frame.rgba[at + 2]]
}

/// Largest channel difference.
fn off(a: [u8; 3], b: [u8; 3]) -> u8 {
  let sides = a.into_iter().zip(b).map(|(a, b)| a.abs_diff(b));
  sides.max().unwrap()
}

/// A renderer that shows the scene `name` at time 0 with its pictures loaded.
fn shown(name: &str) -> (StageRenderer, OutputState, WallClock) {
  let (state, clock) = scene(name);
  let mut stage = StageRenderer::with_loader(loader());
  stage.set_clock(clock);
  stage.set_state(&state);
  let limit = Instant::now() + Duration::from_secs(10);
  while stage.is_loading() {
    assert!(Instant::now() < limit, "a picture was never loaded");
    std::thread::sleep(Duration::from_millis(2));
  }
  (stage, state, clock)
}

#[test]
fn stage_overlays_are_drawn_in_their_colours() {
  // rgba(13, 11, 8, 0.86) and the others over black.
  let (mut stage, ..) = shown("message");
  let frame = stage.render(0, WIDTH);
  assert!(off(pixel(&frame, 20, 1000), [11, 9, 7]) <= 1);
  assert_eq!(pixel(&frame, 20, 980), [0, 0, 0]);
  let (mut stage, ..) = shown("alert");
  let frame = stage.render(0, WIDTH);
  assert!(off(pixel(&frame, 780, 75), [180, 56, 56]) <= 1);
  assert_eq!(pixel(&frame, 761, 37), [0, 0, 0], "round corners");
  let (mut stage, ..) = shown("timers");
  let frame = stage.render(0, WIDTH);
  assert!(off(pixel(&frame, 1480, 75), [10, 9, 6]) <= 1);
  assert!(off(pixel(&frame, 1676, 75), [141, 28, 28]) <= 1, "overrun");
  let (mut stage, ..) = shown("prop-picture");
  let frame = stage.render(0, WIDTH);
  assert!(off(pixel(&frame, 160, 950), [255, 0, 0]) <= 1);
  assert!(off(pixel(&frame, 75, 950), [26, 24, 18]) <= 1);
}

#[test]
fn stage_overlays_fade_and_clear_with_their_layer() {
  let (mut stage, mut state, _) = shown("all");
  state.template.transition.transition_type = presenting_core::types::TransitionKind::Fade;
  state.template.transition.duration_ms = 300.0;
  stage.set_state(&state);
  stage.render(0, WIDTH);
  let full = pixel(&stage.render(400, WIDTH), 890, 130);
  assert!(off(full, [180, 56, 56]) <= 1, "{full:?}");
  state.cleared.overlay = true;
  state.message.as_mut().unwrap().visible = false;
  stage.set_state(&state);
  stage.render(1000, WIDTH);
  let half = pixel(&stage.render(1100, WIDTH), 890, 130);
  assert!((30..150).contains(&half[0]), "{half:?}");
  assert!(stage.needs_frame(1100));
  let frame = stage.render(1400, WIDTH);
  for (what, x, y) in [
    ("alert", 890, 130),
    ("timer", 1605, 130),
    ("prop", 170, 940),
  ] {
    assert_eq!(pixel(&frame, x, y), [0, 0, 0], "{what}");
  }
  assert_eq!(pixel(&frame, 200, 960), [0, 0, 0], "message");
  assert!(!stage.needs_frame(1400));
}

#[test]
fn stage_overlays_follow_the_clock() {
  let (mut stage, mut state, mut clock) = shown("timer-element");
  stage.render(0, WIDTH);
  clock.epoch_ms += 60_000;
  stage.set_clock(clock);
  assert!(!stage.needs_frame(0), "an idle timer stands still");

  let timer = &mut state.timers[0];
  timer.status = TimerStatus::Running;
  timer.started_at_epoch_ms = Some(clock.epoch_ms);
  timer.target_epoch_ms = Some(clock.epoch_ms + 300_000);
  stage.set_state(&state);
  let before = stage.render(1000, WIDTH);
  clock.epoch_ms += 100;
  stage.set_clock(clock);
  stage.render(1100, WIDTH);
  clock.epoch_ms += 100;
  stage.set_clock(clock);
  assert!(!stage.needs_frame(1200), "the same second");
  clock.epoch_ms += 1000;
  stage.set_clock(clock);
  assert!(stage.needs_frame(2200));
  let after = stage.render(2200, WIDTH);
  let changed = |from: usize, to: usize| {
    let part = from * WIDTH as usize * 4..to * WIDTH as usize * 4;
    before.rgba[part.clone()] != after.rgba[part]
  };
  assert!(changed(40, 110), "the timer in the corner");
  assert!(changed(800, 930), "the timer element of the slide");
}

#[test]
fn stage_overlays_blink_once_a_second() {
  let (mut stage, mut state, clock) = shown("timers");
  let red = |stage: &mut StageRenderer, now: i64| pixel(&stage.render(now, WIDTH), 1700, 1000)[0];
  stage.render(0, WIDTH);
  assert!(stage.needs_frame(0), "it never rests");
  assert_eq!(red(&mut stage, 1000), 141);
  assert!(red(&mut stage, 1500).abs_diff(35) <= 1, "a quarter");
  assert_eq!(red(&mut stage, 2000), 141);
  let part = red(&mut stage, 2250);
  assert!(part.abs_diff(88) <= 2, "half of the way: {part}");

  state.cleared.overlay = true;
  stage.set_state(&state);
  stage.set_clock(clock);
  stage.render(3000, WIDTH);
  assert!(
    !stage.needs_frame(3000),
    "nothing blinks when it is cleared"
  );
}

#[test]
fn stage_overlays_do_not_fade_when_a_timer_only_reads_something_else() {
  let (mut stage, mut state, _) = shown("timers");
  state.template.transition.transition_type = presenting_core::types::TransitionKind::Fade;
  state.template.transition.duration_ms = 300.0;
  stage.set_state(&state);
  stage.render(0, WIDTH);
  let red = |frame: &StageFrame| pixel(frame, 1676, 75)[0];
  let before = stage.render(1000, WIDTH);
  assert!(red(&before).abs_diff(141) <= 1);

  state.timers[0].paused_remaining_ms = Some(3_599_000.0);
  stage.set_state(&state);
  stage.render(2000, WIDTH);
  let after = stage.render(2100, WIDTH);
  assert!(
    red(&after).abs_diff(141) <= 1,
    "the box beside it stays as it is"
  );
  let row = 40 * WIDTH as usize * 4..110 * WIDTH as usize * 4;
  assert!(
    before.rgba[row.clone()] != after.rgba[row],
    "the new time shows at once"
  );

  state.timers[1].show_on_output = false;
  stage.set_state(&state);
  stage.render(3000, WIDTH);
  let part = red(&stage.render(3100, WIDTH));
  assert!((10..135).contains(&part), "a timer that goes fades: {part}");
}

#[test]
fn stage_overlays_lie_above_the_logo_and_below_black() {
  let (mut stage, mut state, _) = shown("timers");
  let red = |stage: &mut StageRenderer, now: i64| {
    stage.render(now, WIDTH);
    pixel(&stage.render(now + 900, WIDTH), 1676, 75)[0]
  };
  state.show_state = ShowState::Logo;
  stage.set_state(&state);
  assert!(red(&mut stage, 0) >= 140, "the logo");
  state.show_state = ShowState::Program;
  state.idle_output = Some(Some(InitialOutputMode::Logo));
  stage.set_state(&state);
  assert!(red(&mut stage, 2000) >= 140, "the logo at the start");
  state.show_state = ShowState::Black;
  stage.set_state(&state);
  assert_eq!(red(&mut stage, 4000), 0, "black");
  assert!(!stage.needs_frame(5000), "nothing blinks under black");
}

#[test]
fn stage_overlays_blink_a_finished_countdown_until_it_is_reset() {
  let (mut stage, mut state, clock) = shown("timer-element");
  stage.render(0, WIDTH);
  let timer = &mut state.timers[0];
  timer.kind = TimerKind::Countdown;
  timer.status = TimerStatus::Running;
  timer.started_at_epoch_ms = Some(clock.epoch_ms - 600_000);
  timer.paused_remaining_ms = Some(300_000.0);
  timer.allow_overrun = None;
  stage.set_state(&state);
  stage.render(1000, WIDTH);
  assert!(stage.needs_frame(1016), "00:00 blinks");
  state.timers[0].end_message = Some("Welcome".to_string());
  stage.set_state(&state);
  stage.render(2000, WIDTH);
  assert!(!stage.needs_frame(2016), "the end message stands still");
  state.timers[0].end_message = None;
  state.timers[0].status = TimerStatus::Idle;
  stage.set_state(&state);
  stage.render(3000, WIDTH);
  assert!(!stage.needs_frame(3016));
}

#[test]
fn stage_overlays_survive_odd_input() {
  let (mut stage, mut state, _) = shown("all");
  state.message.as_mut().unwrap().text = String::new();
  state.alert.as_mut().unwrap().text = " \n ".to_string();
  let prop = &mut state.props.as_mut().unwrap()[0];
  prop.src = Some("broken".to_string());
  prop.text = None;
  state.template.elements[0].element_type = LayoutElementType::Timer;
  state.timers.clear();
  stage.set_state(&state);
  while stage.is_loading() {
    std::thread::sleep(Duration::from_millis(2));
  }
  stage.render(0, 1);
  // A picture that cannot be read shows its label, like the browser's `alt` text.
  let frame = stage.render(100, WIDTH);
  assert!(off(pixel(&frame, 170, 940), [26, 24, 18]) <= 1);
}
