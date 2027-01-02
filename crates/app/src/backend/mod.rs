//! app::backend -- `AppBackend`: implements every `core::ports` trait with the real services.
//! Layer: app  Rank: 4 (services, infra, remote-server, core)
//! Invariant: the state lock is never held during a service call, an event or a remote server call.

mod content;
pub mod desktop;
mod documents;
mod library;
mod media;
mod remote;
mod session;
mod settings;

use std::collections::HashMap;
use std::net::Ipv4Addr;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use presenting_core::displays::{CloseGuard, DisplayInfo};
use presenting_core::error::{AppError, AppErrorCode, AppResult};
use presenting_core::library_change::LibraryChange;
use presenting_core::lock::{DEFAULT_LOCK_STALE_MS, LibraryLockStatus};
use presenting_core::media::MediaTranscodeProgress;
use presenting_core::ports::not_wired;
use presenting_core::recovery::RecoverySessionSnapshot;
use presenting_core::remote_model::{RemoteCommand, RemoteServerStatus};
use presenting_core::settings::{self as core_settings, LibrarySettings, MachineSettings};
use presenting_core::types::{
  BackgroundPriority, InitialOutputMode, OutputState, create_initial_output_state,
  resolve_empty_background, resolve_logo_media,
};
use presenting_core::workspace::{WindowKind, WindowsOpenPatch, WindowsOpenState};
use presenting_infra::config::{load_library_settings, load_machine_settings};
use presenting_infra::lock::{LockOptions, acquire_library_lock, current_host, current_user};
use presenting_infra::paths::{DataPaths, resolve_data_paths};
use presenting_services::bible::ensure_bundled_bibles;
use presenting_services::recovery::read_recovery_session;

/// Something the UI must hear about without asking (React `on*` bridge listeners).
#[derive(Debug, Clone, PartialEq)]
pub enum BackendEvent {
  /// `library:lockChanged`.
  LockChanged(LibraryLockStatus),
  /// `library:changed`: files edited outside the app.
  LibraryChanged(LibraryChange),
  /// `media:transcodeProgress`.
  TranscodeProgress(MediaTranscodeProgress),
  /// Percentage of the Bible import that runs now.
  BibleImportProgress(u8),
  /// `remote:command`.
  RemoteCommand(RemoteCommand),
  /// `remote:status`.
  RemoteStatus(RemoteServerStatus),
  /// `windows:state`: a display window was closed by the system.
  WindowsChanged(WindowsOpenPatch),
  /// `window:closeRequested`: ask the user before closing.
  CloseRequested,
}

/// Receives events on any thread. It must only queue them for the UI thread: calling the backend
/// from inside it can deadlock.
pub type EventSink = Arc<dyn Fn(BackendEvent) + Send + Sync>;

/// One entry of a file dialog's type list: name and extensions.
pub type FileFilter<'a> = (&'a str, &'a [&'a str]);

/// Native desktop calls (Electron `dialog`, `shell`, `BrowserWindow`); tests use a fake.
pub trait DesktopShell: Send + Sync {
  /// Folder dialog; `None` when cancelled.
  fn pick_folder(&self, _title: &str, _start: Option<&Path>) -> Option<PathBuf> {
    None
  }
  /// Open dialog for one or more files; empty when cancelled.
  fn pick_files(
    &self,
    _title: &str,
    _start: Option<&Path>,
    _filters: &[FileFilter<'_>],
    _multiple: bool,
  ) -> Vec<PathBuf> {
    Vec::new()
  }
  /// Save dialog; `None` when cancelled.
  fn pick_save_path(
    &self,
    _title: &str,
    _start: &Path,
    _filters: &[FileFilter<'_>],
  ) -> Option<PathBuf> {
    None
  }
  /// Show a file in the file manager.
  fn reveal(&self, _path: &Path) {}
  /// Minimize the control window.
  fn minimize(&self) {}
  /// Maximize or restore the control window.
  fn toggle_maximized(&self) {}
  /// Close the control window and end the app.
  fn quit(&self) {}
  /// Open the display window `kind` when it is closed, close it when it is open; true when it is open
  /// now. `monitor` is the display the user chose for it.
  ///
  /// # Errors
  /// Returns `Internal` when the window cannot be created.
  fn toggle_window(&self, _kind: WindowKind, _monitor: Option<&str>) -> AppResult<bool> {
    not_wired("toggleWindow")
  }
  /// Put the display window `kind` on its display again, when it is open.
  fn place_window(&self, _kind: WindowKind, _monitor: Option<&str>) {}
  /// Connected displays.
  ///
  /// # Errors
  /// Returns `Internal` when the shell cannot list displays.
  fn list_displays(&self) -> AppResult<Vec<DisplayInfo>> {
    not_wired("listDisplays")
  }
}

/// What the backend needs at startup.
pub struct BackendOptions {
  /// Resolved appData root.
  pub app_data_dir: PathBuf,
  /// Folder with the bundled Bible databases; may be missing.
  pub bibles_dir: PathBuf,
  /// Folder with the built phone bundle; may be missing.
  pub remote_static_dir: PathBuf,
  /// Address of the phone remote: `UNSPECIFIED` in the app, `LOCALHOST` in tests.
  pub remote_listen_on: Ipv4Addr,
  /// Native desktop calls.
  pub shell: Arc<dyn DesktopShell>,
  /// Event receiver.
  pub on_event: EventSink,
}

/// Mutable app state (React `AppState` in `infra/state.ts`, plus the recovery latch).
struct State {
  paths: DataPaths,
  machine: MachineSettings,
  library: LibrarySettings,
  output: OutputState,
  windows: WindowsOpenState,
  lock: LibraryLockStatus,
  recovery: Option<RecoverySessionSnapshot>,
  close_guard: CloseGuard,
  transcodes: HashMap<String, Arc<AtomicBool>>,
}

/// Part of the backend that server and watcher threads also use.
struct Core {
  state: Mutex<State>,
  on_event: EventSink,
}

impl Core {
  /// Lock the state; keep the guard for field reads and writes only.
  fn state(&self) -> MutexGuard<'_, State> {
    self.state.lock().unwrap_or_else(PoisonError::into_inner)
  }

  /// Copy of the current paths.
  fn paths(&self) -> DataPaths {
    self.state().paths.clone()
  }

  /// Send an event; never call while a `state` guard lives.
  fn emit(&self, event: BackendEvent) {
    (self.on_event)(event);
  }
}

/// The real backend behind `core::ports`.
pub struct AppBackend {
  core: Arc<Core>,
  shell: Arc<dyn DesktopShell>,
  bibles_dir: PathBuf,
  remote: Mutex<presenting_remote_server::server::RemoteServer>,
  watcher: Mutex<Option<presenting_infra::watcher::LibraryWatcher>>,
  heartbeat: Mutex<Option<std::sync::mpsc::Sender<()>>>,
}

/// Unix milliseconds now.
fn now_ms() -> i64 {
  SystemTime::now()
    .duration_since(UNIX_EPOCH)
    .map_or(0, |elapsed| {
      i64::try_from(elapsed.as_millis()).unwrap_or(i64::MAX)
    })
}

/// This process id as `library.lock` stores it.
fn own_pid() -> i64 {
  i64::from(std::process::id())
}

/// Whether a process on this machine is running (React `process.kill(pid, 0)`).
fn is_pid_alive(pid: i64) -> bool {
  #[cfg(windows)]
  let output = {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    std::process::Command::new("tasklist")
      .args(["/FI", &format!("PID eq {pid}"), "/NH", "/FO", "CSV"])
      .creation_flags(CREATE_NO_WINDOW)
      .output()
  };
  #[cfg(not(windows))]
  let output = std::process::Command::new("ps")
    .args(["-o", "pid=", "-p", &pid.to_string()])
    .output();
  // A failed check counts as alive: the library then opens read-only instead of being shared.
  output.map_or(true, |out| {
    String::from_utf8_lossy(&out.stdout)
      .split(|c: char| !c.is_ascii_digit())
      .any(|word| word == pid.to_string())
  })
}

/// Take `library.lock` for this process.
fn acquire_lock(lock_path: &Path, force_override: bool) -> AppResult<LibraryLockStatus> {
  acquire_library_lock(
    lock_path,
    &LockOptions {
      pid: own_pid(),
      host: &current_host(),
      user: &current_user(),
      now_ms: now_ms(),
      stale_ms: DEFAULT_LOCK_STALE_MS,
      force_override,
      is_pid_alive: &is_pid_alive,
    },
  )
}

/// Copy missing bundled Bibles; a failure is only logged, as in React.
fn provision_bibles(paths: &DataPaths, bibles_dir: &Path) {
  if let Err(err) = ensure_bundled_bibles(paths, bibles_dir) {
    tracing::warn!(code = ?err.code, message = %err.message, "Failed to provision bundled Bibles");
  }
}

/// `settings` priority as the output state's type.
fn output_priority(value: core_settings::BackgroundPriority) -> BackgroundPriority {
  match value {
    core_settings::BackgroundPriority::Slide => BackgroundPriority::Slide,
    core_settings::BackgroundPriority::Media => BackgroundPriority::Media,
  }
}

/// Output state at startup (React `createAppState`).
fn initial_output(machine: &MachineSettings, library: &LibrarySettings) -> OutputState {
  let logo = library.logo_media.as_deref();
  let idle = match library.initial_output {
    core_settings::InitialOutputMode::Black => InitialOutputMode::Black,
    core_settings::InitialOutputMode::Logo => InitialOutputMode::Logo,
  };
  create_initial_output_state(
    output_priority(library.background_priority),
    resolve_empty_background(&library.empty_background, logo),
    resolve_logo_media(logo),
    Some(idle),
    machine.safe_area_pct,
  )
}

impl AppBackend {
  /// Load settings, take the library lock and latch the last session's recovery snapshot.
  ///
  /// # Errors
  /// Any error of reading the settings files or writing `library.lock`.
  ///
  /// # Side Effects
  /// Writes `library.lock`, default settings files and missing bundled Bibles.
  pub fn open(options: BackendOptions) -> AppResult<Self> {
    let machine = load_machine_settings(&options.app_data_dir)?;
    let paths = resolve_data_paths(&options.app_data_dir, machine.library_folder.as_deref())?;
    let machine = presenting_services::settings::hydrate_machine_settings(&paths, machine);
    let lock = acquire_lock(&paths.library_lock, false)?;
    if lock.read_only {
      tracing::warn!(stale = lock.stale, "Library is locked; opened read-only");
    } else {
      provision_bibles(&paths, &options.bibles_dir);
    }
    let library = presenting_services::settings::hydrate_library_settings(
      &paths,
      load_library_settings(&paths, lock.read_only)?,
    );
    let state = State {
      output: initial_output(&machine, &library),
      windows: WindowsOpenState::default(),
      recovery: read_recovery_session(&paths),
      paths,
      machine,
      library,
      lock,
      close_guard: CloseGuard::default(),
      transcodes: HashMap::new(),
    };
    let core = Arc::new(Core {
      state: Mutex::new(state),
      on_event: options.on_event,
    });
    let server = remote::new_server(&core, options.remote_static_dir, options.remote_listen_on)?;
    Ok(Self {
      core,
      shell: options.shell,
      bibles_dir: options.bibles_dir,
      remote: Mutex::new(server),
      watcher: Mutex::new(None),
      heartbeat: Mutex::new(None),
    })
  }

  /// Copy of the current paths.
  #[must_use]
  pub fn paths(&self) -> DataPaths {
    self.core.paths()
  }

  /// Paths, when this process may write to the library (React `assertLibraryWritable`).
  fn writable_paths(&self) -> AppResult<DataPaths> {
    let state = self.core.state();
    if !state.lock.read_only {
      return Ok(state.paths.clone());
    }
    let detail = state.lock.holder.as_ref().map_or_else(
      || "Another instance holds library.lock.".to_string(),
      |holder| {
        format!(
          "Locked by {}@{} (PID {}).",
          holder.user, holder.host, holder.pid
        )
      },
    );
    Err(
      AppError::new(
        AppErrorCode::LibraryLocked,
        "Library is read-only while locked by another instance. Override the lock to enable edits.",
      )
      .with_detail(detail),
    )
  }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
  use super::*;

  struct NoShell;
  impl DesktopShell for NoShell {}

  fn open(dir: &Path) -> AppBackend {
    AppBackend::open(BackendOptions {
      app_data_dir: dir.to_path_buf(),
      bibles_dir: dir.join("no-bibles"),
      remote_static_dir: dir.join("no-remote"),
      remote_listen_on: Ipv4Addr::LOCALHOST,
      shell: Arc::new(NoShell),
      on_event: Arc::new(|_| {}),
    })
    .unwrap()
  }

  #[test]
  fn appcore_opens_writable_and_owns_the_lock() {
    let dir = tempfile::tempdir().unwrap();
    let backend = open(dir.path());
    let paths = backend.writable_paths().unwrap();
    assert!(paths.library_lock.is_file());
    assert!(paths.settings_library.is_file());
    let state = backend.core.state();
    assert_eq!(state.lock.holder.as_ref().unwrap().pid, own_pid());
    assert_eq!(state.recovery, None);
    assert_eq!(
      state.output.idle_output,
      Some(Some(InitialOutputMode::Black))
    );
    assert_eq!(state.output.rev, 0);
  }

  #[test]
  fn appcore_foreign_lock_is_read_only() {
    let dir = tempfile::tempdir().unwrap();
    let now = presenting_infra::logging::format_iso_timestamp(now_ms());
    let lock = serde_json::json!({
      "pid": 7, "host": "other-pc", "user": "ana", "startedAt": now, "heartbeatAt": now
    });
    std::fs::write(dir.path().join("library.lock"), lock.to_string()).unwrap();
    let err = open(dir.path()).writable_paths().unwrap_err();
    assert_eq!(err.code, AppErrorCode::LibraryLocked);
    assert_eq!(
      err.message,
      "Library is read-only while locked by another instance. Override the lock to enable edits."
    );
    assert_eq!(
      err.detail.as_deref(),
      Some("Locked by ana@other-pc (PID 7).")
    );
    assert!(!dir.path().join("settings.library.json").exists());
  }

  #[test]
  fn appcore_unreadable_lock_has_no_holder() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("library.lock"), "not json").unwrap();
    let err = open(dir.path()).writable_paths().unwrap_err();
    assert_eq!(
      err.detail.as_deref(),
      Some("Another instance holds library.lock.")
    );
  }

  #[test]
  fn appcore_pid_check() {
    assert!(is_pid_alive(own_pid()));
    assert!(!is_pid_alive(4_000_000_001));
  }
}
