//! `AppBackend` app info, window calls, backups, recovery, start and shutdown.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use presenting_app::backend::BackendEvent;
use presenting_core::ports::Backend;
use presenting_core::recovery::RecoverySessionSnapshot;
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
  be.set_stage_display(Some("3")).unwrap();
  let machine = be.set_confidence_display(Some("4")).unwrap();
  assert_eq!(machine.stage_monitor.as_deref(), Some("3"));
  assert_eq!(machine.confidence_monitor.as_deref(), Some("4"));
  assert_eq!(
    be.set_output_display(Some("")).unwrap().output_monitor,
    None
  );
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
