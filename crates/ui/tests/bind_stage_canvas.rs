//! The Stage mode canvas in the window: real pointer events select, move and resize boxes, and the inspector
//! follows. Also what the inspector shows for a text box, for no box and in a read-only library.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use i_slint_backend_testing::ElementHandle;
use presenting_core::types::{TimerKind, TimerStatus};
use presenting_core::workspace::StudioMode;
use presenting_ui::bind::Studio;
use presenting_ui::{ControlWindow, StageBridge};
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, LogicalSize, Model};
use support::FakeBackend;

const NOW: i64 = 1_700_000_000_000;

fn open() -> (ControlWindow, Rc<Studio>) {
  i_slint_backend_testing::init_no_event_loop();
  let window = ControlWindow::new().unwrap();
  window.window().set_size(LogicalSize::new(1440.0, 900.0));
  let studio = Studio::new(&window, Arc::new(FakeBackend::new()));
  studio.set_clock(|| NOW);
  studio.dispatch(|state, _| state.mode = StudioMode::Stage);
  (window, studio)
}

fn canvas(window: &ControlWindow) -> ElementHandle {
  let mut canvas = ElementHandle::find_by_element_id(window, "StageModePanel::canvas-touch");
  canvas.next().expect("the canvas")
}

/// A share of the canvas as a window position.
fn at(window: &ControlWindow, x: f32, y: f32) -> LogicalPosition {
  let canvas = canvas(window);
  let (from, size) = (canvas.absolute_position(), canvas.size());
  LogicalPosition::new(from.x + size.width * x, from.y + size.height * y)
}

fn go(window: &ControlWindow, position: LogicalPosition) {
  let window = window.window();
  window.dispatch_event(WindowEvent::PointerMoved { position });
}

fn press(window: &ControlWindow, position: LogicalPosition) {
  go(window, position);
  let button = PointerEventButton::Left;
  let window = window.window();
  window.dispatch_event(WindowEvent::PointerPressed { position, button });
}

fn release(window: &ControlWindow, position: LogicalPosition) {
  let button = PointerEventButton::Left;
  let window = window.window();
  window.dispatch_event(WindowEvent::PointerReleased { position, button });
}

fn click(window: &ControlWindow, label: &str) {
  let found = ElementHandle::find_by_accessible_label(window, label).next();
  let found = found.expect(label);
  let (at, size) = (found.absolute_position(), found.size());
  let position = LogicalPosition::new(at.x + size.width / 2.0, at.y + size.height / 2.0);
  press(window, position);
  release(window, position);
}

/// What the window does when it draws the canvas; then the timer that follows is due.
fn draw(window: &ControlWindow) {
  let bridge = window.global::<StageBridge>();
  bridge.invoke_canvas_drawn(bridge.get_canvas_revision());
  i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(1));
}

fn clock_place(studio: &Studio) -> [f64; 4] {
  let layout = studio.state().stage_view().layout;
  let clock = &layout.items[2];
  [clock.x, clock.y, clock.w, clock.h]
}

fn shows(window: &ControlWindow, label: &str) -> bool {
  ElementHandle::find_by_accessible_label(window, label)
    .next()
    .is_some()
}

#[test]
fn stagecanvas_pointer_moves_a_box_and_shows_the_guides() {
  let (window, studio) = open();
  let bridge = window.global::<StageBridge>();
  press(&window, at(&window, 0.1, 0.7));
  go(&window, at(&window, 0.41, 0.4));
  assert_eq!(clock_place(&studio), [0.337, 0.3185, 0.296, 0.193]);
  assert_eq!(bridge.get_sel_x(), 34, "the inspector follows");
  assert!(bridge.get_dirty());
  let guides: Vec<_> = bridge.get_canvas_guides().iter().collect();
  assert_eq!(guides.len(), 2);
  assert!(guides[0].vertical && !guides[1].vertical);
  assert_eq!((guides[0].at, guides[0].label.as_str()), (0.633, "")); // React: no tag here
  release(&window, at(&window, 0.41, 0.4));
  assert_eq!(bridge.get_canvas_guides().row_count(), 0);
  assert_eq!(studio.state().history.past.len(), 1);
  go(&window, at(&window, 0.2, 0.2));
  assert_eq!(clock_place(&studio), [0.337, 0.3185, 0.296, 0.193]);
}

#[test]
fn stagecanvas_snap_off_and_a_handle() {
  let (window, studio) = open();
  click(&window, "Snap ON");
  press(&window, at(&window, 0.1, 0.7));
  release(&window, at(&window, 0.1, 0.7));
  press(&window, at(&window, 0.321, 0.83)); // the clock is selected: its corner
  go(&window, at(&window, 0.361, 0.93));
  release(&window, at(&window, 0.361, 0.93));
  let place = clock_place(&studio);
  for (is, want) in place.into_iter().zip([0.025, 0.637, 0.336, 0.293]) {
    assert!((is - want).abs() < 0.0002, "{place:?}");
  }
  assert_eq!(
    studio.state().history.undo_label(),
    Some("Resize stage item")
  );
}

#[test]
fn stagecanvas_takes_one_pointer_place_per_picture() {
  let (window, studio) = open();
  click(&window, "Snap ON");
  press(&window, at(&window, 0.1, 0.7));
  let near = |want: f64| (clock_place(&studio)[0] - want).abs() < 0.001;
  go(&window, at(&window, 0.12, 0.7));
  assert!(near(0.045), "the first move shows at once");
  for step in 1..=5 {
    go(&window, at(&window, 0.12 + 0.004 * step as f32, 0.7));
  }
  assert!(near(0.045), "waits for the window");
  draw(&window);
  assert!(near(0.065), "then only the last place counts");
  go(&window, at(&window, 0.2, 0.7));
  release(&window, at(&window, 0.2, 0.7));
  assert!(near(0.125), "a release does not lose the last place");
  assert_eq!(studio.state().history.past.len(), 1);
}

#[test]
fn stagecanvas_names_what_is_under_the_pointer() {
  let (window, studio) = open();
  let bridge = window.global::<StageBridge>();
  let spot = |x: f32, y: f32| {
    let spot = bridge.invoke_canvas_spot(x, y, 0.01, 0.01, 0);
    (spot.row, spot.shape.to_string())
  };
  assert_eq!(spot(0.1, 0.7), (2, "move".to_string()));
  assert_eq!(spot(0.01, 0.5), (-1, String::new()));
  assert_eq!(spot(0.63, 0.595), (0, "nwse".to_string()));
  assert!(bridge.get_boxes().row_data(0).unwrap().handles);
  // Nothing can be moved in a read-only library, but the menu still needs the row.
  studio.dispatch(|state, _| state.library_lock.read_only = true);
  assert_eq!(spot(0.63, 0.595), (0, String::new()));
  assert!(!bridge.get_boxes().row_data(0).unwrap().handles);
}

#[test]
fn stagecanvas_fits_a_low_window() {
  let (window, _studio) = open();
  window.window().set_size(LogicalSize::new(1900.0, 700.0));
  let size = canvas(&window).size();
  let ratio = size.width / size.height;
  assert!((ratio - 16.0 / 9.0).abs() < 0.01, "{size:?}");
  assert!(size.height < 700.0 - 39.0, "{size:?}");
  let frame = ElementHandle::find_by_element_id(&window, "StageModePanel::stage-frame").next();
  let frame = frame.unwrap();
  let toolbar = ElementHandle::find_by_accessible_label(&window, "Snap ON").next();
  let toolbar = toolbar.unwrap();
  let below = toolbar.absolute_position().y + toolbar.size().height;
  assert!(frame.absolute_position().y > below, "over the toolbar");
}

#[test]
fn stagecanvas_inspector_edits_the_text_of_a_text_box_only() {
  let (window, studio) = open();
  let bridge = window.global::<StageBridge>();
  let named = || ElementHandle::find_by_accessible_label(&window, "Custom Text").count();
  assert_eq!(named(), 1); // the palette row
  bridge.invoke_palette_clicked(6);
  assert_eq!(named(), 3); // and the badge and the field of the inspector
  assert_eq!(bridge.get_custom_text(), "Stage note");
  bridge.invoke_custom_text_edited("Smile ".into());
  let row = bridge.get_boxes().row_data(6).unwrap();
  assert_eq!(row.body, "Smile ");
  assert_eq!(studio.state().history.undo_label(), Some("Edit stage item"));

  // A read-only library puts the old text back.
  studio.dispatch(|state, _| state.library_lock.read_only = true);
  bridge.set_custom_text("No".into());
  bridge.invoke_custom_text_edited("No".into());
  assert_eq!(bridge.get_custom_text(), "Smile ");
}

#[test]
fn stagecanvas_inspector_without_a_selection_shows_a_hint() {
  let (window, _studio) = open();
  let hint = "Select an item on the Stage canvas to edit.";
  assert!(!shows(&window, hint) && shows(&window, "Header Label"));
  press(&window, at(&window, 0.01, 0.5));
  release(&window, at(&window, 0.01, 0.5));
  assert!(shows(&window, hint) && !shows(&window, "Header Label"));
  assert!(shows(&window, "STAGE BEHAVIOR"));
}

#[test]
fn stagecanvas_elapsed_timer_blinks_past_its_limit_while_it_runs() {
  let (window, studio) = open();
  let elapsed = || {
    let row = window.global::<StageBridge>().get_boxes().row_data(4);
    row.map(|row| (row.overrun, row.blinking)).unwrap()
  };
  assert_eq!(elapsed(), (false, false));
  let set = |status: TimerStatus| {
    studio.dispatch(move |state, _| {
      let timers = state.timers.iter_mut();
      for timer in timers.filter(|timer| timer.kind == TimerKind::Elapsed) {
        timer.status = status;
        timer.started_at_epoch_ms = (status == TimerStatus::Running).then_some(NOW - 9_000);
        timer.paused_remaining_ms = (status == TimerStatus::Paused).then_some(9_000.0);
        timer.elapsed_threshold_ms = Some(5_000.0);
      }
    });
  };
  set(TimerStatus::Running);
  assert_eq!(elapsed(), (true, true));
  set(TimerStatus::Paused);
  assert_eq!(elapsed(), (true, false));
}
