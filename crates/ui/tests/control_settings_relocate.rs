#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use presenting_core::content::DeckItem;
use presenting_core::lock::LockState;
use presenting_core::settings::Theme;
use presenting_ui::state::control::ControlState;
use presenting_ui::state::toasts::ToastTone;
use serde_json::json;
use support::FakeBackend;

fn new_ctl() -> ControlState {
  let mut ctl = ControlState::new();
  ctl.status_message = "S0".to_string();
  ctl.active_song_slug = Some("a".to_string());
  let deck: DeckItem = serde_json::from_value(json!({
    "id": "x",
    "kind": "song",
    "title": "X",
    "sections": []
  }))
  .unwrap();
  ctl.active_deck = Some(deck);
  ctl.active_slide_index = Some(2);
  ctl.selected_slide_index = Some(3);
  ctl
}

fn queue_ok_replies(be: &FakeBackend, ctl: &ControlState) {
  be.ok(
    "relocateLibraryFolder",
    json!({
      "machine": {"libraryFolder": "D:/Lib"},
      "library": {"theme": "light"},
      "lockStatus": {"state": "acquired", "readOnly": false, "stale": false},
      "libraryDir": "D:/Lib"
    }),
  );
  be.ok(
    "getShortcuts",
    serde_json::to_value(ctl.shortcuts.clone()).unwrap(),
  );
  be.ok("getSectionTypes", json!([]));
  be.ok("listSongs", json!({"songs": [], "corruptCount": 0}));
  be.ok(
    "listMedia",
    json!({"items": [], "collections": [], "mediaFolder": "D:/Lib/media"}),
  );
  be.ok("listPlaylists", json!({"playlists": [], "corruptCount": 0}));
  be.ok("listTemplates", json!({"templates": [], "corrupt": []}));
  be.ok("listMessages", json!([]));
}

#[test]
fn control_settings_relocate_ok() {
  let mut ctl = new_ctl();
  let be = FakeBackend::new();
  queue_ok_replies(&be, &ctl);

  assert!(ctl.relocate_library_folder(&be, Some("D:/Lib")));
  assert_eq!(ctl.status_message, "Library folder set to D:/Lib");
  assert_eq!(ctl.active_deck, None);
  assert_eq!(ctl.active_song, None);
  assert_eq!(ctl.active_song_slug, None);
  assert_eq!(ctl.active_slide_index, None);
  assert_eq!(ctl.selected_slide_index, None);
  assert_eq!(ctl.library_lock.state, LockState::Acquired);
  assert_eq!(
    ctl.settings.machine.library_folder,
    Some("D:/Lib".to_string())
  );
  assert_eq!(ctl.settings.library.theme, Theme::Light);
  assert!(ctl.toasts.toasts.is_empty());
  assert_eq!(
    &be.call_names()[..7],
    &[
      "relocateLibraryFolder",
      "getShortcuts",
      "getSectionTypes",
      "listSongs",
      "listMedia",
      "listPlaylists",
      "listTemplates",
    ]
  );
  assert_eq!(be.calls_to("listMessages").len(), 1);
  assert_eq!(
    be.calls_to("relocateLibraryFolder"),
    vec![json!(["D:/Lib"])]
  );
}

#[test]
fn control_settings_relocate_default_arg() {
  let mut ctl = new_ctl();
  let be = FakeBackend::new();
  queue_ok_replies(&be, &ctl);

  assert!(ctl.relocate_library_folder(&be, None));
  assert_eq!(be.calls_to("relocateLibraryFolder"), vec![json!([null])]);
}

#[test]
fn control_settings_relocate_fail() {
  let mut ctl = new_ctl();
  ctl.active_song_slug = Some("keep".to_string());
  let be = FakeBackend::new();
  be.fail("relocateLibraryFolder", "INVALID_INPUT", "Not a folder");

  assert!(!ctl.relocate_library_folder(&be, Some("D:/Bad")));
  assert_eq!(ctl.status_message, "S0");
  assert_eq!(ctl.active_song_slug, Some("keep".to_string()));
  assert_eq!(ctl.toasts.toasts.len(), 1);
  assert_eq!(ctl.toasts.toasts[0].tone, ToastTone::Error);
  assert_eq!(ctl.toasts.toasts[0].title, "Not a folder");
  assert_eq!(
    ctl.toasts.toasts[0].detail.as_deref(),
    Some("[INVALID_INPUT]")
  );
  assert_eq!(be.call_names(), vec!["relocateLibraryFolder", "logError"]);
}
