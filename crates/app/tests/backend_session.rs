//! `AppBackend` app info, window calls, backups, recovery, start and shutdown.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use presenting_app::backend::BackendEvent;
use presenting_core::ports::Backend;
use presenting_core::recovery::RecoverySessionSnapshot;
use presenting_core::screens::SECOND_SCREEN_ID;
use presenting_core::settings::ScreenSettings;
use presenting_core::workspace::{WindowKind, WindowsOpenPatch};
use serde_json::json;
use support::{Fixture, assert_locked};

fn snapshot(be: &dyn Backend) -> RecoverySessionSnapshot {
  serde_json::from_value(json!({
    "schemaVersion": 1, "savedAt": "2026-12-22T10:00:00.000Z", "activePlaylistId": "pl-a",
    "activeServiceItemId": null, "activeDeckKind": null, "activeDeckSlug": null,
    "activeSlideIndex": null, "outputState": be.get_output_state().unwrap()
  }))
  .unwrap()
}

#[test]
fn appsession_window_calls_and_monitors() {
  let fx = Fixture::new();
  let be: &dyn Backend = &*fx.backend;
  let info = be.get_app_info().unwrap();
  assert_eq!(info.name, "presenting-app");
  assert_eq!(info.library_dir, fx.dir.path().display().to_string());
  let err = be.force_test_error().unwrap_err();
  assert_eq!(err.message, "Intentional IPC error test");
  be.log_error("boom", None).unwrap();

  be.minimize_window().unwrap();
  be.maximize_window().unwrap();
  be.close_window().unwrap();
  assert_eq!(fx.take_calls(), ["minimize", "toggle_maximized"]);
  assert_eq!(fx.take_events(), [BackendEvent::CloseRequested]);

  let machine = be.set_output_display(Some("2")).unwrap();
  assert_eq!(machine.output_monitor.as_deref(), Some("2"));
  assert_eq!(fx.take_calls(), ["place_window Output Some(\"2\")"]);
  be.set_stage_display(Some("3")).unwrap();
  let machine = be.set_confidence_display(Some("4")).unwrap();
  // Only the window whose display was chosen moves.
  assert_eq!(
    fx.take_calls(),
    [
      "place_window Stage Some(\"3\")",
      "place_window Confidence Some(\"4\")"
    ]
  );
  assert_eq!(machine.stage_monitor.as_deref(), Some("3"));
  assert_eq!(machine.confidence_monitor.as_deref(), Some("4"));
  assert_eq!(
    be.set_output_display(Some("")).unwrap().output_monitor,
    None
  );
}

#[test]
fn appsession_second_output_has_its_own_display() {
  let fx = Fixture::new();
  let be: &dyn Backend = &*fx.backend;
  let screens = |monitor: Option<&str>, name: &str| {
    let screen = ScreenSettings {
      monitor: monitor.map(ToString::to_string),
      ..ScreenSettings::new(SECOND_SCREEN_ID, name)
    };
    serde_json::json!({ "screens": [screen] })
  };
  let second = WindowsOpenPatch {
    second: Some(true),
    ..WindowsOpenPatch::default()
  };
  be.save_machine_settings(&screens(None, "Livestream"))
    .unwrap();
  assert_eq!(be.toggle_window(WindowKind::Second).unwrap(), second);
  assert_eq!(fx.take_calls(), ["toggle_window Second None"]);

  // Another display: every window finds its place again, this one first.
  be.save_machine_settings(&screens(Some("2"), "Livestream"))
    .unwrap();
  let placed = [
    "place_window Second Some(\"2\")",
    "place_window Output None",
    "place_window Stage None",
    "place_window Confidence None",
  ];
  assert_eq!(fx.take_calls(), placed);
  be.save_machine_settings(&screens(Some("2"), "OBS"))
    .unwrap();
  assert_eq!(fx.take_calls(), [] as [&str; 0], "only the name changed");

  be.toggle_window(WindowKind::Second).unwrap();
  assert_eq!(fx.take_calls(), ["toggle_window Second Some(\"2\")"]);
  assert_eq!(be.toggle_window(WindowKind::Second).unwrap(), second);
  let calls = fx.take_calls();
  assert_eq!(calls[0], "toggle_window Second Some(\"2\")");
  assert_eq!(calls[1..], placed, "the main output may fill this display");
}

#[test]
fn appsession_opens_places_and_closes_the_display_windows() {
  let fx = Fixture::new();
  let be: &dyn Backend = &*fx.backend;
  let output = |open| WindowsOpenPatch {
    output: Some(open),
    ..WindowsOpenPatch::default()
  };
  assert_eq!(be.toggle_window(WindowKind::Output).unwrap(), output(true));
  assert_eq!(be.toggle_window(WindowKind::Output).unwrap(), output(false));
  be.set_output_display(Some("2")).unwrap();
  be.toggle_window(WindowKind::Output).unwrap();
  fx.backend.place_windows();
  assert_eq!(
    fx.take_calls(),
    [
      "toggle_window Output None",
      "toggle_window Output None",
      "place_window Output Some(\"2\")",
      "toggle_window Output Some(\"2\")",
      // Outputs first: Stage and Confidence keep off their displays.
      "place_window Second None",
      "place_window Output Some(\"2\")",
      "place_window Stage None",
      "place_window Confidence None",
    ]
  );

  // The system closed it: the state must hear about it.
  assert_eq!(fx.take_events(), []);
  fx.backend.window_closed(WindowKind::Output);
  assert_eq!(
    fx.take_events(),
    [BackendEvent::WindowsChanged(output(false))]
  );

  be.set_stage_display(Some("3")).unwrap();
  let fx_calls = fx.take_calls();
  assert_eq!(fx_calls, ["place_window Stage Some(\"3\")"]);
  // The fourth call of the fake closes a window.
  let stage = WindowsOpenPatch {
    stage: Some(false),
    ..WindowsOpenPatch::default()
  };
  assert_eq!(be.toggle_window(WindowKind::Stage).unwrap(), stage);
  assert_eq!(fx.take_calls(), ["toggle_window Stage Some(\"3\")"]);

  let confidence = WindowsOpenPatch {
    confidence: Some(true),
    ..WindowsOpenPatch::default()
  };
  assert_eq!(
    be.toggle_window(WindowKind::Confidence).unwrap(),
    confidence
  );
  assert_eq!(fx.take_calls(), ["toggle_window Confidence None"]);
}

#[test]
fn appsession_backup_and_restore() {
  let fx = Fixture::new();
  let be: &dyn Backend = &*fx.backend;
  assert_eq!(be.pick_backup_save_path().unwrap(), None);
  assert_eq!(be.pick_backup_restore_file().unwrap(), None);
  assert_eq!(
    fx.take_calls(),
    [
      "pick_save_path Save Library Backup presenting-app-backup.zip ZIP Archives=zip",
      "pick_files Select Library Backup Archive Some(\"backups\") ZIP Archives=zip false"
    ]
  );
  be.save_library_settings(&json!({ "accent": "#111111" }))
    .unwrap();
  let made = be.create_backup(None).unwrap();
  assert_eq!(be.list_backups().unwrap().len(), 1);
  be.save_library_settings(&json!({ "accent": "#222222" }))
    .unwrap();
  be.restore_backup(&made.file_path).unwrap();
  assert_eq!(be.get_settings().unwrap().library.accent, "#111111");

  let locked = Fixture::locked();
  let be: &dyn Backend = &*locked.backend;
  assert_locked(be.restore_backup("x.zip"));
  be.create_backup(None).unwrap();
}

#[test]
fn appsession_recovery_is_latched_at_open() {
  let first = Fixture::new();
  let be: &dyn Backend = &*first.backend;
  be.save_recovery_session(&snapshot(be)).unwrap();
  assert_eq!(be.get_recovery_session().unwrap(), None);
  let Fixture { backend, dir, .. } = first;
  drop(backend);

  let second = Fixture::over(dir);
  let be: &dyn Backend = &*second.backend;
  let latched = be.get_recovery_session().unwrap().unwrap();
  assert_eq!(latched.active_playlist_id.as_deref(), Some("pl-a"));
  be.clear_recovery_session().unwrap();
  assert_eq!(be.get_recovery_session().unwrap(), None);
  assert!(!second.backend.paths().recovery_file.exists());
}

#[test]
fn appsession_confirmed_close_backs_up_and_unlocks() {
  let fx = Fixture::new();
  let be: &dyn Backend = &*fx.backend;
  let paths = fx.backend.paths();
  fx.backend.start();
  be.save_recovery_session(&snapshot(be)).unwrap();
  be.confirm_window_close().unwrap();
  assert_eq!(fx.take_calls(), ["quit"]);
  be.save_recovery_session(&snapshot(be)).unwrap();
  fx.backend.shutdown();
  fx.backend.shutdown();
  assert!(!paths.recovery_file.exists());
  assert!(!paths.library_lock.exists());
  assert_eq!(be.list_backups().unwrap().len(), 1);
}

#[test]
fn appsession_unconfirmed_exit_keeps_recovery() {
  let fx = Fixture::new();
  let be: &dyn Backend = &*fx.backend;
  let paths = fx.backend.paths();
  fx.backend.start();
  be.save_recovery_session(&snapshot(be)).unwrap();
  fx.backend.shutdown();
  assert!(paths.recovery_file.exists());
  assert!(!paths.library_lock.exists());
  assert!(be.list_backups().unwrap().is_empty());
}
