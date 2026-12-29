//! Confidence window: parts equal React's `ConfidenceRoot` in Chromium, then what it draws.
//! `fixtures/confidence_scenes.json` is written by `tools/node/stage/confidence-page.tsx` (branch `wire`).
#![allow(clippy::unwrap_used, clippy::expect_used)]

use presenting_core::stage_host::{StageFrame, StageRenderHost, WallClock};
use presenting_core::types::{ConfidenceLayout, OutputState, ShowState, TextStyle, TimerStatus};
use presenting_stage::confidence_display::place_parts;
use presenting_stage::stage_display::{Card, StageDisplay};
use presenting_stage::text::{FontBook, TextLook};
use serde_json::Value;
use skia_safe::Rect;

/// Stage pixels a box may be off from Chromium.
const TOLERANCE: f64 = 1.5;
const WIDTH: u32 = 1920;

struct Scene {
  name: String,
  state: OutputState,
  layout: ConfidenceLayout,
  clock: WallClock,
  parts: Vec<Value>,
}

fn scenes() -> Vec<Scene> {
  let scenes = include_str!("fixtures/confidence_scenes.json");
  let scenes: Vec<Value> = serde_json::from_str(scenes).unwrap();
  let read = |scene: Value| Scene {
    name: scene["name"].as_str().unwrap().to_string(),
    state: serde_json::from_value(scene["state"].clone()).unwrap(),
    layout: serde_json::from_value(scene["layout"].clone()).unwrap(),
    clock: WallClock {
      epoch_ms: scene["now"].as_i64().unwrap(),
      utc_offset_minutes: scene["utcOffset"].as_i64().unwrap() as i32,
      ..WallClock::default()
    },
    parts: scene["cards"].as_array().unwrap().clone(),
  };
  scenes.into_iter().map(read).collect()
}

fn scene(name: &str) -> Scene {
  let mut scenes = scenes().into_iter();
  scenes.find(|scene| scene.name == name).unwrap()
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

#[test]
fn confidence_window_boxes_equal_react() {
  let mut fonts = FontBook::new();
  let mut song = TextLook::new(&TextStyle::default(), 30.0);
  song.weight = 500.0;
  let dots = fonts
    .paragraph(&song, None, "\u{2026}", false, 100.0)
    .line_boxes()[0];
  let mut wrong = Vec::new();
  let mut checked = 0;
  for mut scene in scenes() {
    for timer in &mut scene.state.timers {
      // Without this setting React's Stage goes below zero, its Output and we do not (D38).
      timer.allow_overrun = timer.allow_overrun.or(Some(true));
    }
    let parts = place_parts(&mut fonts, &scene.state, &scene.layout, &scene.clock);
    // The line above the next slide has no text.
    let parts: Vec<&Card> = parts
      .iter()
      .filter(|part| !part.pieces.is_empty())
      .collect();
    assert_eq!(parts.len(), scene.parts.len(), "{}", scene.name);
    for (part, want) in parts.into_iter().zip(&scene.parts) {
      let what = format!("{} {}", scene.name, want["kind"]);
      compare(&what, &[sides(part.area)], &[&want["rect"]], &mut wrong);
      let plates = part.pieces.iter().filter_map(|piece| piece.plate.as_ref());
      let plates: Vec<_> = plates.map(|plate| sides(plate.area)).collect();
      let filled: Vec<&Value> = want["filled"].as_array().unwrap().iter().collect();
      compare(&format!("{what} plates"), &plates, &filled, &mut wrong);
      let texts = want["texts"].as_array().unwrap().iter();
      let mut lines: Vec<&Value> = texts
        .flat_map(|text| text["lines"].as_array().unwrap())
        .collect();
      let mut got = line_boxes(part);
      // Of a text that ends with "…" Chromium gives two boxes: all of it, then the part before the dots.
      let is_cut = |line: &&Value| line[2].as_f64().unwrap() > f64::from(part.area.width());
      if let Some(at) = lines.iter().position(is_cut) {
        lines.remove(at);
        got[at][2] -= dots[2];
      }
      checked += lines.len();
      compare(&format!("{what} lines"), &got, &lines, &mut wrong);
    }
  }
  assert!(wrong.is_empty(), "{}", wrong.join("\n"));
  assert!(checked > 80, "{checked}");
}

fn shown(scene: &Scene) -> StageDisplay {
  let mut display = StageDisplay::confidence(scene.layout.clone());
  display.set_clock(scene.clock);
  display.set_state(&scene.state);
  display
}

fn pixel(frame: &StageFrame, x: u32, y: u32) -> [u8; 3] {
  let at = ((y * frame.width + x) * 4) as usize;
  [frame.rgba[at], frame.rgba[at + 1], frame.rgba[at + 2]]
}

/// Pixels in the area of the lyrics whose red is in `red`.
fn count(frame: &StageFrame, red: std::ops::RangeInclusive<u8>) -> usize {
  let rows = (160..700).flat_map(|y| (64..1856).map(move |x| (x, y)));
  rows
    .filter(|(x, y)| red.contains(&pixel(frame, *x, *y)[0]))
    .count()
}

#[test]
fn confidence_window_shows_large_lyrics_and_dims_them_when_cleared() {
  let mut scene = scene("program");
  let mut display = shown(&scene);
  let frame = display.render(0, WIDTH);
  assert_eq!((frame.width, frame.height), (1920, 1080));
  assert_eq!(pixel(&frame, 75, 92), [0x3B, 0x82, 0xF6], "verse badge");
  assert_eq!(
    pixel(&frame, 900, 741),
    [0x2B, 0x26, 0x22],
    "line above the next slide"
  );
  assert_eq!(pixel(&frame, 900, 736), [0, 0, 0]);
  assert!(count(&frame, 250..=255) > 20_000);

  scene.state.cleared.content = true;
  display.set_state(&scene.state);
  let frame = display.render(0, WIDTH);
  assert_eq!(count(&frame, 90..=255), 0);
  assert!(count(&frame, 60..=80) > 20_000);

  scene.state.show_state = ShowState::Black;
  display.set_state(&scene.state);
  let frame = display.render(0, WIDTH);
  assert!(count(&frame, 60..=255) < 10_000, "only the note is left");
}

#[test]
fn confidence_window_uses_the_background_of_its_layout_at_any_width() {
  let scene = scene("own-sizes");
  let mut display = shown(&scene);
  for width in [WIDTH, 640] {
    let frame = display.render(0, width);
    assert_eq!(pixel(&frame, 2, 2), [0x10, 0x20, 0x30]);
    assert_eq!(
      pixel(&frame, width - 3, frame.height - 3),
      [0x10, 0x20, 0x30]
    );
  }
}

#[test]
fn confidence_window_draws_again_every_second_and_never_blinks() {
  let mut scene = scene("crowded");
  for timer in &mut scene.state.timers {
    timer.status = TimerStatus::Running;
  }
  let mut late = scene.state.timers[1].clone();
  late.kind = presenting_core::types::TimerKind::Elapsed;
  late.started_at_epoch_ms = Some(scene.clock.epoch_ms - 90_000);
  late.elapsed_threshold_ms = Some(60_000.0);
  scene.state.timers.push(late);
  let mut display = shown(&scene);
  display.render(0, WIDTH);
  assert!(
    !display.needs_frame(16),
    "a late elapsed timer blinks only on stage"
  );
  scene.clock.epoch_ms += 1_000;
  display.set_clock(scene.clock);
  assert!(display.needs_frame(1_000));
}
