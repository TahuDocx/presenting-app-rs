//! ui::bind::preview -- Live Preview panel on `ControlState` (React `PreviewPanel.tsx`).
//! Layer: ui  Rank: 4 (see `ui::bind`)
//! Invariant: every button changes the output state; the panel shows only what that state says.

use std::rc::Rc;
use std::time::{Duration, Instant};

use presenting_core::group_colors::{TransportDirection, build_flat_deck_slides};
use presenting_core::ports::Backend;
use presenting_core::stage_host::{StageFrame, StageRenderHost};
use presenting_core::timers::format_timer_clock;
use presenting_core::types::{AudioStatus, OutputState, ShowState};
use slint::{ComponentHandle, Image, SharedPixelBuffer, Timer, TimerMode};

use super::Studio;
use crate::state::control::ControlState;
use crate::state::output::{ClearLayerTarget, ScreenTarget};
use crate::{ControlWindow, PreviewBridge};

/// Connect the panel's callbacks and the transport of the window.
pub(super) fn wire(window: &ControlWindow, studio: &Rc<Studio>) {
  let step = || {
    let st = Rc::clone(studio);
    let weak = window.as_weak();
    move |direction: TransportDirection| {
      if let Some(window) = weak.upgrade() {
        window.invoke_focus_keys();
      }
      st.dispatch(move |state, be| state.step_slide(be, direction));
    }
  };
  let by_delta = step();
  window.on_step_slide(move |delta| {
    by_delta(if delta < 0 {
      TransportDirection::Prev
    } else {
      TransportDirection::Next
    });
  });
  let next_group = step();
  window.on_next_group_clicked(move || next_group(TransportDirection::NextGroup));

  let bridge = window.global::<PreviewBridge>();
  let st = Rc::clone(studio);
  bridge.on_stage_resized(move || st.draw_stage());
  let st = Rc::clone(studio);
  bridge.on_clear_toggled(move || {
    st.dispatch(|state, be| state.output.toggle_clear_hold(be));
  });
  let st = Rc::clone(studio);
  bridge.on_screen_toggled(move |screen| {
    let target = if screen == "logo" {
      ScreenTarget::Logo
    } else {
      ScreenTarget::Black
    };
    st.dispatch(move |state, be| state.output.toggle_screen_override(be, target));
  });
  let st = Rc::clone(studio);
  bridge.on_layer_clicked(move |layer| {
    let target = match layer.as_str() {
      "content" => ClearLayerTarget::Content,
      "bg" => ClearLayerTarget::Bg,
      "message" => ClearLayerTarget::Message,
      "overlay" => ClearLayerTarget::Overlay,
      "audio" => ClearLayerTarget::Audio,
      _ => return,
    };
    st.dispatch(move |state, be| state.output.clear_layer(be, target));
  });
  let st = Rc::clone(studio);
  bridge.on_clear_all(move || st.dispatch(clear_all));
  let st = Rc::clone(studio);
  bridge.on_lock_toggled(move || st.dispatch(|state, be| state.toggle_output_lock(be)));
}

/// React `handleClearAll`: leave Black, Logo and Clear, then clear every layer.
pub(super) fn clear_all(state: &mut ControlState, be: &dyn Backend) {
  let output = &state.output.output_state;
  if output.show_state != ShowState::Program || is_clear_active(state) {
    state.output.set_output(be, |next| {
      next.show_state = ShowState::Program;
      next.clear_held = Some(false);
    });
  }
  state.output.clear_layer(be, ClearLayerTarget::All);
}

/// React `is_clear_active`.
pub(super) fn is_clear_active(state: &ControlState) -> bool {
  let output = &state.output.output_state;
  output
    .clear_held
    .unwrap_or(output.show_state == ShowState::Clear)
}

/// Time between two frames of a fade.
const FRAME_TIME: Duration = Duration::from_millis(16);

/// The renderer behind the preview picture and the width it drew last.
pub(super) struct PreviewStage {
  host: Box<dyn StageRenderHost>,
  width: u32,
  /// Clock of the fades: the system clock can jump.
  start: Instant,
  /// Runs only while something moves.
  timer: Timer,
}

impl PreviewStage {
  pub(super) fn new(host: Box<dyn StageRenderHost>) -> Self {
    Self {
      host,
      width: 0,
      start: Instant::now(),
      timer: Timer::default(),
    }
  }

  /// Bring the picture up to date and, while it moves, call `again` for the next frame.
  pub(super) fn show(
    &mut self,
    window: &ControlWindow,
    output: &OutputState,
    again: impl FnMut() + 'static,
  ) {
    self.draw(window, output);
    let is_moving = self.host.needs_frame(self.now_ms());
    match (is_moving, self.timer.running()) {
      (true, false) => self.timer.start(TimerMode::Repeated, FRAME_TIME, again),
      (false, true) => self.timer.stop(),
      _ => {}
    }
  }

  fn now_ms(&self) -> i64 {
    i64::try_from(self.start.elapsed().as_millis()).unwrap_or(i64::MAX)
  }

  /// Draw `output` as wide as the panel shows it, unless the last picture is still right.
  fn draw(&mut self, window: &ControlWindow, output: &OutputState) {
    let now_ms = self.now_ms();
    let bridge = window.global::<PreviewBridge>();
    let width = bridge.get_stage_width() * window.window().scale_factor();
    let width = width.round() as u32;
    if width == 0 {
      return; // the panel is not on screen
    }
    self.host.set_state(output);
    if width == self.width && !self.host.needs_frame(now_ms) {
      return;
    }
    self.width = width;
    let frame = self.host.render(now_ms, width);
    bridge.set_frame(to_image(&frame));
  }

  /// The renderer, for the slide cards.
  pub(super) fn host(&mut self) -> &mut dyn StageRenderHost {
    self.host.as_mut()
  }
}

/// `frame` as a picture for Slint.
pub(super) fn to_image(frame: &StageFrame) -> Image {
  let pixels = SharedPixelBuffer::clone_from_slice(&frame.rgba, frame.width, frame.height);
  Image::from_rgba8_premultiplied(pixels)
}

/// Copy the state to the panel's properties.
pub(super) fn refresh(window: &ControlWindow, state: &ControlState) {
  let bridge = window.global::<PreviewBridge>();
  let output = &state.output.output_state;
  let lines = &output.content.lines;
  window.set_output_locked(state.output_locked);

  let cleared = &output.cleared;
  let has_elements = output.content.elements.as_ref();
  let has_content = !lines.is_empty() || has_elements.is_some_and(|list| !list.is_empty());
  window.set_layer_content(!cleared.content && has_content);
  let fallback = !cleared.bg && output.empty_background.is_some();
  window.set_layer_bg(output.background.is_some() || fallback);
  let message = output.message.as_ref().is_some_and(|m| m.visible);
  window.set_layer_message(!cleared.message && message);
  let overlay = output.alert.as_ref().is_some_and(|alert| alert.visible)
    || output.timers.iter().any(|timer| timer.show_on_output)
    || output.props.iter().flatten().any(|prop| prop.visible);
  window.set_layer_overlay(!cleared.overlay && overlay);
  window.set_layer_audio(!cleared.audio && output.audio.status != AudioStatus::Idle);

  bridge.set_clear_active(is_clear_active(state));
  let screen = match output.show_state {
    ShowState::Black => "black",
    ShowState::Logo => "logo",
    ShowState::Program | ShowState::Clear => "program",
  };
  bridge.set_show_state(screen.into());
  let countdown = output
    .timers
    .iter()
    .find(|timer| timer.show_on_output)
    .map(|timer| format_timer_clock(timer, state.now_ms, state.utc_offset_minutes, false).text);
  bridge.set_countdown_text(countdown.unwrap_or_default().into());
  let slides = build_flat_deck_slides(state.active_deck.as_ref());
  bridge.set_has_slides(!slides.is_empty());
}
