//! app::startup -- resolves the app data root, creates data folders, starts file logging.
//! Layer: app  Rank: 4 (depends on core + infra)
//! Invariant: `start` is called once per process; the logging guard lives in `StartupContext`
//!   so the log writer keeps flushing until the process exits.

use std::any::Any;
use std::collections::hash_map::DefaultHasher;
use std::fmt::Write;
use std::fs;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use presenting_core::{AppError, AppErrorCode, AppResult};
use presenting_infra::logging::init_logging;
use presenting_infra::paths::{DataPaths, app_data_root, resolve_data_paths};

/// Everything the app needs after startup: resolved paths, the session token, and the log guard.
pub struct StartupContext {
  /// Resolved appData root (`PRESENTING_APP_USER_DATA` or the OS config folder).
  pub app_data_dir: PathBuf,
  /// Every machine and library path derived from `app_data_dir`.
  pub paths: DataPaths,
  /// Random per-launch token shown in the footer and used by the E2E tests.
  pub session_token: String,
  _log_guard: Box<dyn Any + Send>,
}

/// Resolve the app data root, create its folders, start file logging, and make a session token.
///
/// `init_logging` already logs `STARTUP_MESSAGE` ("Application started") once the file appender is live.
///
/// # Errors
/// Returns `InvalidInput` for a bad override path, `IoError` when folders or the log file cannot be created,
/// or `Internal` when a global tracing subscriber was already installed.
///
/// # Side Effects
/// Creates `app_data_dir`, `logs`, and the library folder; installs the global tracing subscriber.
pub fn start(env_override: Option<String>) -> AppResult<StartupContext> {
  let app_data_dir = app_data_root(env_override.as_deref())?;
  let paths = resolve_data_paths(&app_data_dir, None)?;
  for folder in [&paths.app_data_dir, &paths.library_dir, &paths.logs_dir] {
    create_folder(folder)?;
  }
  let log_guard = init_logging(&paths.logs_dir)?;
  Ok(StartupContext {
    app_data_dir: paths.app_data_dir.clone(),
    paths,
    session_token: new_session_token(),
    _log_guard: Box::new(log_guard),
  })
}

/// Build a 32-character lowercase hex token from the clock, process id, and a launch counter.
///
/// # Side Effects
/// Advances a process-wide counter; reads the system clock and process id.
#[must_use]
pub fn new_session_token() -> String {
  static COUNTER: AtomicU64 = AtomicU64::new(0);
  let nanos = SystemTime::now()
    .duration_since(UNIX_EPOCH)
    .map_or(0, |elapsed| elapsed.as_nanos());
  let pid = std::process::id();
  let mut token = String::with_capacity(32);
  for salt in 0u8..2 {
    let mut hasher = DefaultHasher::new();
    (nanos, pid, COUNTER.fetch_add(1, Ordering::SeqCst), salt).hash(&mut hasher);
    let _ = write!(token, "{:016x}", hasher.finish());
  }
  token
}

/// Creates `path` and its parents, mapping failure to `IoError`.
///
/// # Errors
/// Returns `IoError` when the folder cannot be created.
fn create_folder(path: &Path) -> AppResult<()> {
  fs::create_dir_all(path).map_err(|err| {
    AppError::new(
      AppErrorCode::IoError,
      format!("Failed to create folder: {}", path.display()),
    )
    .with_detail(err.to_string())
  })
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
  use super::*;

  #[test]
  fn session_token_is_32_hex_chars() {
    let token = new_session_token();
    assert_eq!(token.len(), 32);
    assert!(
      token
        .chars()
        .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
    );
  }

  #[test]
  fn session_tokens_differ_between_calls() {
    assert_ne!(new_session_token(), new_session_token());
  }
}
