//! `Studio`: actions, waiting actions, clock and in-place rows.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::rc::Rc;
use std::sync::Arc;

use presenting_core::workspace::StudioMode;
use presenting_ui::ControlWindow;
use presenting_ui::bind::{Studio, sync_rows};
use serde_json::json;
use slint::{Model, ModelRc, VecModel};
use support::FakeBackend;

fn studio(backend: &Arc<FakeBackend>) -> (ControlWindow, Rc<Studio>) {
  i_slint_backend_testing::init_no_event_loop();
  let window = ControlWindow::new().unwrap();
  let studio = Studio::new(&window, backend.clone());
  studio.set_clock(|| 1_000_000);
  (window, studio)
}

#[test]
fn studio_dispatch_sets_the_time_and_calls_the_backend() {
  let backend = Arc::new(FakeBackend::new());
  let (_window, studio) = studio(&backend);
  backend.ok("listSongs", json!({"songs": [], "corruptCount": 0}));
  studio.dispatch(|state, be| {
    assert_eq!(state.now_ms, 1_000_000);
    be.list_songs().unwrap();
    state.set_mode(StudioMode::Stage);
  });
  assert_eq!(backend.call_names(), ["listSongs"]);
  assert_eq!(studio.state().mode, StudioMode::Stage);
}

#[test]
fn studio_action_inside_an_action_waits() {
  let backend = Arc::new(FakeBackend::new());
  let (_window, studio) = studio(&backend);
  let inner = Rc::clone(&studio);
  studio.dispatch(move |state, _| {
    inner.dispatch(|state, _| state.status_message.push_str(" second"));
    state.status_message = "first".to_string();
  });
  assert_eq!(studio.state().status_message, "first second");
}

#[test]
fn studio_backend_works_on_another_thread() {
  let backend = Arc::new(FakeBackend::new());
  let (_window, studio) = studio(&backend);
  backend.ok("deleteSong", json!(null));
  let shared = studio.backend();
  std::thread::spawn(move || shared.delete_song("grace").unwrap())
    .join()
    .unwrap();
  assert_eq!(backend.calls_to("deleteSong"), [json!(["grace"])]);
}

#[test]
fn studio_sync_rows_keeps_the_model() {
  let empty: ModelRc<i32> = ModelRc::default();
  let model = sync_rows(&empty, vec![1, 2, 3]).unwrap();
  assert_eq!(model.iter().collect::<Vec<_>>(), [1, 2, 3]);
  let kept = Rc::new(VecModel::from(vec![1, 2, 3]));
  let shown = ModelRc::from(Rc::clone(&kept));
  assert!(sync_rows(&shown, vec![1, 5]).is_none());
  assert_eq!(kept.iter().collect::<Vec<_>>(), [1, 5]);
  assert!(sync_rows(&shown, vec![1, 5, 6, 7]).is_none());
  assert_eq!(kept.iter().collect::<Vec<_>>(), [1, 5, 6, 7]);
}
