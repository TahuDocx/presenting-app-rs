#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use presenting_core::content::DeckItem;
use presenting_ui::state::control::{BackupModalMode, ControlState, HistoryAction};
use presenting_ui::state::history::HistoryCommand;
use presenting_ui::state::toasts::ToastTone;
use serde_json::{Value, json};
use support::FakeBackend;

fn new_ctl() -> ControlState {
  let mut ctl = ControlState::new();
  ctl.status_message = "S0".to_string();
  ctl.backup_modal_mode = Some(BackupModalMode::Restore);
  ctl.active_song_slug = Some("a".to_string());
  ctl.active_presentation_slug = Some("p".to_string());
  ctl.active_service_item_id = Some("i1".to_string());
  ctl.active_slide_index = Some(2);
  ctl.selected_slide_index = Some(3);
  let deck: DeckItem =
    serde_json::from_value(json!({"id":"x","kind":"song","title":"X","sections":[]})).unwrap();
  ctl.active_deck = Some(deck);
  push_history(&mut ctl);
  ctl
}

fn push_history(ctl: &mut ControlState) {
  let action = HistoryAction::SongArrangement {
    slug: "a".to_string(),
    arrangement: None,
  };
  ctl.history.push(HistoryCommand {
    id: "h1".to_string(),
    label: "x".to_string(),
    scope: Some("song".to_string()),
    undo: action.clone(),
    redo: action,
  });
}

fn names() -> [(&'static str, &'static str); 2] {
  [("timer-countdown", "Doors"), ("timer-clock", "Wall")]
}

fn script_loaders(be: &FakeBackend, ctl: &ControlState) {
  be.ok(
    "getShortcuts",
    serde_json::to_value(ctl.shortcuts.clone()).unwrap(),
  );
  be.ok("getSectionTypes", json!([]));
  be.ok("listSongs", json!({"songs": [], "corruptCount": 0}));
  be.ok(
    "listPresentations",
    json!({"presentations": [], "corruptCount": 0}),
  );
  be.ok(
    "listMedia",
    json!({"items": [], "collections": [], "mediaFolder": "D:/m"}),
  );
  be.ok("listPlaylists", json!({"playlists": [], "corruptCount": 0}));
  be.ok("listTemplates", json!({"templates": [], "corrupt": []}));
  be.ok("listStageLayouts", json!({"layouts": [], "corrupt": []}));
  be.ok("listMessages", json!([]));
}

fn timer_labels(ctl: &ControlState) -> Vec<String> {
  ctl
    .timers
    .iter()
    .map(|timer| timer.label.clone().unwrap_or_default())
    .collect()
}

fn expected_labels() -> Vec<String> {
  ["Doors", "Start 10:00", "Sermon", "Wall"]
    .iter()
    .map(|s| (*s).to_string())
    .collect()
}

fn restore_reply(files: u32) -> Value {
  json!({"restoredFiles": files, "sourcePath": "C:/B/a.zip", "includeMedia": false})
}

#[test]
fn control_restore_ok() {
  let mut ctl = new_ctl();
  let be = FakeBackend::new();
  be.ok("restoreBackup", restore_reply(42));
  be.ok(
    "getSettings",
    json!({"machine": {}, "library": {"timerNames": {"timer-countdown": "Doors", "timer-clock": "Wall"}}}),
  );
  script_loaders(&be, &ctl);

  assert!(ctl.restore_backup(&be, "C:/B/a.zip"));

  assert_eq!(ctl.status_message, "Restored backup (42 files)");
  assert_eq!(ctl.backup_modal_mode, None);
  assert!(ctl.active_song.is_none());
  assert_eq!(ctl.active_song_slug, None);
  assert!(ctl.active_presentation.is_none());
  assert_eq!(ctl.active_presentation_slug, None);
  assert!(ctl.active_playlist.is_none());
  assert_eq!(ctl.active_service_item_id, None);
  assert!(ctl.active_deck.is_none());
  assert_eq!(ctl.active_slide_index, None);
  assert_eq!(ctl.selected_slide_index, None);
  assert!(ctl.history.past.is_empty());
  assert_eq!(timer_labels(&ctl), expected_labels());
  assert_eq!(ctl.output.output_state.timers, ctl.timers);
  assert_eq!(ctl.settings.library.timer_names.len(), 2);
  for (id, label) in names() {
    assert_eq!(
      ctl.settings.library.timer_names.get(id).map(String::as_str),
      Some(label)
    );
  }
  assert_eq!(ctl.toasts.toasts.len(), 1);
  assert_eq!(ctl.toasts.toasts[0].tone, ToastTone::Success);
  assert_eq!(ctl.toasts.toasts[0].title, "Library backup restored");
  assert_eq!(
    ctl.toasts.toasts[0].detail.as_deref(),
    Some("Restored 42 file(s). Computer settings preserved.")
  );
  // React runs the loaders concurrently, so its first 11 calls are the requests; the Rust port is
  // sequential and a reply-driven `broadcastOutput` (live template reload) lands in between.
  let requests: Vec<String> = be
    .call_names()
    .into_iter()
    .filter(|name| name != "broadcastOutput")
    .collect();
  assert_eq!(
    requests[..11].to_vec(),
    vec![
      "restoreBackup",
      "getSettings",
      "getShortcuts",
      "getSectionTypes",
      "listSongs",
      "listPresentations",
      "listMedia",
      "listPlaylists",
      "listTemplates",
      "listStageLayouts",
      "listMessages",
    ]
  );
}

#[test]
fn control_restore_fail() {
  let mut ctl = new_ctl();
  ctl.active_song_slug = Some("keep".to_string());
  let be = FakeBackend::new();
  be.fail("restoreBackup", "IO_ERROR", "bad zip");
  be.ok("logError", json!(null));

  assert!(!ctl.restore_backup(&be, "C:/B/a.zip"));

  assert_eq!(ctl.status_message, "S0");
  assert_eq!(ctl.active_song_slug, Some("keep".to_string()));
  assert_eq!(ctl.backup_modal_mode, Some(BackupModalMode::Restore));
  assert_eq!(ctl.history.past.len(), 1);
  assert_eq!(ctl.toasts.toasts.len(), 1);
  assert_eq!(ctl.toasts.toasts[0].tone, ToastTone::Error);
  assert_eq!(ctl.toasts.toasts[0].title, "bad zip");
  assert_eq!(ctl.toasts.toasts[0].detail.as_deref(), Some("[IO_ERROR]"));
  assert_eq!(be.call_names(), vec!["restoreBackup", "logError"]);
}

#[test]
fn control_restore_settings_fail() {
  let mut ctl = new_ctl();
  for (id, label) in names() {
    ctl
      .settings
      .library
      .timer_names
      .insert(id.to_string(), label.to_string());
  }
  let be = FakeBackend::new();
  be.ok("restoreBackup", restore_reply(3));
  be.fail("getSettings", "IO_ERROR", "settings gone");
  script_loaders(&be, &ctl);

  assert!(ctl.restore_backup(&be, "C:/B/a.zip"));

  assert_eq!(ctl.status_message, "Restored backup (3 files)");
  assert_eq!(timer_labels(&ctl), expected_labels());
  assert_eq!(ctl.toasts.toasts.len(), 1);
  assert_eq!(ctl.toasts.toasts[0].tone, ToastTone::Success);
  assert_eq!(ctl.toasts.toasts[0].title, "Library backup restored");
}
