//! Live Preview on `ControlState`: the stage frame, layers, screens and the transport.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use presenting_core::screens::{MAIN_SCREEN_ID, SECOND_SCREEN_ID};
use presenting_core::settings::ScreenSettings;
use presenting_core::stage_host::{StageFrame, StageRenderHost, Thumbnail, WallClock};
use presenting_core::types::OutputState;
use presenting_ui::bind::Studio;
use presenting_ui::{ControlWindow, DisplayWindow, PreviewBridge};
use slint::{ComponentHandle, LogicalSize, PhysicalSize};
use support::FakeBackend;

/// First line and width of every frame that was drawn.
type Frames = Rc<RefCell<Vec<(String, u32)>>>;

/// A renderer that only notes what it was asked to draw.
struct FakeStage {
  frames: Frames,
  state: Option<OutputState>,
  is_stale: bool,
  /// Frames a fade still needs.
  fading: Rc<Cell<u32>>,
  clock: Rc<Cell<WallClock>>,
  /// A video plays.
  playing: Rc<Cell<bool>>,
}

impl StageRenderHost for FakeStage {
  fn set_state(&mut self, state: &OutputState) {
    self.is_stale |= self.state.as_ref() != Some(state);
    self.state = Some(state.clone());
  }

  fn set_clock(&mut self, clock: WallClock) {
    self.clock.set(clock);
  }

  fn needs_frame(&self, _now_ms: i64) -> bool {
    self.is_stale || self.fading.get() > 0
  }

  fn is_playing(&self) -> bool {
    self.playing.get()
  }

  fn render(&mut self, _now_ms: i64, width: u32) -> StageFrame {
    self.is_stale = false;
    self.fading.set(self.fading.get().saturating_sub(1));
    let lines = self.state.as_ref().map(|state| state.content.lines.clone());
    let first = lines.unwrap_or_default().first().cloned();
    let entry = (first.unwrap_or_default(), width);
    self.frames.borrow_mut().push(entry);
    StageFrame::black(width)
  }

  /// Notes the id of the second output in place of the line.
  fn render_screen(&mut self, screen: &str, now_ms: i64, width: u32) -> StageFrame {
    let frame = self.render(now_ms, width);
    if screen == SECOND_SCREEN_ID {
      self.frames.borrow_mut().last_mut().unwrap().0 = screen.to_string();
    }
    frame
  }

  fn render_thumbnail(&mut self, _state: &OutputState, width: u32) -> Thumbnail {
    Thumbnail {
      frame: StageFrame::black(width),
      is_complete: true,
    }
  }

  fn thumbnails_changed(&mut self) -> bool {
    false
  }
}

/// The window on the built-in demo deck (6 slides), nothing presented yet.
fn open() -> (ControlWindow, Rc<Studio>) {
  i_slint_backend_testing::init_no_event_loop();
  let window = ControlWindow::new().unwrap();
  let studio = Studio::new(&window, Arc::new(FakeBackend::new()));
  studio.dispatch(|_, _| {});
  (window, studio)
}

#[test]
fn preview_draws_a_frame_when_the_output_or_the_width_changes() {
  let (window, studio) = open();
  window.window().set_size(LogicalSize::new(1440.0, 900.0));
  let settle = || i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(20));
  settle();
  let frames = Frames::default();
  let fading = Rc::new(Cell::new(0));
  let clock = Rc::new(Cell::new(WallClock::default()));
  let playing = Rc::new(Cell::new(false));
  studio.set_stage(Box::new(FakeStage {
    frames: Rc::clone(&frames),
    state: None,
    is_stale: false,
    fading: Rc::clone(&fading),
    clock: Rc::clone(&clock),
    playing: Rc::clone(&playing),
  }));
  assert_eq!(frames.take(), [(String::new(), 254)]);

  window.invoke_step_slide(1);
  let line = "Amazing grace how sweet the sound".to_string();
  assert_eq!(frames.take(), [(line.clone(), 254)]);
  let shown = window.global::<PreviewBridge>().get_frame().size();
  assert_eq!((shown.width, shown.height), (254, 143));

  studio.dispatch(|_, _| {});
  assert_eq!(frames.take(), [], "nothing changed");

  // Panel 440 px wide: 84 px are padding, gap and rail, 2 px the border.
  window.set_right_col_width(440.0);
  settle();
  assert_eq!(frames.take(), [(line, 354)]);

  // A fade: one frame at once, then one about every 16 ms until the renderer needs no more.
  fading.set(4);
  studio.dispatch(|_, _| {});
  assert_eq!(frames.take().len(), 1);
  for _ in 0..10 {
    settle();
  }
  assert_eq!(frames.take().len(), 3);

  // A picture that arrives later shows with the next quarter-second tick.
  fading.set(1);
  settle();
  assert_eq!(frames.take(), [], "no timer runs while nothing moves");
  studio.tick();
  assert_eq!(frames.take().len(), 1);

  // While a video plays, the timer also runs between two of its pictures.
  playing.set(true);
  studio.dispatch(|_, _| {});
  settle();
  assert_eq!(frames.take(), [], "the same picture still shows");
  fading.set(1);
  settle();
  assert_eq!(frames.take().len(), 1);
  playing.set(false);
  settle();
  fading.set(1);
  settle();
  assert_eq!(frames.take(), [], "the timer has stopped");
  fading.set(0);

  // Every tick gives the renderer the time of day, for timers and clocks.
  studio.dispatch(|state, _| state.utc_offset_minutes = 420);
  studio.set_clock(|| 1_766_730_605_000);
  studio.tick();
  let now = clock.get();
  assert_eq!(now.epoch_ms, 1_766_730_605_000);
  assert_eq!(now.utc_offset_minutes, 420);
}

#[test]
fn preview_and_output_window_show_the_same_state_each_at_its_size() {
  let (window, studio) = open();
  window.window().set_size(LogicalSize::new(1440.0, 900.0));
  let settle = || i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(20));
  settle();
  let frames = Frames::default();
  let fading = Rc::new(Cell::new(0));
  studio.set_stage(Box::new(FakeStage {
    frames: Rc::clone(&frames),
    state: None,
    is_stale: false,
    fading: Rc::clone(&fading),
    clock: Rc::default(),
    playing: Rc::default(),
  }));
  frames.take();

  let output = DisplayWindow::new().unwrap();
  output.window().set_size(PhysicalSize::new(1920, 1080));
  settle();
  studio.set_output_window(MAIN_SCREEN_ID, Some(&output));
  assert_eq!(
    frames.take(),
    [(String::new(), 1920)],
    "only the new window"
  );
  let shown = output.get_frame().size();
  assert_eq!((shown.width, shown.height), (1920, 1080));

  window.invoke_step_slide(1);
  let line = "Amazing grace how sweet the sound".to_string();
  let widths = |list: &[u32]| -> Vec<_> { list.iter().map(|w| (line.clone(), *w)).collect() };
  assert_eq!(frames.take(), widths(&[1920, 254]));

  // The largest 16:9 picture that fits, however the window is dragged.
  output.window().set_size(PhysicalSize::new(1000, 450));
  settle();
  assert_eq!(frames.take(), widths(&[800]));
  output.window().set_size(PhysicalSize::new(640, 900));
  settle();
  assert_eq!(frames.take(), widths(&[640]));

  // Each step of a fade is drawn for both windows.
  fading.set(2);
  studio.dispatch(|_, _| {});
  assert_eq!(frames.take(), widths(&[640, 254]));

  studio.set_output_window(MAIN_SCREEN_ID, None);
  window.invoke_step_slide(1);
  let drawn: Vec<u32> = frames.take().into_iter().map(|(_, width)| width).collect();
  assert_eq!(drawn, [254], "a closed window gets no more frames");
}

#[test]
fn preview_switch_chooses_the_output_that_it_shows() {
  let (window, studio) = open();
  window.window().set_size(LogicalSize::new(1440.0, 900.0));
  let settle = || i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(20));
  settle();
  let frames = Frames::default();
  studio.set_stage(Box::new(FakeStage {
    frames: Rc::clone(&frames),
    state: None,
    is_stale: false,
    fading: Rc::default(),
    clock: Rc::default(),
    playing: Rc::default(),
  }));
  let bridge = window.global::<PreviewBridge>();
  assert!(!bridge.get_has_second());
  let screen = ScreenSettings::new(SECOND_SCREEN_ID, "Livestream");
  studio.dispatch(move |state, _| state.settings.machine.screens = vec![screen]);
  assert!(bridge.get_has_second() && bridge.get_shown_output() == 0);
  frames.take();

  let output = DisplayWindow::new().unwrap();
  output.window().set_size(PhysicalSize::new(960, 540));
  let second = DisplayWindow::new().unwrap();
  second.window().set_size(PhysicalSize::new(1920, 1080));
  settle();
  studio.set_output_window(MAIN_SCREEN_ID, Some(&output));
  studio.set_output_window(SECOND_SCREEN_ID, Some(&second));
  let seen = || -> Vec<_> { frames.take() };
  assert_eq!(seen(), [(String::new(), 960), ("output-2".into(), 1920)]);

  // The same switch as a click on `2`.
  bridge.set_shown_output(1);
  bridge.invoke_output_chosen(1);
  settle();
  assert_eq!(
    seen(),
    [("output-2".into(), 254)],
    "only the preview is drawn again"
  );
  studio.dispatch(|state, _| state.settings.machine.screens[0].enabled = false);
  settle();
  assert!(!bridge.get_has_second());
  assert_eq!(
    seen(),
    [(String::new(), 254)],
    "switched off: the main output again"
  );
  studio.set_output_window(SECOND_SCREEN_ID, None);
  window.invoke_step_slide(1);
  assert_eq!(seen().len(), 2);
}

#[test]
fn preview_transport_steps_the_live_slide() {
  let (window, _studio) = open();
  assert!(window.global::<PreviewBridge>().get_has_slides());
  window.invoke_step_slide(1);
  assert_eq!(window.get_active_slide_index(), 0);
  assert!(window.get_layer_content());
  window.invoke_next_group_clicked();
  assert_eq!(window.get_active_slide_index(), 2);
  window.invoke_step_slide(-1);
  assert_eq!(window.get_active_slide_index(), 1);
}

#[test]
fn preview_tiles_change_the_output() {
  let (window, _studio) = open();
  let bridge = window.global::<PreviewBridge>();
  window.invoke_step_slide(1);
  bridge.invoke_screen_toggled("black".into());
  assert_eq!(bridge.get_show_state(), "black");
  bridge.invoke_screen_toggled("black".into());
  assert_eq!(bridge.get_show_state(), "program");
  bridge.invoke_clear_toggled();
  assert!(bridge.get_clear_active());
  bridge.invoke_clear_toggled();
  assert!(!bridge.get_clear_active());
  bridge.invoke_layer_clicked("content".into());
  assert!(!window.get_layer_content());
  window.invoke_step_slide(1);
  bridge.invoke_screen_toggled("logo".into());
  bridge.invoke_clear_all();
  assert_eq!(bridge.get_show_state(), "program");
  assert!(!window.get_layer_content());
}

#[test]
fn preview_lock_holds_the_slide() {
  let (window, _studio) = open();
  window.invoke_step_slide(1);
  window.global::<PreviewBridge>().invoke_lock_toggled();
  assert!(window.get_output_locked());
  window.invoke_step_slide(1);
  assert_eq!(window.get_active_slide_index(), 0);
}
