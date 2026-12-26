//! Media preview pane on `ControlState`: the previewed item, its info line and its buttons.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::rc::Rc;
use std::sync::Arc;

use presenting_core::workspace::BottomBinTabId;
use presenting_ui::bind::Studio;
use presenting_ui::{ControlWindow, MediaBridge};
use serde_json::{Value, json};
use slint::{ComponentHandle, LogicalSize};
use support::FakeBackend;

fn item(id: &str, name: &str, kind: &str, extra: Value) -> Value {
  let mut item = json!({
    "id": id, "name": name, "filePath": format!("C:/media/{name}"), "kind": kind,
    "collections": [], "sizeBytes": 10, "codecStatus": "native", "addedAt": "2026-01-01",
    "mediaUrl": format!("media://{id}"), "isOutsideMediaFolder": false, "missingOnDisk": false
  });
  item
    .as_object_mut()
    .unwrap()
    .extend(extra.as_object().unwrap().clone());
  item
}

fn open() -> (Arc<FakeBackend>, ControlWindow, Rc<Studio>) {
  i_slint_backend_testing::init_no_event_loop();
  let backend = Arc::new(FakeBackend::new());
  let items = [
    item(
      "m1",
      "Zulu Loop.mp4",
      "video",
      json!({"durationSec": 75.0, "videoCodec": "h264"}),
    ),
    item(
      "m2",
      "Photo.jpg",
      "image",
      json!({"width": 1920, "height": 1080, "isOutsideMediaFolder": true}),
    ),
    item("m3", "Song.mp3", "audio", json!({"durationSec": 200.0})),
    item(
      "m4",
      "Old.avi",
      "video",
      json!({"codecStatus": "needs-transcode", "codecWarning": "Not playable"}),
    ),
  ];
  let snapshot = json!({"collections": [], "items": items, "mediaFolder": "C:/media"});
  backend.ok("listMedia", snapshot);
  let window = ControlWindow::new().unwrap();
  window.window().set_size(LogicalSize::new(1440.0, 900.0));
  let studio = Studio::new(&window, backend.clone());
  studio.dispatch(|state, be| {
    state.set_bottom_tab(be, BottomBinTabId::Media);
    state.load_media(be);
  });
  (backend, window, studio)
}

#[test]
fn bindpreview_pane_shows_the_selected_item() {
  let (_backend, window, _studio) = open();
  let bridge = window.global::<MediaBridge>();
  assert!(!bridge.get_preview().shown);
  let expect = [
    (
      0,
      "Zulu Loop.mp4",
      "H264 \u{b7} 1:15 \u{b7} Loop",
      "Set Background",
      false,
    ),
    (1, "Photo.jpg", "IMAGE \u{b7} 1080p", "Set Background", true),
    (
      2,
      "Song.mp3",
      "AUDIO \u{b7} 3:20 \u{b7} Once",
      "Play Audio",
      false,
    ),
    (
      3,
      "Old.avi",
      "VIDEO \u{b7} --:-- \u{b7} Loop",
      "Set Background",
      false,
    ),
  ];
  for (index, name, info, primary, copy) in expect {
    bridge.invoke_card_clicked(index);
    let pane = bridge.get_preview();
    assert!(pane.shown);
    assert_eq!(
      (
        pane.name.as_str(),
        pane.info.as_str(),
        pane.primary_label.as_str()
      ),
      (name, info, primary)
    );
    assert_eq!(pane.can_copy, copy);
    // Only the video that needs a transcode has the button.
    let want = if name == "Old.avi" {
      "Transcode MP4"
    } else {
      ""
    };
    assert_eq!(pane.transcode_label.as_str(), want, "{name}");
  }
  // The last card clicked is the old codec; its warning shows.
  assert_eq!(bridge.get_preview().warning, "Not playable");
}

#[test]
fn bindpreview_buttons_run_actions() {
  let (backend, window, studio) = open();
  let bridge = window.global::<MediaBridge>();
  bridge.invoke_card_clicked(0);
  bridge.invoke_primary_clicked();
  assert_eq!(
    studio
      .state()
      .output
      .output_state
      .background
      .clone()
      .unwrap()
      .src,
    "media://m1"
  );
  bridge.invoke_card_clicked(1);
  bridge.invoke_copy_clicked();
  assert_eq!(backend.calls_to("copyMediaToFolder"), [json!(["m2"])]);

  bridge.invoke_card_clicked(3);
  studio.transcode_media("m4".to_string(), false);
  assert_eq!(bridge.get_preview().transcode_label, "Cancel");
  bridge.invoke_transcode_clicked();
  assert_eq!(backend.calls_to("cancelMediaTranscode"), [json!(["m4"])]);

  bridge.invoke_preview_closed();
  assert!(studio.state().preview_media_id.is_none());
  assert!(!bridge.get_preview().shown);
}
