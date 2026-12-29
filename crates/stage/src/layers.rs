//! presenting_stage::layers -- Which layers of an `OutputState` are on screen (React OutputView).
//! Layer: stage  Rank: 2
//! Invariant: pure; a layer whose key did not change is not redrawn and does not fade.

use std::cmp::Ordering;

use presenting_core::output_diff::{
  OutputDiffResult, is_slide_background_hidden, resolve_effective_background,
};
use presenting_core::stage_host::{STAGE_HEIGHT, STAGE_WIDTH};
use presenting_core::types::{
  BackgroundSpec, InitialOutputMode, LayoutElement, OutputState, ShowState, TransitionKind,
};

/// Counter per layer; a counter goes up when that layer's picture changes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LayerKeys {
  /// Background layer.
  pub background: u64,
  /// Backgrounds that belong to the slide.
  pub slide_background: u64,
  /// Slide text and shapes.
  pub content: u64,
  /// Message bar.
  pub message: u64,
  /// Alert, timers and props.
  pub overlays: u64,
}

impl LayerKeys {
  /// Counts up the layers that `diff` marks as changed. Do not call it for the first state.
  pub fn bump(&mut self, diff: &OutputDiffResult) {
    self.background += u64::from(diff.background_changed);
    self.slide_background += u64::from(diff.slide_background_changed);
    self.content += u64::from(diff.content_changed);
    self.message += u64::from(diff.message_changed);
    self.overlays += u64::from(diff.overlays_changed);
  }
}

/// The layers to draw for one state, bottom first.
#[derive(Debug, Clone, PartialEq)]
pub struct LayerPlan<'a> {
  /// Full-screen background; `None` is black.
  pub background: Option<&'a BackgroundSpec>,
  /// The service video replaces background and slide.
  pub video: bool,
  /// Backgrounds that belong to the slide, lowest `z` first, inside the safe area.
  pub slide_backgrounds: Vec<&'a LayoutElement>,
  /// The slide's elements show (`foreground_elements`).
  pub content: bool,
  /// The message bar shows.
  pub message: bool,
  /// Alert, timers and props show, also above the logo (D38).
  pub overlays: bool,
  /// The logo cover shows.
  pub logo: bool,
  /// The black cover shows.
  pub black: bool,
}

/// Decides which layers of `state` show. A thumbnail ignores the idle logo.
#[must_use]
pub fn plan_layers(state: &OutputState, is_thumbnail: bool) -> LayerPlan<'_> {
  let idle_logo = is_idle_logo(state, is_thumbnail);
  let is_program = state.show_state == ShowState::Program;
  let shows_stage = (is_program || state.show_state == ShowState::Clear) && !idle_logo;
  let video = matches!(state.video_playback, Some(Some(_))) && !idle_logo;
  let shows_background = shows_stage && !video;
  LayerPlan {
    background: resolve_effective_background(state).filter(|_| shows_background),
    video,
    slide_backgrounds: if shows_background && !state.cleared.content {
      slide_backgrounds(state)
    } else {
      Vec::new()
    },
    content: is_program
      && !idle_logo
      && !video
      && !state.cleared.content
      && !foreground_elements(state).is_empty(),
    message: shows_stage
      && !state.cleared.message
      && state
        .message
        .as_ref()
        .is_some_and(|message| message.visible),
    overlays: state.show_state != ShowState::Black && !state.cleared.overlay,
    logo: state.show_state == ShowState::Logo || idle_logo,
    black: state.show_state == ShowState::Black,
  }
}

/// True when a Black or Logo cover hides the stage of `state`.
#[must_use]
pub fn is_covered(state: &OutputState, is_thumbnail: bool) -> bool {
  matches!(state.show_state, ShowState::Black | ShowState::Logo)
    || is_idle_logo(state, is_thumbnail)
}

/// Fade time of `state`'s template in milliseconds; 0 for thumbnails, reduced motion and no transition.
#[must_use]
pub fn fade_duration_ms(state: &OutputState, is_thumbnail: bool, reduced_motion: bool) -> f64 {
  let transition = &state.template.transition;
  if is_thumbnail || reduced_motion || transition.transition_type == TransitionKind::None {
    0.0
  } else {
    transition.duration_ms
  }
}

/// Visible elements of the slide that are not backgrounds, lowest `z` first.
#[must_use]
pub fn foreground_elements(state: &OutputState) -> Vec<&LayoutElement> {
  visible_elements(state, false)
}

/// Box for everything above the background as `(x, y, width, height)` in stage pixels.
///
/// The title-safe percentage is limited to 0..15 and taken off every side.
#[must_use]
pub fn safe_area(state: &OutputState) -> (f32, f32, f32, f32) {
  let share = state.safe_area_pct.unwrap_or(0.0).clamp(0.0, 15.0) / 100.0;
  let (width, height) = (f64::from(STAGE_WIDTH), f64::from(STAGE_HEIGHT));
  let (x, y) = (share * width, share * height);
  (
    x as f32,
    y as f32,
    (width - x * 2.0) as f32,
    (height - y * 2.0) as f32,
  )
}

/// True when nothing was shown yet and the logo stands in for the empty stage.
fn is_idle_logo(state: &OutputState, is_thumbnail: bool) -> bool {
  !is_thumbnail
    && state.show_state == ShowState::Program
    && state.idle_output == Some(Some(InitialOutputMode::Logo))
}

/// Slide-owned backgrounds, without the ones that the background layer hides or already draws.
fn slide_backgrounds(state: &OutputState) -> Vec<&LayoutElement> {
  if state.cleared.bg || is_slide_background_hidden(state) {
    return Vec::new();
  }
  let played = state.background.as_ref().map(|spec| spec.src.as_str());
  let mut elements = visible_elements(state, true);
  elements.retain(|element| played.is_none() || element.src.as_deref() != played);
  elements
}

/// Elements that are not hidden, only backgrounds or only the others, sorted by `z` (stable).
fn visible_elements(state: &OutputState, backgrounds: bool) -> Vec<&LayoutElement> {
  let all = state
    .content
    .elements
    .as_ref()
    .unwrap_or(&state.template.elements);
  let mut elements: Vec<&LayoutElement> = all
    .iter()
    .filter(|element| element.hidden != Some(true))
    .filter(|element| (element.is_background == Some(true)) == backgrounds)
    .collect();
  elements.sort_by(|a, b| a.z.partial_cmp(&b.z).unwrap_or(Ordering::Equal));
  elements
}
