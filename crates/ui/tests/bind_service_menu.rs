//! The row menu of the Service panel.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::rc::Rc;
use std::sync::Arc;

use i_slint_backend_testing::ElementHandle;
use presenting_core::types::AudioStatus;
use presenting_ui::ControlWindow;
use presenting_ui::bind::Studio;
use presenting_ui::state::output::ClearLayerTarget;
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
      {"id": "b", "kind": "audio", "title": "Pad", "mediaId": "m1",
        "mediaSrc": "media://m1"},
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
      "+svc-note|Edit Note…",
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

/// Right-click at `position`, as the mouse does.
fn right_click(window: &ControlWindow, position: LogicalPosition) {
  let button = PointerEventButton::Right;
  let window = window.window();
  window.dispatch_event(WindowEvent::PointerMoved { position });
  window.dispatch_event(WindowEvent::PointerPressed { position, button });
  window.dispatch_event(WindowEvent::PointerReleased { position, button });
}

/// React always says "Present", also when the click pauses.
#[test]
fn svcmenu_says_pause_on_the_row_that_plays() {
  let (backend, window, studio) = open();
  let status = || studio.state().output.output_state.audio.status;
  let first = |index| menu(&window, index)[0].clone();
  let row = ElementHandle::find_by_accessible_label(&window, "Pad").next();
  let at = row.unwrap().absolute_position();
  right_click(&window, LogicalPosition::new(at.x + 5.0, at.y + 5.0));
  assert_eq!(window.get_context_menu_index(), 1);

  assert_eq!(first(1), "+svc-present|Present");
  window.invoke_menu_action("svc-present".into());
  assert_eq!(status(), AudioStatus::Playing);
  assert_eq!(first(0), "+svc-present|Present", "another row");

  assert_eq!(first(1), "+svc-pause|Pause Audio");
  window.invoke_menu_action("svc-pause".into());
  assert_eq!(status(), AudioStatus::Paused);
  assert_eq!(first(1), "+svc-present|Present");
  window.invoke_menu_action("svc-present".into());
  assert_eq!(status(), AudioStatus::Playing);

  // The sound ends while the menu is open: "Pause Audio" does not start it again.
  assert_eq!(first(1), "+svc-pause|Pause Audio");
  studio.dispatch(|state, be| state.output.clear_layer(be, ClearLayerTarget::Audio));
  let calls = backend.calls_to("broadcastOutput").len();
  window.invoke_menu_action("svc-pause".into());
  assert_eq!(status(), AudioStatus::Idle);
  assert_eq!(backend.calls_to("broadcastOutput").len(), calls);
}

#[test]
fn svcmenu_acts_on_the_clicked_row() {
  let (backend, window, _studio) = open();
  right_click(&window, LogicalPosition::new(120.0, 150.0));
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
