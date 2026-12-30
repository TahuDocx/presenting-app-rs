//! The running text of the message bar: place, start over, speed, and when it asks for frames (M14).
#![allow(clippy::unwrap_used, clippy::expect_used)]

use presenting_core::stage_host::{StageFrame, StageRenderHost};
use presenting_core::types::{
  BackgroundPriority, OutputState, ShowState, TickerMode, TickerPosition, TickerState,
  TransitionKind, create_initial_output_state,
};
use presenting_stage::renderer::StageRenderer;

const WIDTH: u32 = 1920;

/// A program state with `text` at the bottom, `speed` pixels a second, and no fades.
fn state(text: &str, mode: TickerMode, speed: Option<f64>) -> OutputState {
  let mut state = create_initial_output_state(BackgroundPriority::Slide, None, None, None, 0.0);
  state.show_state = ShowState::Program;
  state.idle_output = None;
  state.template.transition.transition_type = TransitionKind::None;
  state.message = Some(TickerState {
    text: text.to_string(),
    position: TickerPosition::Bottom,
    mode,
    speed_px_per_sec: speed,
    visible: true,
  });
  state
}

fn shown(state: &OutputState) -> StageRenderer {
  let mut stage = StageRenderer::new();
  stage.set_state(state);
  stage
}

/// First and last column with bright pixels in the rows of the bottom bar.
fn ink(frame: &StageFrame) -> Option<(u32, u32)> {
  let is_bright =
    |x: u32| (1000..1075).any(|y| frame.rgba[((y * frame.width + x) * 4) as usize] > 150);
  let mut columns = (0..frame.width).filter(|x| is_bright(*x));
  let first = columns.next()?;
  Some((first, columns.next_back().unwrap_or(first)))
}

fn assert_near(got: u32, want: u32, what: &str) {
  assert!(got.abs_diff(want) <= 6, "{what}: {got}, not {want}");
}

#[test]
fn stage_ticker_runs_from_right_to_left_and_starts_over() {
  let mut stage = shown(&state("Welcome", TickerMode::Scroll, Some(200.0)));
  assert_eq!(
    ink(&stage.render(0, WIDTH)),
    None,
    "it starts outside at the right"
  );
  let (left, _) = ink(&stage.render(1_000, WIDTH)).unwrap();
  assert_near(left, 1_720, "after a second");
  let (left, right) = ink(&stage.render(5_000, WIDTH)).unwrap();
  assert_near(left, 920, "after five seconds");
  let width = right - left;
  assert!((120..260).contains(&width), "one line: {width}");
  // Out at the left edge, then again from the right.
  let round_ms = i64::from((WIDTH + width) * 1_000 / 200);
  let (_, right) = ink(&stage.render(round_ms - 300, WIDTH)).unwrap();
  assert!(right < 80, "{right}");
  let (left, _) = ink(&stage.render(round_ms + 1_000, WIDTH)).unwrap();
  assert!(left.abs_diff(1_720) <= 12, "the second round: {left}");
}

#[test]
fn stage_ticker_new_speed_goes_on_from_the_same_place() {
  let mut next = state("Welcome", TickerMode::Scroll, Some(200.0));
  next.template.transition.transition_type = TransitionKind::Fade;
  next.template.transition.duration_ms = 300.0;
  let mut stage = shown(&next);
  stage.render(0, WIDTH);
  let (left, _) = ink(&stage.render(5_000, WIDTH)).unwrap();
  assert_near(left, 920, "slow");
  next.message.as_mut().unwrap().speed_px_per_sec = Some(400.0);
  stage.set_state(&next);
  let (left, _) = ink(&stage.render(5_000, WIDTH)).unwrap();
  assert_near(
    left,
    920,
    "the change itself moves nothing, and nothing fades",
  );
  let (left, _) = ink(&stage.render(5_500, WIDTH)).unwrap();
  assert_near(left, 720, "fast");
}

#[test]
fn stage_ticker_new_text_starts_at_the_right_while_the_old_one_fades_out() {
  let mut next = state("Welcome", TickerMode::Scroll, Some(200.0));
  next.template.transition.transition_type = TransitionKind::Fade;
  next.template.transition.duration_ms = 1_000.0;
  let mut stage = shown(&next);
  stage.render(0, WIDTH);
  stage.render(5_000, WIDTH);
  next.message.as_mut().unwrap().text = "Coffee".to_string();
  stage.set_state(&next);
  stage.render(5_000, WIDTH);
  let (left, right) = ink(&stage.render(5_100, WIDTH)).unwrap();
  assert_near(left, 900, "the old one runs on");
  assert!(right < 1_300, "the new one is still faint: {right}");
  let (left, _) = ink(&stage.render(7_000, WIDTH)).unwrap();
  assert_near(left, 1_520, "only the new one is left");
}

#[test]
fn stage_ticker_long_text_and_line_breaks_are_one_line() {
  let text = "Please move the car  \n in front of the gate. ".repeat(12);
  let mut stage = shown(&state(&text, TickerMode::Scroll, Some(400.0)));
  stage.render(0, WIDTH);
  let frame = stage.render(6_000, WIDTH);
  let (left, right) = ink(&frame).unwrap();
  assert!(
    left < 40 && right > 1_880,
    "it fills the bar: {left} {right}"
  );
  // The bar is as high as for one line, so the row above it stays black.
  let above = ((980 * WIDTH + 900) * 4) as usize;
  assert_eq!(&frame.rgba[above..above + 3], &[0, 0, 0]);
}

#[test]
fn stage_ticker_runs_at_the_same_place_in_every_size() {
  let mut stage = shown(&state("Welcome", TickerMode::Scroll, Some(200.0)));
  stage.render(0, WIDTH);
  stage.render(0, 960);
  let (large, _) = ink(&stage.render(5_000, WIDTH)).unwrap();
  let small = stage.render(5_000, 960);
  let first = (0..small.width)
    .find(|x| (500..537).any(|y| small.rgba[((y * small.width + x) * 4) as usize] > 150));
  assert!(first.unwrap().abs_diff(large / 2) <= 4);
}

#[test]
fn stage_ticker_asks_for_frames_only_while_it_runs_on_screen() {
  let moves = |state: &OutputState| {
    let mut stage = shown(state);
    stage.render(0, WIDTH);
    stage.render(2_000, WIDTH);
    stage.needs_frame(2_016)
  };
  let running = state("Welcome", TickerMode::Scroll, None);
  assert!(moves(&running));
  assert!(!moves(&state("Welcome", TickerMode::Static, None)));
  assert!(!moves(&state(" \n ", TickerMode::Scroll, None)), "no text");
  let with = |change: fn(&mut OutputState)| {
    let mut state = running.clone();
    change(&mut state);
    state
  };
  assert!(!moves(&with(|s| s.show_state = ShowState::Black)));
  assert!(!moves(&with(|s| s.show_state = ShowState::Logo)));
  assert!(!moves(&with(|s| s.cleared.message = true)));
  assert!(!moves(&with(
    |s| s.message.as_mut().unwrap().visible = false
  )));
}

#[test]
fn stage_ticker_runs_on_under_black() {
  let mut next = state("Welcome", TickerMode::Scroll, Some(200.0));
  let mut stage = shown(&next);
  stage.render(0, WIDTH);
  next.show_state = ShowState::Black;
  stage.set_state(&next);
  assert_eq!(ink(&stage.render(1_000, WIDTH)), None);
  next.show_state = ShowState::Program;
  stage.set_state(&next);
  let (left, _) = ink(&stage.render(5_000, WIDTH)).unwrap();
  assert_near(left, 920, "after black");
}
