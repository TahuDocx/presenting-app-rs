//! Media cards and the preview pane show the stage renderer's still pictures; the line beside the pane
//! changes its width.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;

use i_slint_backend_testing::ElementHandle;
use presenting_core::stage_host::{StageFrame, StageRenderHost, Thumbnail, WallClock};
use presenting_core::types::{BackgroundFit, BackgroundKind, OutputState};
use presenting_core::workspace::BottomBinTabId;
use presenting_ui::bind::Studio;
use presenting_ui::{ControlWindow, MediaBridge};
use serde_json::json;
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, LogicalSize, Model};
use support::FakeBackend;

#[derive(Default)]
struct Log {
  drawn: RefCell<Vec<(OutputState, u32)>>,
  is_loading: Cell<bool>,
  has_news: Cell<bool>,
}

struct FakeStage(Rc<Log>);

impl StageRenderHost for FakeStage {
  fn set_state(&mut self, _state: &OutputState) {}
  fn set_clock(&mut self, _clock: WallClock) {}
  fn needs_frame(&self, _now_ms: i64) -> bool {
    false
  }
  fn render(&mut self, _now_ms: i64, width: u32) -> StageFrame {
    StageFrame::black(width)
  }
  fn render_thumbnail(&mut self, state: &OutputState, width: u32) -> Thumbnail {
    self.0.drawn.borrow_mut().push((state.clone(), width));
    Thumbnail {
      frame: StageFrame::black(width),
      is_complete: !self.0.is_loading.get(),
    }
  }
  fn thumbnails_changed(&mut self) -> bool {
    self.0.has_news.take()
  }
}

fn item(id: &str, kind: &str) -> serde_json::Value {
  json!({
    "id": id, "name": format!("Name {id}"), "filePath": format!("C:/media/{id}"), "kind": kind,
    "collections": [], "sizeBytes": 10, "codecStatus": "native", "addedAt": "2026-01-01",
    "mediaUrl": format!("media://{id}"), "isOutsideMediaFolder": false, "missingOnDisk": false
  })
}

fn open() -> (Arc<FakeBackend>, ControlWindow, Rc<Studio>, Rc<Log>) {
  i_slint_backend_testing::init_no_event_loop();
  let backend = Arc::new(FakeBackend::new());
  let items = [item("v", "video"), item("i", "image"), item("a", "audio")];
  let snapshot = json!({"collections": [], "items": items, "mediaFolder": "C:/media"});
  backend.ok("listMedia", snapshot);
  let window = ControlWindow::new().unwrap();
  window.window().set_size(LogicalSize::new(1440.0, 900.0));
  let studio = Studio::new(&window, backend.clone());
  let log = Rc::new(Log::default());
  studio.set_stage(Box::new(FakeStage(Rc::clone(&log))));
  studio.dispatch(|state, be| {
    state.set_bottom_tab(be, BottomBinTabId::Media);
    state.load_media(be);
  });
  (backend, window, studio, log)
}

#[test]
fn media_cards_know_their_file() {
  let (_backend, window, _studio, _log) = open();
  let extra = window.global::<MediaBridge>().get_extra();
  let sources: Vec<_> = extra.iter().map(|row| row.src.to_string()).collect();
  assert_eq!(sources, ["media://v", "media://i", "media://a"]);
  window.global::<MediaBridge>().invoke_card_clicked(1);
  let pane = window.global::<MediaBridge>().get_preview();
  assert_eq!(pane.src, "media://i");
}

#[test]
fn media_pictures_are_drawn_once_and_again_after_their_file_was_read() {
  let (_backend, window, studio, log) = open();
  let bridge = window.global::<MediaBridge>();
  let card =
    |kind: &str, width| bridge.invoke_card_picture("media://v".into(), kind.into(), width, 0);
  log.drawn.take();
  log.is_loading.set(true);
  assert_eq!(card("video", 170.0).size().width, 170);
  card("video", 170.0);
  bridge.invoke_pane_picture("media://i".into(), "image".into(), 200.0, 0);
  let drawn = log.drawn.take();
  let asked: Vec<_> = drawn
    .iter()
    .map(|(state, width)| {
      let background = state.background.clone().unwrap();
      (
        background.src,
        background.kind,
        background.fit.unwrap(),
        *width,
      )
    })
    .collect();
  assert_eq!(
    asked,
    [
      (
        "media://v".to_string(),
        BackgroundKind::Video,
        BackgroundFit::Cover,
        170
      ),
      (
        "media://i".to_string(),
        BackgroundKind::Image,
        BackgroundFit::Contain,
        200
      ),
    ]
  );

  let revision = bridge.get_picture_revision();
  studio.tick();
  assert_eq!(bridge.get_picture_revision(), revision, "no file was read");
  log.is_loading.set(false);
  log.has_news.set(true);
  studio.tick();
  assert_eq!(bridge.get_picture_revision(), revision + 1);
  card("video", 170.0);
  card("video", 170.0);
  assert_eq!(log.drawn.take().len(), 1);
  log.has_news.set(true);
  studio.tick();
  card("video", 170.0);
  assert_eq!(log.drawn.take().len(), 0, "a complete picture stays");
}

#[test]
fn media_preview_line_follows_the_pointer_and_saves_the_width() {
  let (backend, window, studio, _log) = open();
  let bridge = window.global::<MediaBridge>();
  assert_eq!(bridge.get_preview_width(), 220.0);
  let saves = backend.calls_to("saveMachineSettings").len();
  let send = |event| window.window().dispatch_event(event);
  let button = PointerEventButton::Left;
  let at = |x: f32| LogicalPosition::new(x, 800.0);
  let line = 1440.0 - 220.0 - 2.0;
  send(WindowEvent::PointerMoved { position: at(line) });
  send(WindowEvent::PointerPressed {
    position: at(line),
    button,
  });
  for (x, width) in [(30.0, 250.0), (61.0, 281.0), (900.0, 480.0), (100.0, 320.0)] {
    send(WindowEvent::PointerMoved {
      position: at(line - x),
    });
    ElementHandle::find_by_accessible_label(&window, "Lock Output").count(); // a frame
    studio.dispatch(|_, _| {}); // a redraw keeps the size of a drag in progress
    assert_eq!(bridge.get_preview_width(), width);
  }
  assert_eq!(backend.calls_to("saveMachineSettings").len(), saves);
  send(WindowEvent::PointerReleased {
    position: at(line - 100.0),
    button,
  });
  let calls = backend.calls_to("saveMachineSettings");
  assert_eq!(calls.len(), saves + 1);
  let layout = &calls[saves][0]["workspaceLayout"];
  assert_eq!(layout["mediaPreviewWidthPx"], 320);
}
