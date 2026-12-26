//! Work that follows a state change: deck, service and recovery.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use presenting_ui::ControlWindow;
use presenting_ui::bind::Studio;
use support::FakeBackend;

thread_local! {
  static NOW: Cell<i64> = const { Cell::new(1_000_000) };
}

fn open() -> (Arc<FakeBackend>, ControlWindow, Rc<Studio>) {
  i_slint_backend_testing::init_no_event_loop();
  let backend = Arc::new(FakeBackend::new());
  let window = ControlWindow::new().unwrap();
  let studio = Studio::new(&window, backend.clone());
  studio.set_clock(|| NOW.get());
  (backend, window, studio)
}

#[test]
fn effects_wait_for_start_and_follow_changes() {
  NOW.set(1_000_000);
  let (backend, _window, studio) = open();
  let count = |name: &str| backend.calls_to(name).len();
  studio.dispatch(|_, _| {});
  assert_eq!(backend.call_names().len(), 0);

  studio.start();
  assert_eq!(count("publishRemoteDeck"), 1);
  assert_eq!(count("publishRemoteService"), 1);
  // 6 from `initialize_studio` (React `initializeStudio` also broadcasts 6: node, 2026-12-24) + 1 deck.
  assert_eq!(count("broadcastOutput"), 7);
  studio.dispatch(|state, _| state.status_message = "x".to_string());
  assert_eq!(count("publishRemoteDeck"), 1);
  studio.dispatch(|state, _| state.active_slide_index = Some(1));
  assert_eq!(count("publishRemoteDeck"), 2);
  assert_eq!(count("publishRemoteService"), 1);
}

#[test]
fn effects_read_the_displays_again_while_a_window_is_open() {
  let (backend, _window, studio) = open();
  let reads = || backend.calls_to("listDisplays").len();
  studio.start();
  let before = reads();
  studio.dispatch(|state, _| state.outputs_open.output = true);
  assert_eq!(reads(), before + 1);
  studio.dispatch(|state, _| state.status_message = "x".to_string());
  assert_eq!(reads(), before + 1);
  studio.dispatch(|state, _| state.outputs_open.stage = true);
  assert_eq!(reads(), before + 2);
  studio.dispatch(|state, _| {
    state.outputs_open.output = false;
    state.outputs_open.stage = false;
  });
  assert_eq!(reads(), before + 2);
}

#[test]
fn effects_save_recovery_350_ms_after_the_last_change() {
  NOW.set(1_000_000);
  let (backend, _window, studio) = open();
  let saves = || backend.calls_to("saveRecoverySession").len();
  studio.start();
  NOW.set(1_000_200);
  studio.dispatch(|state, _| state.active_slide_index = Some(1));
  NOW.set(1_000_549);
  studio.tick();
  assert_eq!(saves(), 0);
  NOW.set(1_000_550);
  studio.tick();
  assert_eq!(saves(), 1);
  NOW.set(1_009_000);
  studio.tick();
  assert_eq!(saves(), 1);
}
