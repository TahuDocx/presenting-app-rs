//! Media tab on `ControlState`: cards, filters, search, clicks, row menu and the header buttons.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use i_slint_backend_testing::ElementHandle;
use presenting_core::settings::MediaClickBehavior;
use presenting_core::workspace::BottomBinTabId;
use presenting_ui::bind::Studio;
use presenting_ui::{ControlWindow, MediaBridge};
use serde_json::{Value, json};
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, LogicalSize, Model};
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

fn snapshot(items: &[Value]) -> Value {
  json!({"collections": ["Backgrounds"], "items": items, "mediaFolder": "C:/media"})
}

fn items() -> Vec<Value> {
  vec![
    item(
      "m1",
      "Zulu Loop.mp4",
      "video",
      json!({"durationSec": 75.0, "collections": ["Backgrounds"]}),
    ),
    item(
      "m2",
      "Photo.jpg",
      "image",
      json!({"width": 1920, "height": 1080, "isOutsideMediaFolder": true}),
    ),
    item("m3", "Song.mp3", "audio", json!({"durationSec": 200.0})),
  ]
}

fn open() -> (Arc<FakeBackend>, ControlWindow, Rc<Studio>) {
  open_with(&items())
}

/// A window whose library holds `list`.
fn open_with(list: &[Value]) -> (Arc<FakeBackend>, ControlWindow, Rc<Studio>) {
  i_slint_backend_testing::init_no_event_loop();
  let backend = Arc::new(FakeBackend::new());
  backend.ok("listMedia", snapshot(list));
  let window = ControlWindow::new().unwrap();
  window.window().set_size(LogicalSize::new(1440.0, 900.0));
  let studio = Studio::new(&window, backend.clone());
  studio.dispatch(|state, be| {
    state.set_bottom_tab(be, BottomBinTabId::Media);
    state.load_media(be);
  });
  (backend, window, studio)
}

fn names(window: &ControlWindow) -> Vec<String> {
  let rows = window.get_media_items();
  rows.iter().map(|row| row.name.to_string()).collect()
}

fn right_click(window: &ControlWindow, label: &str) {
  let element = ElementHandle::find_by_accessible_label(window, label).next();
  let element = element.expect(label);
  let (at, size) = (element.absolute_position(), element.size());
  let position = LogicalPosition::new(at.x + size.width / 2.0, at.y + size.height / 2.0);
  let button = PointerEventButton::Right;
  let window = window.window();
  window.dispatch_event(WindowEvent::PointerMoved { position });
  window.dispatch_event(WindowEvent::PointerPressed { position, button });
  window.dispatch_event(WindowEvent::PointerReleased { position, button });
}

#[test]
fn bindmedia_cards_sidebar_and_filters() {
  let (_backend, window, studio) = open();
  let bridge = window.global::<MediaBridge>();
  assert_eq!(names(&window), ["Zulu Loop.mp4", "Photo.jpg", "Song.mp3"]);
  let rows = bridge.get_sidebar();
  let lines: Vec<String> = rows
    .iter()
    .map(|row| {
      format!(
        "{}{} {}",
        if row.selected { "*" } else { "" },
        row.label,
        row.count
      )
    })
    .collect();
  assert_eq!(lines, ["*All Media 3", "Backgrounds 1", "Outside ! 1"]);
  let cards = window.get_media_items();
  let (video, image) = (cards.row_data(0).unwrap(), cards.row_data(1).unwrap());
  assert_eq!(video.duration, "1:15");
  assert_eq!(
    (image.resolution.as_str(), image.is_outside),
    ("1080p", true)
  );
  let badges: Vec<String> = bridge
    .get_extra()
    .iter()
    .map(|x| x.badge.to_string())
    .collect();
  assert_eq!(badges, ["LOOP", "IMG", "AUD"]);
  let kinds: Vec<String> = bridge.get_kinds().iter().map(Into::into).collect();
  assert_eq!(kinds, ["All", "Video", "Image", "Audio"]);

  bridge.invoke_kind_clicked(2);
  assert_eq!(names(&window), ["Photo.jpg"]);
  bridge.invoke_kind_clicked(0);
  bridge.invoke_sidebar_clicked(1);
  assert_eq!(names(&window), ["Zulu Loop.mp4"]);
  bridge.invoke_sidebar_clicked(2);
  assert_eq!(names(&window), ["Photo.jpg"]);
  bridge.invoke_sidebar_clicked(0);
  bridge.invoke_search_edited("song".into());
  assert_eq!(names(&window), ["Song.mp3"]);
  bridge.invoke_search_edited("nothing".into());
  assert_eq!(bridge.get_empty_title(), "No media match your search");

  // The last audio item goes while its chip is on: the filter stays, no chip is lit (as React).
  bridge.invoke_search_edited("".into());
  bridge.invoke_kind_clicked(3);
  assert_eq!((names(&window).len(), bridge.get_kind()), (1, 3));
  studio.dispatch(|state, _| state.media_items.retain(|media| media.record.id != "m3"));
  assert_eq!((names(&window).len(), bridge.get_kind()), (0, -1));
}

#[test]
fn bindmedia_clicks_import_and_click_mode() {
  let (backend, window, studio) = open();
  let bridge = window.global::<MediaBridge>();
  bridge.invoke_card_clicked(0);
  assert_eq!(studio.state().preview_media_id.as_deref(), Some("m1"));
  assert!(studio.state().output.output_state.background.is_none());
  bridge.invoke_card_double_clicked(0);
  let live = studio.state().output.output_state.background.clone();
  assert_eq!(live.unwrap().src, "media://m1");
  assert!(window.get_media_items().row_data(0).unwrap().is_live);

  assert!(bridge.get_double_show());
  bridge.invoke_click_mode_clicked();
  let behavior = studio.state().settings.library.media_click_behavior;
  assert_eq!(behavior, MediaClickBehavior::SingleClickShow);
  assert!(!bridge.get_double_show());
  bridge.invoke_card_clicked(1); // shows at once now
  assert_eq!(
    studio
      .state()
      .output
      .output_state
      .background
      .clone()
      .unwrap()
      .src,
    "media://m2"
  );

  backend.ok("pickMediaFiles", json!([]));
  bridge.invoke_import_clicked();
  bridge.invoke_empty_clicked();
  assert_eq!(backend.calls_to("pickMediaFiles").len(), 2);
}

#[test]
fn bindmedia_menu_and_transcode_thread() {
  let (backend, window, studio) = open();
  right_click(&window, "Zulu Loop.mp4");
  let labels: Vec<String> = window
    .get_context_menu_items()
    .iter()
    .filter(|entry| !entry.is_separator)
    .map(|entry| entry.label.to_string())
    .collect();
  assert_eq!(
    labels,
    [
      "Set as Background",
      "Add to Service",
      "Set as Logo",
      "Loop Playback",
      "Transcode to MP4\u{2026}",
      "Collections",
      "Reveal in File Manager",
      "Remove"
    ]
  );
  backend.ok("setMediaLoop", snapshot(&items()));
  window.invoke_menu_action("loop".into());
  assert_eq!(backend.calls_to("setMediaLoop"), [json!(["m1", false])]);

  window.invoke_menu_action("remove".into());
  let title = studio
    .state()
    .pending_confirm
    .as_ref()
    .map(|r| r.title.clone());
  assert_eq!(title.as_deref(), Some("Remove Media"));

  backend.ok("transcodeMedia", snapshot(&items()));
  window.invoke_menu_action("transcode".into());
  assert!(studio.state().transcode_jobs.contains_key("m1"));
  for _ in 0..200 {
    studio.tick();
    if studio.state().transcode_jobs.is_empty() {
      break;
    }
    std::thread::sleep(Duration::from_millis(10));
  }
  assert!(studio.state().transcode_jobs.is_empty());
  assert_eq!(backend.calls_to("transcodeMedia"), [json!(["m1", false])]);
}

#[test]
fn bindmedia_empty_library_says_so() {
  let (_backend, window, _studio) = open_with(&[]);
  let bridge = window.global::<MediaBridge>();
  assert_eq!(
    bridge.get_empty_title(),
    "Drop videos, images, or audio here"
  );
  assert_eq!(bridge.get_empty_action(), "+ Import Media");
}
