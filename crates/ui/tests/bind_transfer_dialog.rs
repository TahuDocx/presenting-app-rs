//! Transfer Library & Single Service Bundle dialog + File menu wiring tests (M33.4).
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use i_slint_backend_testing::ElementHandle;
use presenting_core::service::ServicePlaylist;
use presenting_ui::bind::Studio;
use presenting_ui::state::control::DangerAction;
use presenting_ui::{ControlWindow, TransferBridge};
use serde_json::{Value, json};
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, LogicalSize, Model};
use support::FakeBackend;

struct Bench {
  backend: Arc<FakeBackend>,
  window: ControlWindow,
  studio: Rc<Studio>,
}

fn bench() -> Bench {
  i_slint_backend_testing::init_no_event_loop();
  let backend = Arc::new(FakeBackend::new());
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

fn settle() {
  i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(20));
}

impl Bench {
  fn bridge(&self) -> TransferBridge<'_> {
    self.window.global::<TransferBridge>()
  }

  fn wait(&self, what: &str, is_done: impl Fn(&Self) -> bool) {
    let start = Instant::now();
    while !is_done(self) {
      assert!(
        start.elapsed() < Duration::from_secs(10),
        "timed out waiting for {what}"
      );
      std::thread::sleep(Duration::from_millis(5));
      self.studio.tick();
    }
    settle();
  }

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
    self.studio.state().transfer_busy.is_none()
  }
}

fn sample_inspect(kind: &str, can_replace: bool, song_conflicts: u32) -> Value {
  json!({
    "sourcePath": "D:/transfer.zip",
    "fileName": "transfer.zip",
    "sizeBytes": 2048,
    "manifest": {
      "schemaVersion": 1,
      "kind": kind,
      "exportedAt": "2026-12-29T10:00:00.000Z",
      "appVersion": "0.1.0",
      "sourcePlatform": "win32",
      "playlistId": if can_replace { Value::Null } else { json!("sunday-123456") },
      "playlistName": if can_replace { Value::Null } else { json!("Sunday Morning") },
      "includeCustomBibles": false,
      "counts": {
        "songs": 3, "presentations": 1, "playlists": 1, "templates": 2,
        "stageLayouts": 1, "confidenceLayouts": 0, "mediaFiles": 4, "customBibles": 0
      }
    },
    "conflicts": {
      "songs": song_conflicts, "presentations": 0, "playlists": 0, "templates": 0,
      "stageLayouts": 0, "confidenceLayouts": 0, "mediaFiles": 0, "customBibles": 0,
      "total": song_conflicts
    },
    "canReplaceLibrary": can_replace
  })
}

#[test]
fn transfer_dialog_exports_full_library_with_custom_bibles_option() {
  let bench = bench();
  bench
    .backend
    .ok("pickTransferExportPath", json!("D:/full-library.zip"));
  bench.backend.ok(
    "exportLibraryTransfer",
    json!({
      "kind": "fullLibrary",
      "fileName": "full-library.zip",
      "filePath": "D:/full-library.zip",
      "sizeBytes": 4096,
      "entryCount": 14,
      "counts": {
        "songs": 2, "presentations": 1, "playlists": 1, "templates": 2,
        "stageLayouts": 1, "confidenceLayouts": 0, "mediaFiles": 3, "customBibles": 1
      },
      "missingMediaCount": 0
    }),
  );

  bench
    .window
    .invoke_menubar_command("file-transfer-library".into());
  settle();
  assert!(bench.bridge().get_open());
  assert_eq!(bench.bridge().get_tab(), 0);
  assert!(bench.window.get_dialog_open());

  bench.click("Include user-imported custom Bibles (bibles/*.sqlite)");
  bench.click("Export Transfer…");
  bench.wait("export completion", Bench::is_idle);

  assert_eq!(
    bench.backend.calls_to("exportLibraryTransfer"),
    [json!([{
      "destinationPath": "D:/full-library.zip",
      "includeCustomBibles": true
    }])]
  );
  assert_eq!(
    bench.studio.state().toasts.toasts[0].title,
    "Library transfer exported"
  );
}

#[test]
fn transfer_menu_exports_active_service_bundle_and_disables_without_plan() {
  let bench = bench();
  let file_menu = bench.window.get_menubar_menus().row_data(0).unwrap();
  let export_row = file_menu
    .items
    .iter()
    .find(|item| item.id == "file-export-service-bundle")
    .unwrap();
  assert!(export_row.disabled, "disabled when no playlist is active");

  bench.studio.dispatch(|state, _| {
    state.active_playlist = Some(ServicePlaylist {
      schema_version: 1,
      id: "easter-a1b2c3".to_string(),
      name: "Easter".to_string(),
      created_at: "2026-12-29T00:00:00.000Z".to_string(),
      updated_at: "2026-12-29T00:00:00.000Z".to_string(),
      items: vec![],
    });
  });
  let file_menu = bench.window.get_menubar_menus().row_data(0).unwrap();
  let export_row = file_menu
    .items
    .iter()
    .find(|item| item.id == "file-export-service-bundle")
    .unwrap();
  assert!(!export_row.disabled, "enabled when a playlist is active");

  bench
    .backend
    .ok("pickTransferExportPath", json!("D:/easter.zip"));
  bench.backend.ok(
    "exportServiceBundle",
    json!({
      "kind": "serviceBundle",
      "fileName": "easter.zip",
      "filePath": "D:/easter.zip",
      "sizeBytes": 1024,
      "entryCount": 5,
      "counts": {
        "songs": 1, "presentations": 0, "playlists": 1, "templates": 1,
        "stageLayouts": 1, "confidenceLayouts": 0, "mediaFiles": 0, "customBibles": 0
      },
      "missingMediaCount": 0
    }),
  );

  bench
    .window
    .invoke_menubar_command("file-export-service-bundle".into());
  bench.wait("bundle export", Bench::is_idle);

  assert_eq!(
    bench.backend.calls_to("exportServiceBundle"),
    [json!([{
      "playlistId": "easter-a1b2c3",
      "destinationPath": "D:/easter.zip"
    }])]
  );
  assert_eq!(
    bench.studio.state().toasts.toasts[0].title,
    "Service bundle exported"
  );
}

#[test]
fn transfer_import_shows_dry_run_preview_and_prompts_on_replace_library() {
  let bench = bench();
  bench
    .backend
    .ok("pickTransferImportFile", json!("D:/transfer.zip"));
  bench.backend.ok(
    "inspectTransferArchive",
    sample_inspect("fullLibrary", true, 2),
  );
  bench.backend.ok(
    "importTransferArchive",
    json!({
      "kind": "fullLibrary",
      "sourcePath": "D:/transfer.zip",
      "conflictPolicy": "replaceLibrary",
      "importedFiles": 12,
      "skippedConflicts": 0,
      "overwrittenConflicts": 0,
      "remappedMediaRefs": 3
    }),
  );

  bench
    .window
    .invoke_menubar_command("file-import-service-bundle".into());
  bench.wait("inspect completion", |b| {
    b.is_idle() && b.bridge().get_has_preview()
  });

  assert!(bench.bridge().get_open());
  assert_eq!(bench.bridge().get_tab(), 1);
  assert!(bench.bridge().get_has_conflicts());
  assert!(bench.bridge().get_can_replace_library());
  assert!(
    bench
      .bridge()
      .get_conflict_text()
      .contains("2 existing item(s)")
  );

  // Selecting Replace Library prompts danger confirmation before running import!
  bench.bridge().invoke_policy_selected(2);
  settle();
  bench.click("Import Archive");
  let pending = bench.studio.state().pending_confirm.clone().unwrap();
  assert_eq!(pending.title, "Replace Active Library");
  assert!(matches!(
    pending.action,
    DangerAction::ImportTransfer { .. }
  ));
  assert!(bench.backend.calls_to("importTransferArchive").is_empty());

  bench.window.invoke_danger_confirmed();
  bench.wait("import completion", Bench::is_idle);
  assert_eq!(bench.backend.calls_to("importTransferArchive").len(), 1);
  assert!(!bench.bridge().get_open());
}
