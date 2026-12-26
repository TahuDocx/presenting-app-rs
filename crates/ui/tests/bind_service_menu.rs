//! The row menu of the Service panel.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::rc::Rc;
use std::sync::Arc;

use presenting_ui::ControlWindow;
use presenting_ui::bind::Studio;
use serde_json::json;
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, LogicalSize, Model};
use support::FakeBackend;

/// A playlist with a song, a looping library audio, a note and an image; `p1` is open.
fn open() -> (Arc<FakeBackend>, ControlWindow, Rc<Studio>) {
  i_slint_backend_testing::init_no_event_loop();
  let backend = Arc::new(FakeBackend::new());
  let window = ControlWindow::new().unwrap();
  window.window().set_size(LogicalSize::new(1440.0, 900.0));
  let studio = Studio::new(&window, backend.clone());
  backend.ok(
    "readPlaylist",
    json!({"schemaVersion": 1, "id": "p1", "name": "Sunday", "createdAt": "", "updatedAt": "",
    "items": [
      {"id": "a", "kind": "song", "title": "Grace", "songSlug": "grace"},
      {"id": "b", "kind": "audio", "title": "Pad", "mediaId": "m1"},
      {"id": "c", "kind": "note", "title": "Cue"},
      {"id": "d", "kind": "media", "title": "Sky", "mediaKind": "image"}
    ]}),
  );
  studio.dispatch(|state, be| {
    state.media_items = vec![
      serde_json::from_value(json!({"id": "m1", "name": "Pad", "filePath": "p.mp3",
        "kind": "audio", "collections": [], "sizeBytes": 0, "codecStatus": "native",
        "loop": true, "addedAt": "", "mediaUrl": "media://m1",
        "isOutsideMediaFolder": false, "missingOnDisk": false}))
      .unwrap(),
    ];
    state.open_playlist(be, "p1");
  });
  (backend, window, studio)
}

fn titles(window: &ControlWindow) -> Vec<String> {
  let rows = window.get_service_items();
  rows.iter().map(|row| row.title.to_string()).collect()
}

/// `id|label` per entry, `!` when disabled, `+` with an icon, `-` for a separator.
fn menu(window: &ControlWindow, index: i32) -> Vec<String> {
  window.invoke_context_menu_opening("service".into(), index);
  let entries = window.get_context_menu_items();
  let lines = entries.iter().map(|entry| {
    if entry.is_separator {
      return "-".to_string();
    }
    let off = if entry.disabled { "!" } else { "" };
    let icon = if entry.icon.size().width > 0 { "+" } else { "" };
    format!("{off}{icon}{}|{}", entry.id, entry.label)
  });
  lines.collect()
}

#[test]
fn svcmenu_entries_match_react() {
  let (_backend, window, _studio) = open();
  assert_eq!(
    menu(&window, 1),
    [
      "+svc-present|Present",
      "+svc-loop|Loop Playback",
      "!+svc-note|Edit Note…",
      "+svc-up|Move Up",
      "+svc-down|Move Down",
      "+svc-dup|Duplicate Item",
      "-",
      "+svc-remove|Remove from Service"
    ]
  );
  assert_eq!(menu(&window, 0)[2], "!+svc-up|Move Up");
  assert_eq!(menu(&window, 2)[0], "!+svc-present|Present");
  assert_eq!(menu(&window, 3)[3], "!+svc-down|Move Down");
  assert!(menu(&window, -1).is_empty());
}

#[test]
fn svcmenu_acts_on_the_clicked_row() {
  let (backend, window, _studio) = open();
  let position = LogicalPosition::new(120.0, 150.0);
  let button = PointerEventButton::Right;
  let slint_window = window.window();
  slint_window.dispatch_event(WindowEvent::PointerMoved { position });
  slint_window.dispatch_event(WindowEvent::PointerPressed { position, button });
  slint_window.dispatch_event(WindowEvent::PointerReleased { position, button });
  assert_eq!(window.get_context_menu_kind(), "service");
  let row = usize::try_from(window.get_context_menu_index()).unwrap();
  let before = titles(&window);
  window.invoke_menu_action("svc-dup".into());
  assert_eq!(titles(&window).len(), 5);
  assert_eq!(titles(&window)[row + 1], before[row]);
  window.invoke_menu_action("svc-remove".into());
  assert_eq!(titles(&window), before);
  assert!(backend.calls_to("readSong").is_empty());
}
