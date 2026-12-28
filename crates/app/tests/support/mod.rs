//! Real backend over a temporary library, with a fake desktop shell.
#![allow(dead_code, clippy::unwrap_used, clippy::expect_used)]

use std::net::Ipv4Addr;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use presenting_app::backend::{AppBackend, BackendEvent, BackendOptions, DesktopShell, FileFilter};
use presenting_core::error::{AppErrorCode, AppResult};
use presenting_core::workspace::WindowKind;

/// Shell that records every call and answers dialogs with `answer`.
#[derive(Default)]
pub struct FakeShell {
  pub calls: Mutex<Vec<String>>,
  pub answer: Mutex<Option<PathBuf>>,
  pub toggles: AtomicUsize,
}

impl FakeShell {
  fn note(&self, call: String) -> Option<PathBuf> {
    self.calls.lock().unwrap().push(call);
    self.answer.lock().unwrap().clone()
  }
}

fn filter_text(filters: &[FileFilter<'_>]) -> String {
  let parts: Vec<String> = filters
    .iter()
    .map(|(name, exts)| format!("{name}={}", exts.join(",")))
    .collect();
  parts.join(";")
}

impl DesktopShell for FakeShell {
  fn pick_folder(&self, title: &str, start: Option<&Path>) -> Option<PathBuf> {
    self.note(format!("pick_folder {title} {start:?}"))
  }
  fn pick_files(
    &self,
    title: &str,
    start: Option<&Path>,
    filters: &[FileFilter<'_>],
    multiple: bool,
  ) -> Vec<PathBuf> {
    let start = start.map(|p| p.file_name().unwrap().to_string_lossy().into_owned());
    let call = format!(
      "pick_files {title} {start:?} {} {multiple}",
      filter_text(filters)
    );
    self.note(call).into_iter().collect()
  }
  fn pick_save_path(
    &self,
    title: &str,
    start: &Path,
    filters: &[FileFilter<'_>],
  ) -> Option<PathBuf> {
    let name = start.file_name().unwrap().to_string_lossy();
    self.note(format!(
      "pick_save_path {title} {name} {}",
      filter_text(filters)
    ))
  }
  fn reveal(&self, path: &Path) {
    let name = path.file_name().unwrap().to_string_lossy();
    self.note(format!("reveal {name}"));
  }
  fn minimize(&self) {
    self.note("minimize".to_string());
  }
  fn toggle_maximized(&self) {
    self.note("toggle_maximized".to_string());
  }
  fn quit(&self) {
    self.note("quit".to_string());
  }
  /// Opens at the first call, closes at the second, and so on.
  fn toggle_window(&self, kind: WindowKind, monitor: Option<&str>) -> AppResult<bool> {
    self.note(format!("toggle_window {kind:?} {monitor:?}"));
    let calls = self.toggles.fetch_add(1, Ordering::Relaxed);
    Ok(calls.is_multiple_of(2))
  }
  fn place_window(&self, kind: WindowKind, monitor: Option<&str>) {
    self.note(format!("place_window {kind:?} {monitor:?}"));
  }
}

/// Backend, its fake shell, the events it sent, and the folder that holds its files.
pub struct Fixture {
  pub backend: Arc<AppBackend>,
  pub shell: Arc<FakeShell>,
  pub events: Arc<Mutex<Vec<BackendEvent>>>,
  pub dir: tempfile::TempDir,
}

impl Fixture {
  /// Backend over a new empty folder.
  pub fn new() -> Self {
    Self::over(tempfile::tempdir().unwrap())
  }

  /// Backend over a folder whose library another computer has locked.
  pub fn locked() -> Self {
    let dir = tempfile::tempdir().unwrap();
    write_foreign_lock(dir.path());
    Self::over(dir)
  }

  /// Backend over a prepared folder.
  pub fn over(dir: tempfile::TempDir) -> Self {
    let shell = Arc::new(FakeShell::default());
    let events = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&events);
    let backend = AppBackend::open(BackendOptions {
      app_data_dir: dir.path().to_path_buf(),
      bibles_dir: dir.path().join("no-bibles"),
      remote_static_dir: dir.path().join("no-remote"),
      remote_listen_on: Ipv4Addr::LOCALHOST,
      shell: Arc::clone(&shell) as Arc<dyn DesktopShell>,
      on_event: Arc::new(move |event| sink.lock().unwrap().push(event)),
    })
    .unwrap();
    Self {
      backend: Arc::new(backend),
      shell,
      events,
      dir,
    }
  }

  /// Shell calls so far, then forget them.
  pub fn take_calls(&self) -> Vec<String> {
    std::mem::take(&mut *self.shell.calls.lock().unwrap())
  }

  /// Events so far, then forget them.
  pub fn take_events(&self) -> Vec<BackendEvent> {
    std::mem::take(&mut *self.events.lock().unwrap())
  }
}

/// Write a fresh `library.lock` of another computer into `library_dir`.
pub fn write_foreign_lock(library_dir: &Path) {
  let lock = r#"{"pid":7,"host":"other-pc","user":"ana","startedAt":"2099-01-01T00:00:00.000Z","heartbeatAt":"2099-01-01T00:00:00.000Z"}"#;
  std::fs::write(library_dir.join("library.lock"), lock).unwrap();
}

/// Assert that a write was refused because the library is locked.
#[track_caller]
pub fn assert_locked<T: std::fmt::Debug>(result: AppResult<T>) {
  assert_eq!(result.unwrap_err().code, AppErrorCode::LibraryLocked);
}
