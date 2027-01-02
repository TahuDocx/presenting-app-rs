//! ui::bind::preview -- Live Preview panel on `ControlState` (React `PreviewPanel.tsx`).
//! Layer: ui  Rank: 4 (see `ui::bind`)
//! Invariant: every button changes the output state; the panel shows only what that state says.

use std::cell::Cell;
use std::collections::VecDeque;
use std::rc::Rc;
use std::time::{Duration, Instant};

use presenting_core::group_colors::{TransportDirection, build_flat_deck_slides};
use presenting_core::ports::Backend;
use presenting_core::screens::MAIN_SCREEN_ID;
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
  bridge.on_output_chosen(move |index| {
    st.dispatch(move |state, _| state.preview_shows_second = index == 1);
  });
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

/// How long the others wait until a window has drawn its picture. Windows draws covered windows too, but no
/// minimized ones; on other systems a covered window may wait.
const GIVE_WAY: Duration = Duration::from_millis(40);

/// The least time between two pictures of one window: a screen shows no more than about 60 a second.
const SHORTEST_GAP: Duration = Duration::from_millis(15);

/// Wished time between two pictures, in milliseconds. All windows share one thread, and it draws about 100
/// pictures a second in a development build. The window that waited longest, measured by its wish, is next.
/// Drawing Control costs more than drawing an output, and only the operator sees the preview.
const MAIN_WISH_MS: f64 = 14.0;
const SECOND_WISH_MS: f64 = 33.0;
const PREVIEW_WISH_MS: f64 = 120.0;

/// Widths at which videos are read (`presenting_stage::video`): a picture of this width needs no scaling,
/// which costs more than all the rest of it.
const VIDEO_WIDTHS: [u32; 4] = [640, 960, 1280, 1920];

/// Whether a window has drawn the last picture it got. Without waiting, a busy window falls some
/// pictures behind: nobody sees those, and they hold every buffer.
#[derive(Default)]
struct Pace {
  /// Slint tells when the window was drawn; the headless backend does not, and nothing waits there.
  is_watched: bool,
  /// When the picture was sent that the window has not drawn yet.
  sent_ms: Rc<Cell<Option<i64>>>,
  /// The window did not draw the picture before the last one, so nobody waits for it.
  is_asleep: bool,
}

impl Pace {
  /// Listens to `window` from the first call on; after each new picture, `again` runs when somebody waits.
  fn watch(&mut self, window: &slint::Window, waits: &Rc<Cell<bool>>, again: &Rc<dyn Fn()>) {
    if self.is_watched {
      return;
    }
    let (sent_ms, waits) = (Rc::clone(&self.sent_ms), Rc::clone(waits));
    let again = Rc::clone(again);
    let watched = window.set_rendering_notifier(move |step, _| {
      if matches!(step, RenderingState::AfterRendering) && sent_ms.take().is_some() && waits.get() {
        let again = Rc::clone(&again);
        Timer::single_shot(Duration::ZERO, move || again()); // not while the window is drawn
      }
    });
    self.is_watched = watched.is_ok();
  }

  fn sent(&mut self, now_ms: i64) {
    self.is_asleep = self.sent_ms.get().is_some();
    self.sent_ms.set(self.is_watched.then_some(now_ms));
  }

  /// The window still has to draw its last picture. One that is never drawn gets a new one now and then.
  fn is_waiting(&self, now_ms: i64) -> bool {
    self.waits_less_than(PATIENCE, now_ms)
  }

  /// The window draws its last picture just now: nothing else may take the thread.
  fn is_drawing(&self, now_ms: i64) -> bool {
    !self.is_asleep && self.waits_less_than(GIVE_WAY, now_ms)
  }

  /// True when the last picture is not drawn yet and was sent less than `time` ago.
  fn waits_less_than(&self, time: Duration, now_ms: i64) -> bool {
    let sent_ms = self.sent_ms.get();
    sent_ms.is_some_and(|sent_ms| now_ms - sent_ms < time.as_millis() as i64)
  }
}

/// One place that shows the stage, with its last picture.
#[derive(Default)]
struct Screen {
  /// Width of the last picture; 0 while the place is not on screen.
  width: u32,
  picture: Picture,
  pace: Pace,
  /// Something changed since the last picture.
  is_behind: bool,
  /// When it got its last picture.
  last_ms: Option<i64>,
}

impl Screen {
  /// Notes that the place is `width` pixels wide now, and whether what it shows has changed.
  fn note(&mut self, width: u32, is_due: bool) {
    self.is_behind = width > 0 && (self.is_behind || is_due || width != self.width);
    self.width = width;
  }

  /// Whether it may get a picture now.
  fn is_ready(&self, now_ms: i64) -> bool {
    self.is_behind && self.early_ms(now_ms) == 0 && !self.pace.is_waiting(now_ms)
  }

  /// Milliseconds until `SHORTEST_GAP` has passed since the last picture.
  fn early_ms(&self, now_ms: i64) -> i64 {
    let last_ms = self.last_ms.filter(|_| self.pace.is_watched);
    let gap = SHORTEST_GAP.as_millis() as i64;
    last_ms.map_or(0, |last_ms| (last_ms + gap - now_ms).max(0))
  }

  /// Turns `frame`, drawn at `now_ms`, into its picture.
  fn take(&mut self, frame: &StageFrame, now_ms: i64) -> Image {
    self.is_behind = false;
    self.last_ms = Some(now_ms);
    self.pace.sent(now_ms);
    self.picture.next(frame)
  }
}

/// What to do now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Turn {
  /// Draw for this place.
  Draw(usize),
  /// The next place gets its picture in so many milliseconds. Another one would take the thread from it.
  In(i64),
  /// A window draws, or nothing changed.
  Nobody,
}

/// Who gets the next picture: of the `screens` that are behind, with their wishes in milliseconds, the one that
/// waited longest; the first one when they are equal.
fn next_turn(screens: &[(&Screen, f64)], now_ms: i64) -> Turn {
  if screens
    .iter()
    .any(|(screen, _)| screen.pace.is_drawing(now_ms))
  {
    return Turn::Nobody;
  }
  let mut next = None;
  for (index, (screen, wish_ms)) in screens.iter().enumerate() {
    if !screen.is_behind || screen.pace.is_waiting(now_ms) {
      continue;
    }
    let waited = screen
      .last_ms
      .map_or(f64::INFINITY, |last_ms| (now_ms - last_ms) as f64 / wish_ms);
    if next.is_none_or(|(_, longest)| waited > longest) {
      next = Some((index, waited));
    }
  }
  next.map_or(Turn::Nobody, |(index, _)| {
    match screens[index].0.early_ms(now_ms) {
      0 => Turn::Draw(index),
      early_ms => Turn::In(early_ms),
    }
  })
}

/// An open audience output.
struct Output {
  /// `MAIN_SCREEN_ID` or `SECOND_SCREEN_ID`.
  id: &'static str,
  window: slint::Weak<DisplayWindow>,
  screen: Screen,
}

/// The renderer behind the preview and the audience outputs. One for all: they show the same moment, and
/// a video is read once.
pub(super) struct PreviewStage {
  host: Box<dyn StageRenderHost>,
  preview: Screen,
  /// The output that the preview shows.
  preview_id: &'static str,
  /// The open outputs, the main one first.
  outputs: Vec<Output>,
  /// Some window waits for a picture.
  waits: Rc<Cell<bool>>,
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
      preview_id: MAIN_SCREEN_ID,
      outputs: Vec::new(),
      waits: Rc::default(),
      start: Instant::now(),
      timer: Timer::default(),
    }
  }

  /// Draw the output `id` for `window` too from now on, or no longer.
  pub(super) fn set_output(&mut self, id: &'static str, window: Option<&DisplayWindow>) {
    self.outputs.retain(|output| output.id != id);
    self.outputs.extend(window.map(|window| Output {
      id,
      window: window.as_weak(),
      screen: Screen::default(),
    }));
    self.outputs.sort_by_key(|output| output.id);
  }

  /// Bring the pictures up to date and, while something moves, call `again` for the next ones. The preview
  /// shows the output `preview_id`.
  pub(super) fn show(
    &mut self,
    window: &ControlWindow,
    output: &OutputState,
    preview_id: &'static str,
    again: &Rc<dyn Fn()>,
  ) {
    if self.preview_id != preview_id {
      self.preview_id = preview_id;
      self.preview.is_behind = true;
    }
    let next_in = self.draw(window, output, again);
    let is_moving =
      self.waits.get() || self.host.is_playing() || self.host.needs_frame(self.now_ms());
    let interval = next_in.map_or(FRAME_TIME, |ms| Duration::from_millis(ms.unsigned_abs()));
    look_again(&self.timer, is_moving.then_some(interval), again);
  }

  fn now_ms(&self) -> i64 {
    elapsed_ms(self.start)
  }

  /// Draw `output` for the window whose turn it is, as wide as it shows it. When that one has drawn it, `again`
  /// runs for the next one. Without a real screen all of them are drawn at once. Gives the milliseconds until
  /// the next picture when it is too early for it.
  fn draw(
    &mut self,
    window: &ControlWindow,
    output: &OutputState,
    again: &Rc<dyn Fn()>,
  ) -> Option<i64> {
    let bridge = window.global::<PreviewBridge>();
    // One picture for the panel and the player of a service video, which is mostly larger.
    let width = bridge.get_stage_width().max(live_width(window)) * window.window().scale_factor();
    let width = if window.window().is_minimized() {
      0
    } else {
      width.round() as u32 // 0 while the panel is not on screen
    };
    self
      .outputs
      .retain(|output| output.window.upgrade().is_some());
    if width == 0 && self.outputs.is_empty() {
      self.waits.set(false);
      return None;
    }
    self.host.set_state(output);
    let is_due = self.host.needs_frame(self.now_ms()); // asked once: the first picture answers it
    let is_playing = self.host.is_playing();
    for output in &mut self.outputs {
      if let Some(window) = output.window.upgrade() {
        let (waits, screen) = (&self.waits, &mut output.screen);
        screen.pace.watch(window.window(), waits, again);
        screen.note(output_width(window.window(), is_playing), is_due);
      }
    }
    self.preview.pace.watch(window.window(), &self.waits, again);
    self.preview.note(width, is_due);

    let next_in = loop {
      let now_ms = self.now_ms();
      let mut screens: Vec<_> = self
        .outputs
        .iter()
        .map(|output| (&output.screen, wish_ms(output.id)))
        .collect();
      screens.push((&self.preview, PREVIEW_WISH_MS));
      let turn = match next_turn(&screens, now_ms) {
        Turn::Draw(turn) => turn,
        Turn::In(ms) => break Some(ms),
        Turn::Nobody => break None,
      };
      let is_watched = if let Some(output) = self.outputs.get_mut(turn) {
        let frame = self
          .host
          .render_screen(output.id, now_ms, output.screen.width);
        if let Some(window) = output.window.upgrade() {
          window.set_frame(output.screen.take(&frame, now_ms));
        }
        self.host.recycle(frame);
        output.screen.pace.is_watched
      } else {
        let frame = self
          .host
          .render_screen(self.preview_id, now_ms, self.preview.width);
        bridge.set_frame(self.preview.take(&frame, now_ms));
        self.host.recycle(frame);
        self.preview.pace.is_watched
      };
      if is_watched {
        break None; // Windows draws it first
      }
    };
    let mut outputs = self.outputs.iter();
    let waits = self.preview.is_behind || outputs.any(|output| output.screen.is_behind);
    self.waits.set(waits);
    next_in
  }

  /// The renderer, for the slide cards.
  pub(super) fn host(&mut self) -> &mut dyn StageRenderHost {
    self.host.as_mut()
  }
}

/// Wished time between two pictures of the output `id`.
fn wish_ms(id: &str) -> f64 {
  if id == MAIN_SCREEN_ID {
    MAIN_WISH_MS
  } else {
    SECOND_WISH_MS
  }
}

/// Width of the pictures for an output window, 0 while it is minimized. While a video plays, a width at which
/// videos are read, if there is a larger one: the graphics card makes the picture smaller at no cost.
fn output_width(window: &slint::Window, is_playing: bool) -> u32 {
  if window.is_minimized() {
    return 0;
  }
  let width = fitting_width(window.size());
  if width == 0 || !is_playing {
    return width;
  }
  let mut wider = VIDEO_WIDTHS.into_iter().filter(|known| *known >= width);
  wider.next().unwrap_or(width)
}

/// The Stage or Confidence window with its own renderer: it shows other things than the preview, and
/// changes only with the state and the seconds.
pub(super) struct TextWindow {
  window: slint::Weak<DisplayWindow>,
  host: Box<dyn StageRenderHost>,
  screen: Screen,
  /// The screen waits for a picture.
  waits: Rc<Cell<bool>>,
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
      waits: Rc::default(),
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
    self.screen.pace.watch(window.window(), &self.waits, again);
    self
      .screen
      .note(output_width(window.window(), false), is_due);
    if self.screen.is_ready(now_ms) {
      let frame = host.render(now_ms, self.screen.width);
      window.set_frame(self.screen.take(&frame, now_ms));
    }
    let is_behind = self.screen.is_behind;
    self.waits.set(is_behind);
    // A window that is behind calls when it is ready.
    let interval = if is_behind { PATIENCE } else { FRAME_TIME };
    let is_moving = self.screen.width > 0 && (is_behind || self.host.needs_frame(now_ms));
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

  bridge.set_has_second(state.second_output().is_some());
  bridge.set_shown_output(i32::from(state.preview_screen() != MAIN_SCREEN_ID));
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

  /// Watched places with their wishes and the time that Windows needs to draw them; `None`: it never does.
  /// Everything moves until `end`; then the last change has to arrive everywhere. Gives the times of the
  /// pictures of each place.
  fn play(places: &[(f64, Option<i64>)], end: i64) -> Vec<Vec<i64>> {
    let mut screens: Vec<Screen> = places.iter().map(|_| Screen::default()).collect();
    let mut shown = vec![Vec::new(); places.len()];
    for screen in &mut screens {
      screen.pace.is_watched = true;
    }
    let mut now = 0;
    while now < end + 1000 {
      for screen in &mut screens {
        screen.note(64, now < end);
      }
      let wishes = places.iter().map(|(wish, _)| *wish);
      let asked: Vec<_> = screens.iter().zip(wishes).collect();
      let turn = match next_turn(&asked, now) {
        Turn::Draw(turn) => turn,
        Turn::In(ms) => {
          now += ms;
          continue;
        }
        Turn::Nobody => {
          now += 1;
          continue;
        }
      };
      shown[turn].push(now);
      screens[turn].take(&StageFrame::black(16), now);
      if let Some(cost) = places[turn].1 {
        now += cost;
        screens[turn].pace.sent_ms.set(None);
      }
    }
    assert!(
      screens
        .iter()
        .zip(places)
        .all(|(screen, (_, cost))| !screen.is_behind || cost.is_none())
    );
    shown
  }

  const MAIN: (f64, Option<i64>) = (MAIN_WISH_MS, Some(9));
  const SECOND: (f64, Option<i64>) = (SECOND_WISH_MS, Some(9));
  const PREVIEW: (f64, Option<i64>) = (PREVIEW_WISH_MS, Some(14));

  #[test]
  fn the_outputs_come_first_and_everybody_gets_pictures() {
    let count = |places: &[_]| -> Vec<usize> {
      let shown = play(places, 10_000);
      shown.iter().map(|times| times.len() / 10).collect()
    };
    let [main, preview] = count(&[MAIN, PREVIEW])[..] else {
      panic!();
    };
    assert!(main >= 55 && preview >= 10, "{main} {preview}");
    let [main, second, preview] = count(&[MAIN, SECOND, PREVIEW])[..] else {
      panic!();
    };
    assert!(
      main >= 50 && second >= 25 && preview >= 7,
      "{main} {second} {preview}"
    );
  }

  #[test]
  fn the_last_change_reaches_every_window_once() {
    let shown = play(&[MAIN, SECOND, PREVIEW], 1);
    assert_eq!(
      shown,
      [vec![0], vec![9], vec![18]],
      "at once, the main output first"
    );
  }

  #[test]
  fn a_window_that_is_never_drawn_holds_nobody_up() {
    let hidden = (SECOND_WISH_MS, None);
    let shown = play(&[MAIN, hidden, PREVIEW], 10_000);
    assert!(shown[0].len() >= 520, "{}", shown[0].len());
    assert!(shown[1].len() <= 41, "{}", shown[1].len());
    let gaps = shown[0].windows(2).map(|pair| pair[1] - pair[0]);
    let long = gaps.filter(|gap| *gap > 34).count();
    assert!(long <= 1, "only until it is known: {long}");
  }

  #[test]
  fn a_place_off_screen_asks_for_nothing_and_comes_back_up_to_date() {
    let mut screen = Screen::default();
    screen.note(0, true);
    assert!(!screen.is_ready(0));
    screen.note(32, false);
    assert!(screen.is_ready(16), "back on screen");
    screen.take(&StageFrame::black(16), 16);
    screen.note(32, false);
    assert!(!screen.is_ready(500), "nothing changed");
    screen.note(48, false);
    assert!(screen.is_ready(500), "another width");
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
