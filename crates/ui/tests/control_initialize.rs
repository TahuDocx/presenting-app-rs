#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use presenting_core::group_colors::default_section_types;
use presenting_core::service::ServicePlaylist;
use presenting_core::settings::{self, EmptyBackground, LibrarySettings, MachineSettings};
use presenting_core::shortcuts::{ShortcutArrowPreset, create_default_shortcuts_config};
use presenting_core::types::{
  BackgroundFit, BackgroundKind, BackgroundPriority, BackgroundSpec, InitialOutputMode,
  default_stage_layout, default_template,
};
use presenting_ui::state::control::ControlState;
use presenting_ui::state::toasts::ToastTone;
use serde_json::{Value, json};
use support::FakeBackend;

const LOAD: [&str; 15] = [
  "getSettings",
  "getShortcuts",
  "getSectionTypes",
  "listSongs",
  "listPresentations",
  "listMedia",
  "listTemplates",
  "getRecoverySession",
  "listPlaylists",
  "listDisplays",
  "listStageLayouts",
  "listMessages",
  "getLibraryLockStatus",
  "getRemoteStatus",
  "listFonts",
];

fn sm(id: &str) -> Value {
  json!({"id": id, "name": id, "itemCount": 0, "updatedAt": "2026-12-01T00:00:00.000Z"})
}

fn pl(id: &str) -> Value {
  json!({
    "schemaVersion": 1,
    "id": id,
    "name": id,
    "createdAt": "2026-12-01T00:00:00.000Z",
    "updatedAt": "2026-12-01T00:00:00.000Z",
    "items": []
  })
}

fn playlist(id: &str) -> ServicePlaylist {
  serde_json::from_value(pl(id)).unwrap()
}

fn remote_status() -> Value {
  json!({
    "enabled": true,
    "running": true,
    "port": 7777,
    "pin": "123456",
    "pinLength": 6,
    "selectedAddress": null,
    "url": "http://192.168.1.5:7777",
    "qrSvg": null,
    "interfaces": [],
    "connectedClients": [],
    "maxFailedAttempts": 5,
    "lockoutSeconds": 60
  })
}

/// Queues every startup reply. `fail_reads` queues failures for `getSettings` and
/// `getRecoverySession` instead of the ok replies.
fn script_all(
  be: &FakeBackend,
  playlists: Vec<Value>,
  recovery: Value,
  reopen: bool,
  last_playlist: Option<&str>,
  fail_reads: bool,
) {
  if fail_reads {
    be.fail("getSettings", "IO_ERROR", "Cannot read settings");
    be.fail("getRecoverySession", "IO_ERROR", "no recovery");
  } else {
    let machine = MachineSettings {
      safe_area_pct: 7.0,
      last_playlist_id: last_playlist.map(str::to_string),
      ..MachineSettings::default()
    };
    let library = LibrarySettings {
      reopen_last_on_startup: reopen,
      logo_media: Some("media://local/logo.png".to_string()),
      empty_background: EmptyBackground::Logo,
      background_priority: settings::BackgroundPriority::Media,
      initial_output: settings::InitialOutputMode::Logo,
      timer_names: [("timer-countdown".to_string(), "Doors".to_string())]
        .into_iter()
        .collect(),
      ..LibrarySettings::default()
    };
    be.ok(
      "getSettings",
      json!({
        "machine": serde_json::to_value(machine).unwrap(),
        "library": serde_json::to_value(library).unwrap()
      }),
    );
    be.ok("getRecoverySession", recovery);
  }
  be.ok(
    "getShortcuts",
    serde_json::to_value(create_default_shortcuts_config(
      ShortcutArrowPreset::LeftRight,
    ))
    .unwrap(),
  );
  be.ok(
    "getSectionTypes",
    serde_json::to_value(default_section_types()).unwrap(),
  );
  be.ok("listSongs", json!({"songs": [], "corruptCount": 0}));
  be.ok(
    "listPresentations",
    json!({"presentations": [], "corruptCount": 0}),
  );
  be.ok(
    "listMedia",
    json!({"collections": [], "items": [], "mediaFolder": "C:/Media"}),
  );
  be.ok(
    "listTemplates",
    json!({"templates": [serde_json::to_value(default_template()).unwrap()], "corrupt": []}),
  );
  be.ok(
    "listPlaylists",
    json!({"playlists": playlists, "corruptCount": 0}),
  );
  be.ok("listDisplays", json!([]));
  be.ok("listMessages", json!([]));
  be.ok(
    "listStageLayouts",
    json!({"layouts": [serde_json::to_value(default_stage_layout()).unwrap()], "corrupt": []}),
  );
  be.ok(
    "getLibraryLockStatus",
    json!({"state": "acquired", "readOnly": false, "stale": false}),
  );
  be.ok("getRemoteStatus", remote_status());
  be.ok(
    "listFonts",
    json!({"bundled": ["Inter"], "system": ["Arial"]}),
  );
  be.ok(
    "saveMachineSettings",
    serde_json::to_value(MachineSettings::default()).unwrap(),
  );
}

fn calls(be: &FakeBackend) -> Vec<String> {
  be.call_names()
    .into_iter()
    .filter(|name| name != "broadcastOutput")
    .collect()
}

fn load_names() -> Vec<String> {
  LOAD.iter().map(|name| (*name).to_string()).collect()
}

fn load_plus(extra: &[&str]) -> Vec<String> {
  let mut names = load_names();
  names.extend(extra.iter().map(|name| (*name).to_string()));
  names
}

fn fresh() -> ControlState {
  let mut ctl = ControlState::new();
  ctl.now_ms = 1_000_000;
  ctl
}

fn snap(ctl: &ControlState, playlist_id: &str) -> Value {
  json!({
    "schemaVersion": 1,
    "savedAt": "2026-12-20T10:00:00.000Z",
    "activePlaylistId": playlist_id,
    "activeServiceItemId": null,
    "activeDeckKind": null,
    "activeDeckSlug": null,
    "activeSlideIndex": null,
    "outputState": serde_json::to_value(&ctl.output.output_state).unwrap()
  })
}

fn timer_labels(
  ctl_timers: &[presenting_core::types::TimerState],
) -> Vec<(String, Option<String>)> {
  ctl_timers
    .iter()
    .map(|timer| (timer.id.clone(), timer.label.clone()))
    .collect()
}

#[test]
fn control_init_all_ok() {
  let be = FakeBackend::new();
  script_all(&be, vec![sm("pl-a")], Value::Null, false, None, false);
  let mut ctl = fresh();
  ctl.initialize_studio(&be);

  assert_eq!(calls(&be), load_names());
  assert!(ctl.toasts.toasts.is_empty());
  let spec = BackgroundSpec {
    kind: BackgroundKind::Image,
    src: "media://local/logo.png".to_string(),
    fit: Some(BackgroundFit::Contain),
    muted: Some(true),
    loop_playback: Some(true),
  };
  let out = &ctl.output.output_state;
  assert_eq!(out.logo_media, Some(Some(spec.clone())));
  assert_eq!(out.empty_background, Some(spec));
  assert_eq!(out.background_priority, BackgroundPriority::Media);
  assert_eq!(out.safe_area_pct, Some(7.0));
  assert_eq!(out.idle_output, Some(Some(InitialOutputMode::Logo)));
  let expected: Vec<(String, Option<String>)> = [
    ("timer-countdown", "Doors"),
    ("timer-countdown-to", "Start 10:00"),
    ("timer-elapsed", "Sermon"),
    ("timer-clock", "System Clock"),
  ]
  .iter()
  .map(|(id, label)| ((*id).to_string(), Some((*label).to_string())))
  .collect();
  assert_eq!(timer_labels(&ctl.timers), expected);
  assert_eq!(timer_labels(&out.timers), expected);
  assert!(ctl.has_checked_recovery);
  assert_eq!(ctl.recovery_snapshot, None);
  assert_eq!(ctl.font_catalog.bundled, vec!["Inter".to_string()]);
  assert_eq!(ctl.font_catalog.system, vec!["Arial".to_string()]);
  assert_eq!(ctl.remote_status.as_ref().unwrap().port, 7777);
  assert!(ctl.active_playlist.is_none());
  assert_eq!(out.rev, 8);
}

#[test]
fn control_init_keeps_idle_and_timers() {
  let be = FakeBackend::new();
  script_all(&be, vec![sm("pl-a")], Value::Null, false, None, false);
  let mut ctl = fresh();
  ctl.output.set_output(&be, |s| s.idle_output = Some(None));
  let first_timer = ctl.timers[0].clone();
  ctl.output.set_timers(&be, vec![first_timer]);
  let rev_before = ctl.output.output_state.rev;
  ctl.initialize_studio(&be);

  let out = &ctl.output.output_state;
  assert_eq!(out.idle_output, Some(None));
  let ids: Vec<&str> = out.timers.iter().map(|t| t.id.as_str()).collect();
  assert_eq!(ids, vec!["timer-countdown"]);
  assert_eq!(out.rev, rev_before + 6);
  assert_eq!(ctl.timers[0].id, "timer-countdown");
  assert_eq!(ctl.timers[0].label.as_deref(), Some("Doors"));
}

#[test]
fn control_init_recovery() {
  // Recovery playlist is valid: reopened although reopen_last_on_startup is off.
  let be = FakeBackend::new();
  let mut ctl = fresh();
  let s = snap(&ctl, "pl-a");
  script_all(&be, vec![sm("pl-a")], s, false, None, false);
  be.ok("readPlaylist", pl("pl-a"));
  ctl.initialize_studio(&be);
  assert_eq!(
    calls(&be),
    load_plus(&["readPlaylist", "saveMachineSettings"])
  );
  assert_eq!(ctl.active_playlist.as_ref().unwrap().id, "pl-a");
  assert_eq!(
    ctl.recovery_snapshot.as_ref().unwrap().active_playlist_id,
    Some("pl-a".to_string())
  );
  assert!(ctl.has_checked_recovery);

  // Corrupt playlist: not opened, snapshot still stored.
  let be = FakeBackend::new();
  let mut ctl = fresh();
  let s = snap(&ctl, "pl-a");
  let mut corrupt = sm("pl-a");
  corrupt["corrupt"] = json!(true);
  script_all(&be, vec![corrupt], s, false, None, false);
  ctl.initialize_studio(&be);
  assert_eq!(calls(&be), load_names());
  assert!(ctl.active_playlist.is_none());
  assert!(ctl.recovery_snapshot.is_some());

  // Playlist missing from the list: not opened.
  let be = FakeBackend::new();
  let mut ctl = fresh();
  let s = snap(&ctl, "pl-a");
  script_all(&be, vec![sm("pl-z")], s, false, None, false);
  ctl.initialize_studio(&be);
  assert_eq!(calls(&be), load_names());
  assert!(ctl.active_playlist.is_none());

  // Already active: stays.
  let be = FakeBackend::new();
  let mut ctl = fresh();
  let s = snap(&ctl, "pl-a");
  script_all(&be, vec![sm("pl-a")], s, false, None, false);
  ctl.active_playlist = Some(playlist("pl-a"));
  ctl.initialize_studio(&be);
  assert_eq!(calls(&be), load_names());
  assert_eq!(ctl.active_playlist.as_ref().unwrap().id, "pl-a");
}

#[test]
fn control_init_recovery_wins_over_last_playlist() {
  let be = FakeBackend::new();
  let mut ctl = fresh();
  let s = snap(&ctl, "pl-b");
  script_all(
    &be,
    vec![sm("pl-a"), sm("pl-b")],
    s,
    true,
    Some("pl-a"),
    false,
  );
  be.ok("readPlaylist", pl("pl-b"));
  ctl.initialize_studio(&be);

  let mut expected = load_names();
  let at = expected.iter().position(|n| n == "listPlaylists").unwrap() + 1;
  expected.insert(at, "saveMachineSettings".to_string());
  expected.insert(at, "readPlaylist".to_string());
  assert_eq!(calls(&be), expected);
  assert_eq!(be.calls_to("readPlaylist"), vec![json!(["pl-b"])]);
  assert_eq!(ctl.active_playlist.as_ref().unwrap().id, "pl-b");
  assert!(ctl.recovery_snapshot.is_some());
  assert!(ctl.has_checked_recovery);
}

#[test]
fn control_init_failures() {
  let be = FakeBackend::new();
  script_all(&be, vec![], Value::Null, false, None, true);
  let mut ctl = fresh();
  ctl.initialize_studio(&be);

  let mut expected = load_names();
  expected.insert(1, "logError".to_string());
  assert_eq!(calls(&be), expected);
  assert_eq!(ctl.toasts.toasts.len(), 1);
  assert_eq!(ctl.toasts.toasts[0].tone, ToastTone::Error);
  assert_eq!(ctl.toasts.toasts[0].title, "Cannot read settings");
  assert_eq!(ctl.toasts.toasts[0].detail, Some("[IO_ERROR]".to_string()));
  assert!(ctl.has_checked_recovery);
  assert_eq!(ctl.recovery_snapshot, None);
}
