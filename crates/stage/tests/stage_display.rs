//! Stage window: cards equal React's `StageRoot` in Chromium, then what makes it draw again.
//! `fixtures/stage_scenes.json` is written by `tools/node/stage/stage-page.tsx` (branch `wire`).
#![allow(clippy::unwrap_used, clippy::expect_used)]

use presenting_core::stage_host::{StageFrame, StageRenderHost, WallClock};
use presenting_core::types::{
  OutputState, ShowState, StageItemKind, TextStyle, TimerStatus, default_stage_layout,
};
use presenting_stage::stage_display::{Card, StageDisplay, place_cards};
use presenting_stage::text::{FontBook, TextLook};
use serde_json::Value;
use skia_safe::Rect;

/// Stage pixels a box may be off from Chromium.
const TOLERANCE: f64 = 1.5;
const WIDTH: u32 = 1920;

fn scenes() -> Vec<Value> {
  serde_json::from_str(include_str!("fixtures/stage_scenes.json")).unwrap()
}

fn state_of(scene: &Value) -> (OutputState, WallClock) {
  let state = serde_json::from_value(scene["state"].clone()).unwrap();
  let clock = WallClock {
    epoch_ms: scene["now"].as_i64().unwrap(),
    utc_offset_minutes: scene["utcOffset"].as_i64().unwrap() as i32,
    ..WallClock::default()
  };
  (state, clock)
}

/// State and time of the scene `name`.
fn scene(name: &str) -> (OutputState, WallClock) {
  let scenes = scenes();
  state_of(scenes.iter().find(|scene| scene["name"] == name).unwrap())
}

fn sides(area: Rect) -> [f32; 4] {
  [area.left, area.top, area.width(), area.height()]
}

/// The differences between `got` and `want`, one line each.
fn compare(what: &str, got: &[[f32; 4]], want: &[&Value], wrong: &mut Vec<String>) {
  if got.len() != want.len() {
    wrong.push(format!("{what}: {} boxes, not {}", got.len(), want.len()));
    return;
  }
  for (got, want) in got.iter().zip(want) {
    let is_off = got.iter().enumerate().any(|(side, got)| {
      let want = want[side].as_f64().unwrap();
      (f64::from(*got) - want).abs() > TOLERANCE
    });
    if is_off {
      wrong.push(format!("{what}: {got:?}, not {want}"));
    }
  }
}

fn line_boxes(card: &Card) -> Vec<[f32; 4]> {
  let pieces = card.pieces.iter().flat_map(|piece| {
    let moved = |[x, y, w, h]: [f32; 4]| [x + piece.at.x, y + piece.at.y, w, h];
    piece.text.line_boxes().into_iter().map(moved)
  });
  pieces.collect()
}

/// Our clock and timers have one size; React draws the clock in 62 px and the timers in 78 px.
fn use_digit_sizes_of_react(state: &mut OutputState) {
  let layout = state.stage_layout.get_or_insert_with(default_stage_layout);
  for item in &mut layout.items {
    let size = match item.kind {
      StageItemKind::Clock => 62.0,
      StageItemKind::Countdown | StageItemKind::Timer => 78.0,
      _ => continue,
    };
    let style = item.style.get_or_insert_with(TextStyle::default);
    style.font_size = style.font_size.or(Some(size));
  }
}

/// User, 2026-12-28.
#[test]
fn stage_window_clock_is_as_large_as_the_timers_and_fits() {
  let (state, clock) = scene("program"); // a 12-hour clock, the widest one
  let cards = place_cards(&mut FontBook::new(), &state, &clock);
  let digits: Vec<_> = cards[2..5]
    .iter()
    .map(|card| (card.area, line_boxes(card)[1]))
    .collect();
  assert!(digits.iter().all(|(_, line)| line[3] == digits[0].1[3]));
  for (area, [left, _, width, _]) in digits {
    let margin = left - area.left;
    assert!(
      left + width <= area.right - margin,
      "{width} px is too wide"
    );
  }
}

#[test]
fn stage_window_boxes_equal_react() {
  let mut fonts = FontBook::new();
  let cue = TextLook::new(&TextStyle::default(), 30.0);
  let dots = fonts
    .paragraph(&cue, None, "\u{2026}", false, 100.0)
    .line_boxes()[0];
  let mut wrong = Vec::new();
  let mut checked = 0;
  for scene in scenes() {
    let (mut state, clock) = state_of(&scene);
    use_digit_sizes_of_react(&mut state);
    for timer in &mut state.timers {
      // Without this setting React's Stage goes below zero, its Output and we do not (D38).
      timer.allow_overrun = timer.allow_overrun.or(Some(true));
    }
    let cards = place_cards(&mut fonts, &state, &clock);
    let want = scene["cards"].as_array().unwrap();
    assert_eq!(cards.len(), want.len(), "{}", scene["name"]);
    for (card, want) in cards.iter().zip(want) {
      let what = format!("{} {}", scene["name"], want["kind"]);
      compare(&what, &[sides(card.area)], &[&want["rect"]], &mut wrong);
      let plates = card.pieces.iter().filter_map(|piece| piece.plate.as_ref());
      let plates: Vec<_> = plates.map(|plate| sides(plate.area)).collect();
      let filled: Vec<&Value> = want["filled"].as_array().unwrap().iter().collect();
      compare(&format!("{what} plates"), &plates, &filled, &mut wrong);
      let texts = want["texts"].as_array().unwrap().iter();
      let mut lines: Vec<&Value> = texts
        .flat_map(|text| text["lines"].as_array().unwrap())
        .collect();
      let mut got = line_boxes(card);
      // Of a text that ends with "…" Chromium gives two boxes: all of it, then the part before the dots.
      let is_cut = |line: &&Value| line[2].as_f64().unwrap() > f64::from(card.area.width());
      let cut = lines.iter().position(is_cut);
      if let Some(at) = cut.filter(|_| want["kind"] == "message") {
        lines.remove(at);
        got[at][2] -= dots[2];
      }
      checked += lines.len();
      compare(&format!("{what} lines"), &got, &lines, &mut wrong);
    }
  }
  assert!(wrong.is_empty(), "{}", wrong.join("\n"));
  assert!(checked > 100, "{checked}");
}

fn shown(name: &str) -> (StageDisplay, OutputState, WallClock) {
  let (state, clock) = scene(name);
  let mut stage = StageDisplay::new();
  stage.set_clock(clock);
  stage.set_state(&state);
  (stage, state, clock)
}

fn pixel(frame: &StageFrame, x: u32, y: u32) -> [u8; 3] {
  let at = ((y * frame.width + x) * 4) as usize;
  [frame.rgba[at], frame.rgba[at + 1], frame.rgba[at + 2]]
}

/// Pixels of `area` in which `is_ink` holds.
fn count(frame: &StageFrame, area: [u32; 4], is_ink: impl Fn([u8; 3]) -> bool) -> usize {
  let [left, top, right, bottom] = area;
  let rows = (top..bottom).flat_map(|y| (left..right).map(move |x| (x, y)));
  rows.filter(|(x, y)| is_ink(pixel(frame, *x, *y))).count()
}

/// The lyrics of the default layout: below the header of the current card.
const LYRICS: [u32; 4] = [90, 145, 1180, 400];

#[test]
fn stage_window_draws_cards_at_any_width() {
  let (mut stage, _, _) = shown("program");
  let frame = stage.render(0, WIDTH);
  assert_eq!((frame.width, frame.height), (1920, 1080));
  assert_eq!(pixel(&frame, 10, 10), [0, 0, 0]);
  assert_eq!(pixel(&frame, 600, 41), [0xEC, 0x9C, 0x14], "amber border");
  assert_eq!(pixel(&frame, 600, 600), [0x13, 0x11, 0x0D], "card");
  assert_eq!(pixel(&frame, 1052, 92), [0x3B, 0x82, 0xF6], "verse badge");
  assert!(count(&frame, LYRICS, |p| p == [255; 3]) > 5_000);
  let small = stage.render(0, 480);
  assert_eq!((small.width, small.height), (480, 270));
  assert_eq!(pixel(&small, 150, 150), [0x13, 0x11, 0x0D]);
}

#[test]
fn stage_window_greys_cleared_lyrics_and_hides_them_under_black() {
  let (mut stage, state, _) = shown("program");
  let light = |frame: &StageFrame| count(frame, LYRICS, |p| p[0] > 200);
  let grey = |frame: &StageFrame| count(frame, LYRICS, |p| (60..=90).contains(&p[0]));
  assert!(light(&stage.render(0, WIDTH)) > 5_000);

  // Clear, and only the text layer cleared, look the same.
  let mut clear = state.clone();
  clear.show_state = ShowState::Clear;
  stage.set_state(&clear);
  let by_clear = stage.render(0, WIDTH);
  assert_eq!(light(&by_clear), 0);
  assert!(grey(&by_clear) > 5_000);
  let mut layer = state.clone();
  layer.cleared.content = true;
  stage.set_state(&layer);
  assert!(stage.render(0, WIDTH) == by_clear);

  let mut black = state;
  black.show_state = ShowState::Black;
  stage.set_state(&black);
  let frame = stage.render(0, WIDTH);
  assert_eq!(light(&frame), 0);
  // Only the line "Output Black" is left, and it is one line high.
  assert_eq!(count(&frame, [90, 210, 1180, 640], |p| p[0] > 40), 0);
}

#[test]
fn stage_window_draws_again_only_for_a_change() {
  let (mut stage, mut state, mut clock) = shown("program");
  assert!(stage.needs_frame(0));
  stage.render(0, WIDTH);
  assert!(!stage.needs_frame(0) && !stage.is_playing());
  stage.set_state(&state);
  clock.epoch_ms += 200;
  stage.set_clock(clock);
  assert!(!stage.needs_frame(200), "the same second");
  clock.epoch_ms += 1_000;
  stage.set_clock(clock);
  assert!(stage.needs_frame(1_200), "the clock shows another second");
  stage.render(1_200, WIDTH);
  state.next_item_title = Some("Offering".to_string());
  stage.set_state(&state);
  assert!(stage.needs_frame(1_200));
}

#[test]
fn stage_window_blinks_an_elapsed_timer_over_its_limit_while_it_runs() {
  let (mut stage, mut state, _) = shown("overrun");
  let digits = [1290, 780, 1700, 860];
  let red = |frame: &StageFrame| count(frame, digits, |p| p[0] > 200);
  let bright = red(&stage.render(0, WIDTH));
  assert!(bright > 2_000, "{bright}");
  assert!(stage.needs_frame(16), "it blinks");
  assert_eq!(red(&stage.render(500, WIDTH)), 0);
  assert_eq!(red(&stage.render(1_000, WIDTH)), bright);
  for timer in &mut state.timers {
    timer.status = TimerStatus::Paused;
  }
  stage.set_state(&state);
  stage.render(1_500, WIDTH);
  assert!(!stage.needs_frame(1_516), "a paused one does not");
}
