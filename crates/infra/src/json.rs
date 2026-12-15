//! infra::json -- Atomic JSON persistence, migrating reads, and the watcher self-write map.
//! Layer: infra  Rank: 2  (imports infra::error, presenting_core, serde_json, std::fs, std::path)
//! Invariant: Writes are serialized, stage to `<file>.tmp`, flush and sync, then rename; a path is marked as a self-write for ~2 s before the rename.

use std::collections::HashMap;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use presenting_core::{AppError, AppErrorCode};
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::error::{from_io, from_json};

/// Default lifetime of a self-write mark, matching the TypeScript app.
pub const SELF_WRITE_TTL: Duration = Duration::from_secs(2);

/// Expiry instant per normalized path; entries are dropped lazily when read after expiry.
static SELF_WRITES: LazyLock<Mutex<HashMap<PathBuf, Instant>>> =
  LazyLock::new(|| Mutex::new(HashMap::new()));

/// Serializes every atomic write so concurrent writers never share a temp file.
static WRITE_LOCK: Mutex<()> = Mutex::new(());

/// Lock a mutex, recovering the data if a previous holder panicked.
fn lock_ignoring_poison<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
  mutex
    .lock()
    .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Key for the self-write map: the absolute path when resolvable, else the path as given.
fn self_write_key(path: &Path) -> PathBuf {
  std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf())
}

/// Write failures always report `IoError`, even when the OS error kind is NotFound.
fn io_failure(err: &std::io::Error, message: String) -> AppError {
  AppError::new(AppErrorCode::IoError, message).with_detail(err.to_string())
}

/// Temp path next to `path`: `<file>.tmp`.
fn temp_path_for(path: &Path) -> PathBuf {
  let mut name = path.as_os_str().to_owned();
  name.push(".tmp");
  PathBuf::from(name)
}

/// Result of a migrating JSON read.
#[derive(Debug, Clone, PartialEq)]
pub struct JsonLoad<T> {
  /// Deserialized, migrated payload.
  pub data: T,
  /// True when the migrator changed the raw payload, so the caller should persist it.
  pub migrated: bool,
}

/// Record `path` as a self-write that expires `ttl` from now.
pub fn mark_self_write(path: &Path, ttl: Duration) {
  mark_self_write_at(path, ttl, Instant::now());
}

/// Test seam for `mark_self_write` with an explicit clock reading.
pub fn mark_self_write_at(path: &Path, ttl: Duration, now: Instant) {
  let mut map = lock_ignoring_poison(&SELF_WRITES);
  map.insert(self_write_key(path), now + ttl);
}

/// Return true while `path` has an unexpired self-write mark.
pub fn was_self_write(path: &Path) -> bool {
  was_self_write_at(path, Instant::now())
}

/// Test seam for `was_self_write` with an explicit clock reading.
pub fn was_self_write_at(path: &Path, now: Instant) -> bool {
  let key = self_write_key(path);
  let mut map = lock_ignoring_poison(&SELF_WRITES);
  match map.get(&key) {
    Some(expires_at) if now < *expires_at => true,
    Some(_) => {
      map.remove(&key);
      false
    }
    None => false,
  }
}

/// Create parents, write `<path>.tmp`, sync, and rename it over `path` while holding `WRITE_LOCK`.
fn write_temp_then_rename(path: &Path, bytes: &[u8], ttl: Duration) -> Result<(), AppError> {
  let temp = temp_path_for(path);
  if let Some(parent) = path
    .parent()
    .filter(|parent| !parent.as_os_str().is_empty())
  {
    fs::create_dir_all(parent)
      .map_err(|err| io_failure(&err, format!("Failed to write file: {}", path.display())))?;
  }
  let mut file = File::create(&temp)
    .map_err(|err| io_failure(&err, format!("Failed to write file: {}", path.display())))?;
  file
    .write_all(bytes)
    .and_then(|()| file.sync_all())
    .map_err(|err| io_failure(&err, format!("Failed to write file: {}", path.display())))?;
  drop(file);
  // Mark before the rename so an immediate watcher event for this path is ignored.
  mark_self_write(path, ttl);
  fs::rename(&temp, path)
    .map_err(|err| io_failure(&err, format!("Failed to write file: {}", path.display())))
}

/// Shared atomic-write path: serialize writers, clean up the temp file and mark on failure.
fn write_bytes_atomic(path: &Path, bytes: &[u8], ttl: Duration) -> Result<(), AppError> {
  let _guard = lock_ignoring_poison(&WRITE_LOCK);
  let result = write_temp_then_rename(path, bytes, ttl);
  if result.is_err() {
    lock_ignoring_poison(&SELF_WRITES).remove(&self_write_key(path));
    // Best-effort cleanup; the original error is the one worth reporting.
    let _ = fs::remove_file(temp_path_for(path));
  }
  result
}

/// Serialize `value` as pretty JSON with a trailing newline and write it atomically.
///
/// # Errors
/// Returns `IoError` when the directory, temp file, sync, or rename fails, or `CorruptData` when serialization fails.
///
/// # Side Effects
/// Creates parent directories, writes `<path>.tmp`, renames it over `path`, and records a self-write mark for `ttl`.
pub fn write_json_atomic<T: Serialize>(
  path: &Path,
  value: &T,
  ttl: Duration,
) -> Result<(), AppError> {
  let mut text = serde_json::to_string_pretty(value).map_err(|err| {
    from_json(
      &err,
      format!("Failed to serialize JSON for: {}", path.display()),
    )
  })?;
  text.push('\n');
  write_bytes_atomic(path, text.as_bytes(), ttl)
}

/// Write UTF-8 text atomically with the same temp-file, sync, and rename steps as `write_json_atomic`.
///
/// # Errors
/// Returns `IoError` when any filesystem step fails.
///
/// # Side Effects
/// Creates parent directories and records a self-write mark for `ttl`.
pub fn write_text_atomic(path: &Path, content: &str, ttl: Duration) -> Result<(), AppError> {
  write_bytes_atomic(path, content.as_bytes(), ttl)
}

/// Read a JSON file, run `migrate` on the raw value, and deserialize the result into `T`.
///
/// # Errors
/// Returns `NotFound` for a missing file, `IoError` for other read failures, `CorruptData` for invalid JSON or a payload that does not fit `T`, and whatever `migrate` returns.
pub fn read_json<T, F>(path: &Path, migrate: F) -> Result<JsonLoad<T>, AppError>
where
  T: DeserializeOwned,
  F: FnOnce(serde_json::Value) -> Result<serde_json::Value, AppError>,
{
  let raw = fs::read_to_string(path).map_err(|err| {
    if err.kind() == std::io::ErrorKind::NotFound {
      AppError::new(
        AppErrorCode::NotFound,
        format!("JSON file not found: {}", path.display()),
      )
      .with_detail(err.to_string())
    } else {
      from_io(
        &err,
        format!("Failed to read JSON file: {}", path.display()),
      )
    }
  })?;

  let parsed: serde_json::Value = serde_json::from_str(&raw)
    .map_err(|err| from_json(&err, format!("Invalid JSON in file: {}", path.display())))?;

  // Comparing against the pre-migration value tells the caller whether a write-back is due.
  let before = parsed.clone();
  let migrated_value = migrate(parsed)?;
  let migrated = migrated_value != before;

  let data = serde_json::from_value::<T>(migrated_value)
    .map_err(|err| from_json(&err, format!("Invalid data in file: {}", path.display())))?;
  Ok(JsonLoad { data, migrated })
}
