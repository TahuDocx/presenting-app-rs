#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use presenting_core::library_types::{BackupArchiveInfo, CreateBackupOptions};
use presenting_core::service::ServicePlaylist;
use presenting_ui::state::control::{BackupModalMode, ControlState};
use presenting_ui::state::toasts::ToastTone;
use serde_json::{Value, json};
use support::FakeBackend;

fn b(file: &str, include_media: bool, entry_count: u32) -> Value {
  json!({
    "fileName": file,
    "filePath": format!("C:/B/{file}"),
    "sizeBytes": 1234,
    "createdAt": "2026-12-20T10:00:00.000Z",
    "includeMedia": include_media,
    "entryCount": entry_count
  })
}

fn new_ctl() -> ControlState {
  let mut ctl = ControlState::new();
  ctl.status_message = "S0".to_string();
  ctl
}

#[test]
fn control_backup_open_close() {
  let be = FakeBackend::new();
  be.ok(
    "listBackups",
    json!([b("a.zip", false, 12), b("b.zip", true, 30)]),
  );

  let mut ctl = new_ctl();
  ctl.open_backup_modal(&be, BackupModalMode::Restore);

  assert_eq!(ctl.backup_modal_mode, Some(BackupModalMode::Restore));
  let names: Vec<&str> = ctl.backups.iter().map(|x| x.file_name.as_str()).collect();
  assert_eq!(names, vec!["a.zip", "b.zip"]);
  assert_eq!(be.call_names(), vec!["listBackups"]);
  assert_eq!(ctl.status_message, "S0");

  ctl.close_backup_modal();
  assert_eq!(ctl.backup_modal_mode, None);
  assert_eq!(ctl.backups.len(), 2);
}

#[test]
fn control_backup_load_fail() {
  let be = FakeBackend::new();
  be.fail("listBackups", "IO_ERROR", "no dir");
  be.ok("logError", json!(null));

  let mut ctl = new_ctl();
  ctl.backups = vec![
    serde_json::from_value::<BackupArchiveInfo>(b("a.zip", false, 1)).unwrap(),
    serde_json::from_value::<BackupArchiveInfo>(b("b.zip", true, 2)).unwrap(),
  ];

  ctl.load_backups(&be);

  assert_eq!(ctl.backups.len(), 2);
  assert_eq!(ctl.toasts.toasts.len(), 1);
  assert_eq!(ctl.toasts.toasts[0].tone, ToastTone::Error);
  assert_eq!(ctl.toasts.toasts[0].title, "no dir");
  assert_eq!(ctl.toasts.toasts[0].detail.as_deref(), Some("[IO_ERROR]"));
  assert_eq!(be.call_names(), vec!["listBackups", "logError"]);
}

#[test]
fn control_backup_create() {
  let be = FakeBackend::new();
  be.ok("listBackups", json!([b("c.zip", false, 12)]));
  be.ok("createBackup", b("new.zip", true, 47));

  let mut ctl = new_ctl();
  let opts = CreateBackupOptions {
    include_media: Some(true),
    destination_path: Some("D:/x.zip".to_string()),
  };
  let info = ctl.create_backup(&be, Some(&opts)).unwrap();

  assert_eq!(info.file_name, "new.zip");
  assert_eq!(info.entry_count, 47);
  assert_eq!(ctl.status_message, "Backup created: new.zip");
  let names: Vec<&str> = ctl.backups.iter().map(|x| x.file_name.as_str()).collect();
  assert_eq!(names, vec!["c.zip"]);
  assert_eq!(ctl.toasts.toasts.len(), 1);
  assert_eq!(ctl.toasts.toasts[0].tone, ToastTone::Success);
  assert_eq!(ctl.toasts.toasts[0].title, "Backup created");
  assert_eq!(
    ctl.toasts.toasts[0].detail.as_deref(),
    Some("new.zip (47 files)")
  );
  assert_eq!(be.call_names(), vec!["createBackup", "listBackups"]);
  assert_eq!(
    be.calls_to("createBackup"),
    vec![json!([{"includeMedia": true, "destinationPath": "D:/x.zip"}])]
  );

  let info_none = ctl.create_backup(&be, None).unwrap();
  assert_eq!(info_none.file_name, "new.zip");
  assert_eq!(
    be.calls_to("createBackup"),
    vec![
      json!([{"includeMedia": true, "destinationPath": "D:/x.zip"}]),
      json!([null]),
    ]
  );
}

#[test]
fn control_backup_create_fail() {
  let be = FakeBackend::new();
  be.fail("createBackup", "IO_ERROR", "disk full");
  be.ok("logError", json!(null));

  let mut ctl = new_ctl();
  let res = ctl.create_backup(&be, None);

  assert_eq!(res, None);
  assert_eq!(ctl.status_message, "S0");
  assert_eq!(ctl.toasts.toasts.len(), 1);
  assert_eq!(ctl.toasts.toasts[0].tone, ToastTone::Error);
  assert_eq!(ctl.toasts.toasts[0].title, "disk full");
  assert_eq!(ctl.toasts.toasts[0].detail.as_deref(), Some("[IO_ERROR]"));
  assert_eq!(be.call_names(), vec!["createBackup", "logError"]);
}

#[test]
fn control_backup_flush_first() {
  let pl_json = json!({
    "schemaVersion": 1,
    "id": "pl1",
    "name": "Sunday",
    "createdAt": "2026-12-01T00:00:00.000Z",
    "updatedAt": "2026-12-01T00:00:00.000Z",
    "items": []
  });
  let pl: ServicePlaylist = serde_json::from_value(pl_json.clone()).unwrap();
  let mut saved_pl_json = pl_json;
  saved_pl_json["updatedAt"] = json!("2026-12-20T10:00:00.000Z");

  let be = FakeBackend::new();
  be.ok("savePlaylist", saved_pl_json.clone());
  be.ok("listBackups", json!([]));
  be.ok("createBackup", b("z.zip", false, 3));

  let mut ctl = new_ctl();
  ctl.playlist_runtime.pending_save = Some(pl.clone());
  ctl.active_playlist = Some(pl.clone());
  let _ = ctl.create_backup(&be, None);
  assert_eq!(
    be.call_names(),
    vec!["savePlaylist", "createBackup", "listBackups"]
  );

  let be2 = FakeBackend::new();
  be2.ok("savePlaylist", saved_pl_json);
  be2.ok("listBackups", json!([]));
  let mut ctl2 = new_ctl();
  ctl2.playlist_runtime.pending_save = Some(pl.clone());
  ctl2.active_playlist = Some(pl);
  ctl2.open_backup_modal(&be2, BackupModalMode::Backup);
  assert_eq!(be2.call_names(), vec!["savePlaylist", "listBackups"]);
}
