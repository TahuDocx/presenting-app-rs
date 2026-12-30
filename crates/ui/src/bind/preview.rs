//! ui::bind::preview -- Live Preview panel on `ControlState` (React `PreviewPanel.tsx`).
//! Layer: ui  Rank: 4 (see `ui::bind`)
//! Invariant: every button changes the output state; the panel shows only what that state says.

use std::cell::Cell;
use std::collections::VecDeque;
use std::rc::Rc;
use std::time::{Duration, Instant};

use presenting_core::group_colors::{TransportDirection, build_flat_deck_slides};
use presenting_core::ports::Backend;
use presenting_core::stage_host::{StageFrame, StageRenderHost, WallClock};
use presenting_core::types::{AudioStatus, OutputState, ShowState};
use slint::{
  ComponentHandle, Image, PhysicalSize, RenderingState, Rgba8Pixel, SharedPixelBuffer, Timer,
  TimerMode,
};

use super::Studio;
use super::video_panel::live_width;
use crate::state::control::ControlState;
use crate::state::output::{ClearLayerTarget, ScreenTarget};
use crate::{ControlWindow, DisplayWindow, PreviewBridge};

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

/// Time between two frames of a fade or a video.
pub(super) const FRAME_TIME: Duration = Duration::from_millis(16);

/// How long a new picture waits for a window that is not drawn, for example a minimized one.
const PATIENCE: Duration = Duration::from_millis(250);

/// How long the preview waits for the Output to draw. A covered Output is never drawn.
const GIVE_WAY: Duration = Duration::from_millis(40);

/// Whether a window has drawn the last picture it got. Without waiting, a busy window falls some
/// pictures behind: nobody sees those, and they hold every buffer.
#[derive(Default)]
struct Pace {
  /// Slint tells when the window was drawn; the headless backend does not, and nothing waits there.
  is_watched: bool,
  /// When the picture was sent that the window has not drawn yet.
  sent_ms: Rc<Cell<Option<i64>>>,
  /// A newer picture waits for the window.
  is_behind: Rc<Cell<bool>>,
}

impl Pace {
  /// Listens to `window` from the first call on; `again` runs once it is ready for a waiting picture.
  fn watch(&mut self, window: &slint::Window, again: &Rc<dyn Fn()>) {
    if self.is_watched {
      return;
    }
    let (sent_ms, is_behind) = (Rc::clone(&self.sent_ms), Rc::clone(&self.is_behind));
    let again = Rc::clone(again);
    let watched = window.set_rendering_notifier(move |step, _| {
      if matches!(step, RenderingState::AfterRendering) {
        sent_ms.set(None);
        if is_behind.get() {
          let again = Rc::clone(&again);
          Timer::single_shot(Duration::ZERO, move || again()); // not while the window is drawn
        }
      }
    });
    self.is_watched = watched.is_ok();
  }

  fn sent(&self, now_ms: i64) {
    self.sent_ms.set(self.is_watched.then_some(now_ms));
  }

  fn is_waiting(&self, now_ms: i64) -> bool {
    self.waits_less_than(PATIENCE, now_ms)
  }

  /// True when the last picture is not drawn yet and was sent less than `time` ago.
  fn waits_less_than(&self, time: Duration, now_ms: i64) -> bool {
    let sent_ms = self.sent_ms.get();
    sent_ms.is_some_and(|sent_ms| now_ms - sent_ms < time.as_millis() as i64)
  }
}

/// Who may draw: while both windows move, the preview takes every second picture. Drawing Control costs
/// more time than the picture itself, and Windows drew it two or three times for each Output picture.
#[derive(Default)]
struct Turns {
  /// Output pictures since the last one of the preview.
  output: u32,
}

impl Turns {
  /// Notes whether the Output got a picture.
  fn count(&mut self, is_new: bool) {
    self.output += u32::from(is_new);
  }

  /// True while the preview has to leave the time to the Output.
  fn is_held(&self, output: &Pace, now_ms: i64) -> bool {
    self.output < 2 && output.waits_less_than(GIVE_WAY, now_ms)
  }

  /// The preview got its picture.
  fn start_again(&mut self) {
    self.output = 0;
  }
}

/// One place that shows the stage, with its last picture.
#[derive(Default)]
struct Screen {
  /// Width of the last picture; 0 while the place is not on screen.
  width: u32,
  picture: Picture,
  pace: Pace,
}

impl Screen {
  /// The picture to show now at `width` pixels, or `None` to keep the last one. A held change is not lost.
  fn next(
    &mut self,
    host: &mut dyn StageRenderHost,
    now_ms: i64,
    width: u32,
    is_due: bool,
    is_held: bool,
  ) -> Option<Image> {
    let was_behind = self.pace.is_behind.get();
    let is_behind = width > 0 && (was_behind || is_due || width != self.width);
    self.width = width;
    if !is_behind || is_held || self.pace.is_waiting(now_ms) {
      self.pace.is_behind.set(is_behind);
      return None;
    }
    self.pace.is_behind.set(false);
    self.pace.sent(now_ms);
    Some(self.picture.next(&host.render(now_ms, width)))
  }
}

/// The renderer behind the preview and the Output window. One for both: they show the same moment, and
/// a video is read once.
pub(super) struct PreviewStage {
  host: Box<dyn StageRenderHost>,
  preview: Screen,
  output: Option<(slint::Weak<DisplayWindow>, Screen)>,
  turns: Turns,
  /// Clock of the fades: the system clock can jump.
  start: Instant,
  /// Runs only while something moves.
  timer: Timer,
}

impl PreviewStage {
  pub(super) fn new(host: Box<dyn StageRenderHost>) -> Self {
    Self {
      host,
      preview: Screen::default(),
      output: None,
      turns: Turns::default(),
      start: Instant::now(),
      timer: Timer::default(),
    }
  }

  /// Draw for `output` too from now on, or no longer.
  pub(super) fn set_output(&mut self, output: Option<&DisplayWindow>) {
    self.output = output.map(|window| (window.as_weak(), Screen::default()));
  }

  /// Bring the pictures up to date and, while it moves, call `again` for the next frame.
  pub(super) fn show(
    &mut self,
    window: &ControlWindow,
    output: &OutputState,
    again: &Rc<dyn Fn()>,
  ) {
    self.draw(window, output, again);
    let output = self.output.as_ref();
    let output_is_behind = output.map(|(_, screen)| screen.pace.is_behind.get());
    let is_behind = self.preview.pace.is_behind.get() || output_is_behind == Some(true);
    let is_moving = is_behind || self.host.is_playing() || self.host.needs_frame(self.now_ms());
    let interval = next_look(self.preview.pace.is_behind.get(), output_is_behind);
    look_again(&self.timer, is_moving.then_some(interval), again);
  }

  fn now_ms(&self) -> i64 {
    elapsed_ms(self.start)
  }

  /// Draw `output` as wide as the panel and the Output window show it, unless their last picture is
  /// still right.
  fn draw(&mut self, window: &ControlWindow, output: &OutputState, again: &Rc<dyn Fn()>) {
    let now_ms = self.now_ms();
    let bridge = window.global::<PreviewBridge>();
    // One picture for the panel and the player of a service video, which is mostly larger.
    let width = bridge.get_stage_width().max(live_width(window)) * window.window().scale_factor();
    let width = width.round() as u32; // 0 while the panel is not on screen
    let output_window = self.output.as_mut();
    let output_window = output_window.and_then(|(weak, screen)| Some((weak.upgrade()?, screen)));
    let output_width = output_window
      .as_ref()
      .map_or(0, |(window, _)| fitting_width(window.window().size()));
    if width == 0 && output_width == 0 {
      return;
    }
    self.host.set_state(output);
    let is_due = self.host.needs_frame(now_ms); // asked once: the first picture answers it
    let host = self.host.as_mut();
    let mut is_held = false;
    if let Some((window, screen)) = output_window {
      screen.pace.watch(window.window(), again);
      let picture = screen.next(host, now_ms, output_width, is_due, false);
      self.turns.count(picture.is_some());
      if let Some(picture) = picture {
        window.set_frame(picture);
      }
      is_held = self.turns.is_held(&screen.pace, now_ms);
    }
    self.preview.pace.watch(window.window(), again);
    if let Some(picture) = self.preview.next(host, now_ms, width, is_due, is_held) {
      self.turns.start_again();
      bridge.set_frame(picture);
    }
  }

  /// The renderer, for the slide cards.
  pub(super) fn host(&mut self) -> &mut dyn StageRenderHost {
    self.host.as_mut()
  }
}

/// The Stage or Confidence window with its own renderer: it shows other things than the preview, and
/// changes only with the state and the seconds.
pub(super) struct TextWindow {
  window: slint::Weak<DisplayWindow>,
  host: Box<dyn StageRenderHost>,
  screen: Screen,
  start: Instant,
  /// Runs only while a timer blinks or a picture waits.
  timer: Timer,
}

impl TextWindow {
  pub(super) fn new(window: &DisplayWindow, host: Box<dyn StageRenderHost>) -> Self {
    Self {
      window: window.as_weak(),
      host,
      screen: Screen::default(),
      start: Instant::now(),
      timer: Timer::default(),
    }
  }

  /// Bring the picture up to date and, while it moves, call `again` for the next one.
  pub(super) fn show(&mut self, output: &OutputState, clock: WallClock, again: &Rc<dyn Fn()>) {
    let Some(window) = self.window.upgrade() else {
      return;
    };
    let now_ms = elapsed_ms(self.start);
    let host = self.host.as_mut();
    host.set_clock(clock);
    host.set_state(output);
    let is_due = host.needs_frame(now_ms);
    let width = fitting_width(window.window().size());
    self.screen.pace.watch(window.window(), again);
    if let Some(picture) = self.screen.next(host, now_ms, width, is_due, false) {
      window.set_frame(picture);
    }
    let is_behind = self.screen.pace.is_behind.get();
    let interval = next_look(is_behind, None);
    let is_moving = width > 0 && (is_behind || self.host.needs_frame(now_ms));
    look_again(&self.timer, is_moving.then_some(interval), again);
  }
}

/// Milliseconds since `start`.
fn elapsed_ms(start: Instant) -> i64 {
  i64::try_from(start.elapsed().as_millis()).unwrap_or(i64::MAX)
}

/// Let `timer` call `again` every `interval`, or stop it.
fn look_again(timer: &Timer, interval: Option<Duration>, again: &Rc<dyn Fn()>) {
  match (interval, timer.running()) {
    (Some(interval), false) => {
      let again = Rc::clone(again);
      timer.start(TimerMode::Repeated, interval, move || again());
    }
    (Some(interval), true) if timer.interval() != interval => timer.set_interval(interval),
    (None, true) => timer.stop(),
    _ => {}
  }
}

/// Time until the pictures are looked at again while something moves. `output` is `None` while the window
/// is closed.
///
/// A window that is behind calls when it is ready. A quick timer would hold it up: Windows draws a window
/// only when no timer is due. One window that is never drawn, for example a minimized one, must not slow
/// the other one down.
fn next_look(preview_is_behind: bool, output_is_behind: Option<bool>) -> Duration {
  if preview_is_behind && output_is_behind != Some(false) {
    PATIENCE
  } else {
    FRAME_TIME
  }
}

/// Width of the largest 16:9 picture inside a window of this size.
fn fitting_width(size: PhysicalSize) -> u32 {
  let by_height = u64::from(size.height) * 16 / 9;
  size.width.min(u32::try_from(by_height).unwrap_or(u32::MAX))
}

/// `frame` as a picture for Slint.
pub(super) fn to_image(frame: &StageFrame) -> Image {
  Image::from_rgba8_premultiplied(to_pixels(frame))
}

fn to_pixels(frame: &StageFrame) -> SharedPixelBuffer<Rgba8Pixel> {
  SharedPixelBuffer::clone_from_slice(&frame.rgba, frame.width, frame.height)
}

/// Buffers of a `Picture`, 8 MB each for full HD: the picture on screen, the one before it, one to fill.
const BUFFERS: usize = 3;

/// A picture that changes all the time. It fills its buffers in turn: Slint holds a picture until the
/// window is drawn again (see `Pace`). Writing into a buffer that is still held copies
/// it first, which takes 50 ms for full HD in a build without optimization; a free one takes 0.2 ms.
#[derive(Default)]
struct Picture {
  /// The oldest first.
  buffers: VecDeque<SharedPixelBuffer<Rgba8Pixel>>,
}

impl Picture {
  /// `frame` for Slint. Images given out before keep their pixels.
  fn next(&mut self, frame: &StageFrame) -> Image {
    let size = (frame.width, frame.height);
    let is_full = self.buffers.len() == BUFFERS;
    let oldest = is_full.then(|| self.buffers.pop_front()).flatten();
    let pixels = match oldest.filter(|spare| (spare.width(), spare.height()) == size) {
      Some(mut spare) => {
        spare.make_mut_bytes().copy_from_slice(&frame.rgba);
        spare
      }
      None => to_pixels(frame),
    };
    self.buffers.push_back(pixels.clone());
    Image::from_rgba8_premultiplied(pixels)
  }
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
  let slides = build_flat_deck_slides(state.active_deck.as_ref());
  bridge.set_has_slides(!slides.is_empty());
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
  use super::*;

  #[test]
  fn a_changing_picture_shows_each_frame_and_leaves_the_earlier_ones_alone() {
    let mut picture = Picture::default();
    // The size changes in the middle; every buffer is used twice in each size.
    let frames: Vec<(u8, u32)> = (1..=24)
      .map(|value| (value, if value < 13 { 32 } else { 16 }))
      .collect();
    let images: Vec<Image> = frames
      .iter()
      .map(|(value, width)| {
        let mut frame = StageFrame::black(*width);
        frame.rgba.fill(*value);
        picture.next(&frame)
      })
      .collect();
    for ((value, width), image) in frames.iter().zip(&images) {
      let pixels = image.to_rgba8_premultiplied().unwrap();
      assert_eq!(pixels.width(), *width);
      assert!(pixels.as_bytes().iter().all(|byte| byte == value));
    }
  }

  /// Notes the time of every picture it draws.
  #[derive(Default)]
  struct FakeStage(Vec<i64>);

  impl StageRenderHost for FakeStage {
    fn set_state(&mut self, _state: &OutputState) {}
    fn set_clock(&mut self, _clock: presenting_core::stage_host::WallClock) {}
    fn needs_frame(&self, _now_ms: i64) -> bool {
      false
    }
    fn render(&mut self, now_ms: i64, width: u32) -> StageFrame {
      self.0.push(now_ms);
      StageFrame::black(width)
    }
    fn render_thumbnail(
      &mut self,
      _state: &OutputState,
      width: u32,
    ) -> presenting_core::stage_host::Thumbnail {
      presenting_core::stage_host::Thumbnail {
        frame: StageFrame::black(width),
        is_complete: true,
      }
    }
    fn thumbnails_changed(&mut self) -> bool {
      false
    }
  }

  #[test]
  fn a_new_picture_waits_until_the_last_one_was_drawn() {
    let mut host = FakeStage::default();
    let mut screen = Screen::default();
    screen.pace.is_watched = true;
    let was_drawn = Rc::clone(&screen.pace.sent_ms);
    let mut next = |now, width, is_due| {
      let picture = screen.next(&mut host, now, width, is_due, false);
      picture.is_some()
    };

    assert!(next(0, 32, false), "the first picture");
    assert!(!next(16, 32, true), "the window has not drawn it yet");
    assert!(!next(32, 32, false));
    was_drawn.set(None);
    assert!(next(48, 32, false), "the change from before is not lost");
    was_drawn.set(None);
    assert!(!next(64, 32, false), "nothing changed");

    // A minimized window is never drawn: go on slowly.
    assert!(next(80, 32, true));
    assert!(!next(329, 32, true));
    assert!(next(330, 32, false));

    // Off screen nothing is drawn or awaited; back on screen it shows the present state.
    was_drawn.set(None);
    assert!(!next(500, 0, true));
    assert!(next(516, 32, false));
    assert_eq!(host.0, [0, 48, 80, 330, 516]);
    assert!(!screen.pace.is_behind.get());
  }

  /// Both windows, asked every 16 ms while something moves; `draws` is false for a covered Output.
  /// Gives the times of the pictures for the Output and for the preview.
  fn both(times: &[(i64, bool)], draws: bool) -> (Vec<i64>, Vec<i64>) {
    let (mut for_output, mut for_preview) = (FakeStage::default(), FakeStage::default());
    let (mut output, mut preview) = (Screen::default(), Screen::default());
    output.pace.is_watched = true;
    preview.pace.is_watched = true;
    let mut turns = Turns::default();
    for (now, is_due) in times {
      let picture = output.next(&mut for_output, *now, 64, *is_due, false);
      turns.count(picture.is_some());
      let is_held = turns.is_held(&output.pace, *now);
      if preview
        .next(&mut for_preview, *now, 32, *is_due, is_held)
        .is_some()
      {
        turns.start_again();
        preview.pace.sent_ms.set(None);
      }
      if draws {
        output.pace.sent_ms.set(None); // drawn before the next look
      }
    }
    (for_output.0, for_preview.0)
  }

  #[test]
  fn the_preview_takes_every_second_picture_while_the_output_moves() {
    let moving: Vec<_> = (0..10).map(|look| (look * 16, true)).collect();
    let (output, preview) = both(&moving, true);
    assert_eq!(output.len(), 10);
    assert_eq!(preview, [16, 48, 80, 112, 144]);
  }

  #[test]
  fn the_preview_still_gets_the_last_change() {
    let once = [(0, true), (16, false), (32, false), (48, false)];
    let (output, preview) = both(&once, true);
    assert_eq!(output, [0]);
    assert_eq!(preview, [16], "at the next look, and only once");
  }

  #[test]
  fn a_covered_output_does_not_hold_the_preview_up() {
    let moving: Vec<_> = (0..20).map(|look| (look * 16, true)).collect();
    let (output, preview) = both(&moving, false);
    assert_eq!(output, [0, 256]);
    assert!(preview.len() >= 14, "{preview:?}");
  }

  #[test]
  fn a_minimized_control_window_does_not_slow_the_output_down() {
    assert_eq!(next_look(true, Some(false)), FRAME_TIME);
    assert_eq!(next_look(false, Some(true)), FRAME_TIME);
    assert_eq!(next_look(true, Some(true)), PATIENCE);
    assert_eq!(next_look(true, None), PATIENCE);
    assert_eq!(next_look(false, None), FRAME_TIME);
  }

  #[test]
  fn a_picture_uses_its_buffers_again_while_the_last_ones_are_still_held() {
    let mut picture = Picture::default();
    let mut places = Vec::new();
    let mut shown = Vec::new();
    for _ in 0..=2 * BUFFERS {
      let image = picture.next(&StageFrame::black(32));
      places.push(image.to_rgba8_premultiplied().unwrap().as_bytes().as_ptr());
      shown.push(image);
      if shown.len() == BUFFERS {
        shown.remove(0);
      }
    }
    assert_eq!(places[..BUFFERS], places[BUFFERS..2 * BUFFERS]);
    assert_eq!(places[0], places[2 * BUFFERS]);
  }
}
