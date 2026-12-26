//! Backend work on its own thread, with the result handled on the UI thread.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::rc::Rc;
use std::sync::{Arc, mpsc};
use std::time::Duration;

use presenting_ui::ControlWindow;
use presenting_ui::bind::Studio;
use serde_json::json;
use support::FakeBackend;

fn open() -> (Arc<FakeBackend>, ControlWindow, Rc<Studio>) {
  i_slint_backend_testing::init_no_event_loop();
  let backend = Arc::new(FakeBackend::new());
  let window = ControlWindow::new().unwrap();
  let studio = Studio::new(&window, backend.clone());
  (backend, window, studio)
}

/// Tick until `done` holds, for at most two seconds.
fn tick_until(studio: &Rc<Studio>, done: impl Fn(&Studio) -> bool) {
  for _ in 0..200 {
    studio.tick();
    if done(studio) {
      return;
    }
    std::thread::sleep(Duration::from_millis(10));
  }
  panic!("the result never arrived");
}

#[test]
fn background_result_waits_for_the_next_tick() {
  let (_backend, _window, studio) = open();
  let (go, wait) = mpsc::channel::<()>();
  studio.background(
    move |_| wait.recv().map(|()| std::thread::current().id()).unwrap(),
    |state, _, worker| {
      assert_ne!(worker, std::thread::current().id());
      state.status_message = "done".to_string();
    },
  );
  studio.tick();
  assert_ne!(studio.state().status_message, "done");
  go.send(()).unwrap();
  tick_until(&studio, |studio| studio.state().status_message == "done");
}

#[test]
fn background_transcode_shows_a_job_until_it_ends() {
  let (backend, _window, studio) = open();
  backend.ok(
    "transcodeMedia",
    json!({"items": [], "collections": [], "mediaFolder": "C:/media"}),
  );
  studio.transcode_media("m5".to_string(), false);
  assert!(studio.state().transcode_jobs.contains_key("m5"));
  tick_until(&studio, |studio| studio.state().transcode_jobs.is_empty());
  assert_eq!(studio.state().status_message, "Transcode to MP4 complete");
  assert_eq!(backend.calls_to("transcodeMedia"), [json!(["m5", false])]);
}

#[test]
fn background_transcode_error_is_a_toast() {
  let (backend, _window, studio) = open();
  backend.fail("transcodeMedia", "INTERNAL", "boom");
  studio.transcode_media("m6".to_string(), true);
  tick_until(&studio, |studio| studio.state().transcode_jobs.is_empty());
  assert_eq!(studio.state().toasts.toasts.len(), 1);
}
