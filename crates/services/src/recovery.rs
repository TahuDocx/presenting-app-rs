//! presenting_services::recovery -- Read, write, and clear `<appData>/session.recovery.json`.
//! Layer: services  Rank: 2  (imports presenting_core, presenting_infra, serde_json)
//! Invariant: missing, corrupt, too-new, or invalid recovery files read as `None` (never block boot); writes are atomic with `schemaVersion` 1.

use std::fs;

use presenting_core::AppResult;
use presenting_core::migrate::migrate_json;
use presenting_core::recovery::RecoverySessionSnapshot;
use presenting_infra::json::{SELF_WRITE_TTL, read_json, write_json_atomic};
use presenting_infra::logging::format_iso_timestamp;
use presenting_infra::paths::DataPaths;
use serde_json::Value;

/// Current on-disk schema version for `session.recovery.json`.
pub const CURRENT_RECOVERY_SCHEMA_VERSION: u32 = 1;

/// Migration step from schema version 0 to 1 (`migrate_json` stamps `schemaVersion`).
fn migrate_v0(data: Value) -> AppResult<Value> {
  Ok(data)
}

/// Read `<appData>/session.recovery.json` on startup.
///
/// Returns `None` when the file is missing, corrupt, too new, or not a valid snapshot (never fails).
#[must_use]
pub fn read_recovery_session(paths: &DataPaths) -> Option<RecoverySessionSnapshot> {
  read_json::<RecoverySessionSnapshot, _>(&paths.recovery_file, |value| {
    migrate_json(value, CURRENT_RECOVERY_SCHEMA_VERSION, &[migrate_v0])
      .map(|(migrated, _)| migrated)
  })
  .ok()
  .map(|loaded| loaded.data)
}

/// Atomically persist `snapshot` into `<appData>/session.recovery.json`.
///
/// Forces `schema_version` to [`CURRENT_RECOVERY_SCHEMA_VERSION`] and fills an empty `saved_at`
/// with `format_iso_timestamp(now_ms)`.
///
/// # Errors
/// Returns `IoError` when the directory, temp file, sync, or rename fails, or `CorruptData` when
/// serialization fails.
pub fn write_recovery_session(
  paths: &DataPaths,
  snapshot: &RecoverySessionSnapshot,
  now_ms: i64,
) -> AppResult<()> {
  let mut payload = snapshot.clone();
  payload.schema_version = CURRENT_RECOVERY_SCHEMA_VERSION;
  if payload.saved_at.is_empty() {
    payload.saved_at = format_iso_timestamp(now_ms);
  }
  write_json_atomic(&paths.recovery_file, &payload, SELF_WRITE_TTL)
}

/// Delete `<appData>/session.recovery.json`, ignoring errors (a missing file is fine).
pub fn clear_recovery_session(paths: &DataPaths) {
  let _ = fs::remove_file(&paths.recovery_file);
}
