//! Tab reaches the controls, Enter and the arrow keys use them, and a dialog keeps the focus.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::rc::Rc;
use std::sync::Arc;

use i_slint_backend_testing::ElementHandle;
use presenting_core::types::ShowState;
use presenting_ui::bind::Studio;
use presenting_ui::{ControlWindow, InspectorBridge, NoticesBridge};
use slint::platform::{Key, WindowEvent};
use slint::{ComponentHandle, LogicalSize, SharedString};
use support::FakeBackend;

fn open() -> (Arc<FakeBackend>, ControlWindow, Rc<Studio>) {
  i_slint_backend_testing::init_no_event_loop();
  let backend = Arc::new(FakeBackend::new());
  let window = ControlWindow::new().unwrap();
  window.window().set_size(LogicalSize::new(1440.0, 900.0));
  let studio = Studio::new(&window, backend.clone());
  window
    .window()
    .dispatch_event(WindowEvent::WindowActiveChanged(true));
  (backend, window, studio)
}

fn tap(window: &ControlWindow, key: impl Into<SharedString>) {
  let text = key.into();
  let window = window.window();
  window.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
  window.dispatch_event(WindowEvent::KeyReleased { text });
}

fn ctrl_b(window: &ControlWindow) {
  let text: SharedString = Key::Control.into();
  let events = window.window();
  events.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
  tap(window, "b");
  events.dispatch_event(WindowEvent::KeyReleased { text });
}

/// Left, top, right and bottom of an element.
fn bounds(element: &ElementHandle) -> [f32; 4] {
  let (at, size) = (element.absolute_position(), element.size());
  [at.x, at.y, at.x + size.width, at.y + size.height]
}

/// Bounds of the focus ring, when a control has the focus.
fn ring(window: &ControlWindow) -> Option<[f32; 4]> {
  let rings: Vec<_> = ElementHandle::find_by_element_type_name(window, "FocusRing").collect();
  assert!(rings.len() <= 1, "{} rings", rings.len());
  rings.first().map(bounds)
}

fn inside(inner: [f32; 4], outer: [f32; 4]) -> bool {
  inner[0] >= outer[0] && inner[1] >= outer[1] && inner[2] <= outer[2] && inner[3] <= outer[3]
}

/// Press Tab until the ring is around the element `target`.
fn tab_to(window: &ControlWindow, target: &ElementHandle) {
  let target = bounds(target);
  for _ in 0..80 {
    tap(window, Key::Tab);
    // The ring is 4 px outside its control.
    if ring(window).is_some_and(|ring| inside(target, ring) && ring[0] >= target[0] - 5.0) {
      return;
    }
  }
  panic!("Tab does not reach {target:?}");
}

fn labelled(window: &ControlWindow, label: &str) -> ElementHandle {
  let found = ElementHandle::find_by_accessible_label(window, label).last();
  found.expect(label)
}

#[test]
fn tab_shows_a_ring_and_enter_presses_the_button() {
  let (backend, window, _studio) = open();
  assert!(ring(&window).is_none());
  let theme = labelled(&window, "Switch to Light theme");
  tab_to(&window, &theme);
  assert!(backend.calls_to("saveLibrarySettings").is_empty());
  tap(&window, Key::Return);
  tap(&window, " ");
  assert_eq!(backend.calls_to("saveLibrarySettings").len(), 2);
}

#[test]
fn shift_tab_goes_back() {
  let (_backend, window, _studio) = open();
  tap(&window, Key::Tab);
  let first = ring(&window).unwrap();
  tap(&window, Key::Tab);
  assert_ne!(ring(&window).unwrap(), first);
  let shift: SharedString = Key::Shift.into();
  let events = window.window();
  events.dispatch_event(WindowEvent::KeyPressed {
    text: shift.clone(),
  });
  tap(&window, Key::Backtab);
  events.dispatch_event(WindowEvent::KeyReleased { text: shift });
  assert_eq!(ring(&window).unwrap(), first);
}

#[test]
fn shortcuts_still_run_while_a_control_has_the_focus() {
  let (_backend, window, studio) = open();
  tap(&window, Key::Tab);
  assert!(ring(&window).is_some());
  ctrl_b(&window);
  assert_eq!(
    studio.state().output.output_state.show_state,
    ShowState::Black
  );
}

#[test]
fn arrow_keys_change_tabs() {
  let (_backend, window, _studio) = open();
  let bridge = window.global::<InspectorBridge>();
  let tabs = ElementHandle::find_by_element_type_name(&window, "UiTabs")
    .find(|tabs| bounds(tabs)[0] > 1000.0)
    .unwrap();
  tab_to(&window, &tabs);
  tap(&window, Key::RightArrow);
  tap(&window, Key::RightArrow);
  tap(&window, Key::LeftArrow);
  assert_eq!(bridge.get_active_tab(), 1);
  tap(&window, Key::LeftArrow);
  tap(&window, Key::LeftArrow);
  assert_eq!(bridge.get_active_tab(), 0);
}

/// One turn of the event loop: Slint runs `changed` handlers there.
fn next_turn() {
  i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(1));
}

#[test]
fn a_dialog_takes_and_keeps_the_focus() {
  let (backend, window, studio) = open();
  studio.dispatch(|state, _| state.request_app_close_prompt());
  next_turn();
  let dialog = [490.0, 250.0, 950.0, 650.0]; // 460 px wide, in the middle
  assert!(inside(ring(&window).expect("focus in the dialog"), dialog));
  for _ in 0..7 {
    tap(&window, Key::Tab);
    assert!(inside(ring(&window).expect("focus in the dialog"), dialog));
  }
  tap(&window, Key::Escape);
  next_turn();
  assert!(!window.get_danger_open());

  studio.dispatch(|state, _| state.request_app_close_prompt());
  next_turn();
  tap(&window, Key::Return); // the cancel button has the focus first
  next_turn();
  assert!(!window.get_danger_open());
  assert!(backend.calls_to("confirmWindowClose").is_empty());
  assert!(ring(&window).is_none());
  ctrl_b(&window);
  assert_eq!(
    studio.state().output.output_state.show_state,
    ShowState::Black
  );
}

#[test]
fn enter_on_a_slide_keeps_the_focus_there() {
  let (_backend, window, studio) = open();
  let first = bounds(&labelled(&window, "01"));
  let is_on_first = || ring(&window).is_some_and(|ring| inside(first, ring));
  for _ in 0..80 {
    tap(&window, Key::Tab);
    if is_on_first() {
      break;
    }
  }
  tap(&window, Key::Return);
  next_turn();
  assert_eq!(studio.state().active_slide_index, Some(0));
  assert!(is_on_first(), "the next Tab goes on from here");
  tap(&window, Key::RightArrow); // the shortcut for the next slide
  next_turn();
  assert_eq!(studio.state().active_slide_index, Some(1));
  let second = bounds(&labelled(&window, "02"));
  let ring = ring(&window).expect("still in the list");
  assert!(inside(second, ring), "the ring goes with the live slide");
}

#[test]
fn escape_closes_the_error_log() {
  let (_backend, window, _studio) = open();
  let bridge = window.global::<NoticesBridge>();
  bridge.set_error_log_open(true);
  assert!(ring(&window).is_some());
  tap(&window, Key::Escape);
  assert!(!bridge.get_error_log_open());
}
