//! Backup and Restore dialog: tabs, backup with and without media, Save As, restore after a question, and the
//! work on another thread. Every click goes through the window.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use i_slint_backend_testing::ElementHandle;
use presenting_ui::bind::Studio;
use presenting_ui::state::control::{BackupWork, DangerAction};
use presenting_ui::{BackupBridge, ControlWindow};
use serde_json::{Value, json};
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, LogicalSize, Model};
use support::FakeBackend;

const DAILY: &str = "backup-20261228-101500.zip";
const FULL: &str = "manual-backup-with-media-20261227-080000.zip";

fn archive(name: &str, size: u64, at: &str, has_media: bool, files: u32) -> Value {
  json!({
    "fileName": name, "filePath": format!("C:/B/{name}"), "sizeBytes": size, "createdAt": at,
    "includeMedia": has_media, "entryCount": files
  })
}

struct Bench {
  backend: Arc<FakeBackend>,
  window: ControlWindow,
  studio: Rc<Studio>,
}

fn bench() -> Bench {
  i_slint_backend_testing::init_no_event_loop();
  let backend = Arc::new(FakeBackend::new());
  backend.ok(
    "listBackups",
    json!([
      archive(DAILY, 2560, "2026-12-28T03:15:00.000Z", false, 12),
      archive(FULL, 5_452_595, "2026-12-27T18:00:00.000Z", true, 30)
    ]),
  );
  let window = ControlWindow::new().unwrap();
  window.window().set_size(LogicalSize::new(1440.0, 900.0));
  let studio = Studio::new(&window, backend.clone());
  studio.dispatch(|state, _| state.utc_offset_minutes = 420);
  Bench {
    backend,
    window,
    studio,
  }
}

/// The dialog, opened by its menu entry, with the list loaded.
fn open(menu_id: &str) -> Bench {
  let bench = bench();
  bench.window.invoke_menubar_command(menu_id.into());
  bench.wait("the list", |b| b.bridge().get_rows().row_count() == 2);
  bench
}

impl Bench {
  fn bridge(&self) -> BackupBridge<'_> {
    self.window.global::<BackupBridge>()
  }

  /// Let the other thread end; the window looks for results at every tick.
  fn wait(&self, what: &str, is_done: impl Fn(&Self) -> bool) {
    let start = Instant::now();
    while !is_done(self) {
      assert!(start.elapsed() < Duration::from_secs(10), "no {what}");
      std::thread::sleep(Duration::from_millis(5));
      self.studio.tick();
    }
    settle();
  }

  fn has(&self, label: &str) -> bool {
    ElementHandle::find_by_accessible_label(&self.window, label).count() > 0
  }

  /// Click the last element with this label: the dialog lies above the window's own controls.
  fn click(&self, label: &str) {
    let found = ElementHandle::find_by_accessible_label(&self.window, label).last();
    let element = found.expect(label);
    let (at, size) = (element.absolute_position(), element.size());
    let position = LogicalPosition::new(at.x + size.width / 2.0, at.y + size.height / 2.0);
    let button = PointerEventButton::Left;
    let events = self.window.window();
    events.dispatch_event(WindowEvent::PointerMoved { position });
    events.dispatch_event(WindowEvent::PointerPressed { position, button });
    events.dispatch_event(WindowEvent::PointerReleased { position, button });
    settle();
  }

  fn is_idle(&self) -> bool {
    self.studio.state().backup_busy.is_none()
  }
}

fn settle() {
  i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(20));
}

#[test]
fn backup_dialog_shows_both_tabs() {
  let bench = open("file-backup-now");
  let bridge = bench.bridge();
  assert!(bridge.get_open() && bridge.get_tab() == 0);
  assert!(bench.has("Backup Library"));
  assert_eq!(
    bridge.get_latest(),
    format!("Latest backup: {DAILY} (2.5 KB)")
  );
  assert!(bench.window.get_dialog_open(), "no shortcut runs behind it");

  bench.click("Restore Backup");
  assert_eq!(bridge.get_tab(), 1);
  assert!(bench.has("Restore Library Backup"));
  let rows: Vec<_> = bridge.get_rows().iter().collect();
  assert_eq!(rows[0].name, DAILY);
  // 03:15 UTC is 10:15 at UTC+7; 18:00 UTC is already the next day.
  assert_eq!(rows[0].detail, "28 Dec 2026, 10:15 · 2.5 KB · 12 files");
  assert_eq!(rows[1].detail, "28 Dec 2026, 01:00 · 5.2 MB · 30 files");
  assert!(!rows[0].has_media && rows[1].has_media);

  bench.click("Close");
  assert!(!bridge.get_open());
  assert!(!bench.window.get_dialog_open());

  bench
    .window
    .invoke_menubar_command("file-restore-backup".into());
  settle();
  assert_eq!(bridge.get_tab(), 1);
  let text = Key::Escape.into();
  let window = bench.window.window();
  window.dispatch_event(WindowEvent::KeyPressed { text });
  settle();
  assert!(!bridge.get_open());
}

#[test]
fn backup_dialog_creates_a_backup_on_another_thread() {
  let bench = open("file-backup-now");
  bench.backend.ok(
    "createBackup",
    archive("new.zip", 10, "2026-12-28T04:00:00.000Z", true, 47),
  );
  bench.click("Include media files (images, videos, audio)");
  bench.click("Backup Now");
  assert_eq!(bench.studio.state().backup_busy, Some(BackupWork::Create));
  assert!(bench.has("Creating…"));
  bench.click("Creating…"); // disabled: no second backup
  bench.wait("end of the backup", Bench::is_idle);
  assert_eq!(
    bench.backend.calls_to("createBackup"),
    [json!([{"includeMedia": true}])]
  );
  assert_eq!(
    bench.studio.state().status_message,
    "Backup created: new.zip"
  );
  assert_eq!(
    bench.studio.state().toasts.toasts[0].title,
    "Backup created"
  );
  assert!(bench.bridge().get_open(), "the dialog stays");
}

#[test]
fn backup_dialog_saves_nothing_without_a_place() {
  let bench = open("file-backup-now");
  bench.backend.ok("pickBackupSavePath", json!(null));
  bench.click("Save As…");
  assert!(bench.is_idle() && bench.backend.calls_to("createBackup").is_empty());
}

#[test]
fn backup_dialog_shows_a_failed_backup() {
  let bench = open("file-backup-now");
  bench.backend.ok("pickBackupSavePath", json!("D:/x.zip"));
  bench.backend.fail("createBackup", "IO_ERROR", "disk full");
  bench.backend.ok("logError", json!(null));
  bench.click("Save As…");
  bench.wait("end of the backup", Bench::is_idle);
  assert_eq!(
    bench.backend.calls_to("createBackup"),
    [json!([{"includeMedia": false, "destinationPath": "D:/x.zip"}])]
  );
  let state = bench.studio.state();
  assert_eq!(state.toasts.toasts[0].title, "disk full");
}

#[test]
fn backup_dialog_restores_only_after_the_question() {
  let bench = open("file-restore-backup");
  let restore = json!({"restoredFiles": 42, "sourcePath": "C:/B/x.zip", "includeMedia": false});
  bench.backend.ok("restoreBackup", restore);
  bench.click("Restore"); // the last row's button
  let asked = bench.studio.state().pending_confirm.clone().unwrap();
  assert_eq!(asked.title, "Restore Library Backup");
  assert_eq!(
    asked.description,
    format!("Do you really want to restore \"{FULL}\" into your active library?")
  );
  assert!(asked.always_prompt);
  bench.window.invoke_danger_cancelled();
  settle();
  assert!(bench.backend.calls_to("restoreBackup").is_empty());
  assert!(bench.bridge().get_open());

  bench.click("Restore");
  bench.window.invoke_danger_confirmed();
  assert_eq!(bench.studio.state().backup_busy, Some(BackupWork::Restore));
  // The app stays open until the files are written.
  bench
    .studio
    .dispatch(|state, _| state.request_app_close_prompt());
  assert!(bench.studio.state().pending_confirm.is_none());
  let toast = bench.studio.state().toasts.toasts[0].title.clone();
  assert_eq!(toast, "A backup is being restored");
  bench.wait("end of the restore", Bench::is_idle);
  assert_eq!(
    bench.backend.calls_to("restoreBackup"),
    [json!([format!("C:/B/{FULL}")])]
  );
  assert!(!bench.bridge().get_open());
  let message = bench.studio.state().status_message.clone();
  assert_eq!(message, "Restored backup (42 files)");
}

#[test]
fn backup_dialog_browses_for_an_archive() {
  let bench = open("file-restore-backup");
  bench
    .backend
    .ok("pickBackupRestoreFile", json!(r"D:\old\library.zip"));
  bench.click("Browse .zip…");
  let asked = bench.studio.state().pending_confirm.clone().unwrap();
  assert!(asked.description.contains("\"library.zip\""), "{asked:?}");
  assert_eq!(
    asked.action,
    DangerAction::RestoreBackup {
      zip_path: r"D:\old\library.zip".to_string()
    }
  );
}

#[test]
fn backup_dialog_restores_nothing_into_a_read_only_library() {
  let bench = open("file-restore-backup");
  bench
    .studio
    .dispatch(|state, _| state.library_lock.read_only = true);
  settle();
  assert!(
    bench
      .has("Library is currently read-only. Override the library lock before restoring a backup.")
  );
  bench.click("Restore");
  bench.click("Browse .zip…");
  assert!(bench.studio.state().pending_confirm.is_none());
  assert!(bench.backend.calls_to("pickBackupRestoreFile").is_empty());
}

#[test]
fn backup_dialog_without_backups_says_so() {
  let bench = bench();
  let bridge = bench.bridge();
  bench.studio.dispatch(|state, _| {
    state.backup_modal_mode = Some(presenting_ui::state::control::BackupModalMode::Restore);
  });
  settle();
  assert!(bridge.get_open() && bridge.get_latest() == "");
  assert!(bench.has("No backups in backups folder"));
}
