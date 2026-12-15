//! infra::config -- Load and save machine-local and portable library settings, materializing defaults on first run.
//! Layer: infra  Rank: 3  (imports infra::paths, infra::json, infra::error, presenting_core::settings)
//! Invariant: A missing file is created with defaults; a schema-0 file migrates to version 1 and is persisted; future or corrupt files fail with SchemaTooNew or CorruptData.

use std::path::Path;

use presenting_core::settings::{
  CURRENT_LIBRARY_SETTINGS_VERSION, CURRENT_MACHINE_SETTINGS_VERSION, LibrarySettings,
  MachineSettings,
};
use presenting_core::{AppError, AppErrorCode, AppResult};
use serde_json::Value;

use crate::json::{SELF_WRITE_TTL, read_json, write_json_atomic};
use crate::paths::{DataPaths, resolve_data_paths};

/// Check the `schemaVersion` of a raw settings payload and bring it to `current`.
///
/// Both settings files only changed by filling in fields that `serde(default)` already supplies,
/// so migrating an older version means stamping the new version number.
///
/// # Errors
/// Returns `CorruptData` when the payload is not an object with a numeric `schemaVersion`,
/// and `SchemaTooNew` when the version is newer than `current`.
fn migrate_to_current(mut value: Value, current: u32) -> AppResult<Value> {
  let version = value
    .as_object()
    .and_then(|object| object.get("schemaVersion"))
    .and_then(Value::as_u64)
    .ok_or_else(|| {
      AppError::new(
        AppErrorCode::CorruptData,
        "Settings file has no schemaVersion.",
      )
    })?;
  if version > u64::from(current) {
    return Err(AppError::new(
      AppErrorCode::SchemaTooNew,
      format!("Settings schema v{version} is newer than supported v{current}."),
    ));
  }
  if version < u64::from(current) {
    value["schemaVersion"] = Value::from(current);
  }
  Ok(value)
}

/// Load `settings.machine.json` from `app_data_dir`, writing defaults when the file is missing.
///
/// # Errors
/// Returns `SchemaTooNew` for a newer schema, `CorruptData` for invalid JSON, or `IoError` for filesystem failures.
///
/// # Side Effects
/// Writes defaults when the file is missing, and persists the migrated file when the schema was upgraded.
pub fn load_machine_settings(app_data_dir: &Path) -> AppResult<MachineSettings> {
  let path = resolve_data_paths(app_data_dir, None)?.settings_machine;
  match read_json::<MachineSettings, _>(&path, |value| {
    migrate_to_current(value, CURRENT_MACHINE_SETTINGS_VERSION)
  }) {
    Ok(load) => {
      if load.migrated {
        write_json_atomic(&path, &load.data, SELF_WRITE_TTL)?;
      }
      Ok(load.data)
    }
    Err(err) if err.code == AppErrorCode::NotFound => {
      let defaults = MachineSettings::default();
      write_json_atomic(&path, &defaults, SELF_WRITE_TTL)?;
      Ok(defaults)
    }
    Err(err) => Err(err),
  }
}

/// Persist machine settings atomically to `app_data_dir/settings.machine.json`.
///
/// # Errors
/// Returns `InvalidInput` for an empty app data dir, or `IoError` when the write fails.
///
/// # Side Effects
/// Writes `settings.machine.json` and records a self-write mark.
pub fn save_machine_settings(app_data_dir: &Path, settings: &MachineSettings) -> AppResult<()> {
  let path = resolve_data_paths(app_data_dir, None)?.settings_machine;
  write_json_atomic(&path, settings, SELF_WRITE_TTL)
}

/// Load `settings.library.json` from the library folder, writing defaults when missing.
///
/// `read_only` skips every write, including the migration write-back and the defaults write.
///
/// # Errors
/// Returns `SchemaTooNew` for a newer schema, `CorruptData` for invalid JSON, or `IoError` for filesystem failures.
///
/// # Side Effects
/// Writes defaults or the migrated file unless `read_only` is set.
pub fn load_library_settings(paths: &DataPaths, read_only: bool) -> AppResult<LibrarySettings> {
  let path = &paths.settings_library;
  match read_json::<LibrarySettings, _>(path, |value| {
    migrate_to_current(value, CURRENT_LIBRARY_SETTINGS_VERSION)
  }) {
    Ok(load) => {
      if load.migrated && !read_only {
        write_json_atomic(path, &load.data, SELF_WRITE_TTL)?;
      }
      Ok(load.data)
    }
    Err(err) if err.code == AppErrorCode::NotFound => {
      let defaults = LibrarySettings::default();
      if !read_only {
        write_json_atomic(path, &defaults, SELF_WRITE_TTL)?;
      }
      Ok(defaults)
    }
    Err(err) => Err(err),
  }
}

/// Persist library settings atomically to `paths.settings_library`.
///
/// # Errors
/// Returns `IoError` when the write fails.
///
/// # Side Effects
/// Writes `settings.library.json` and records a self-write mark.
pub fn save_library_settings(paths: &DataPaths, settings: &LibrarySettings) -> AppResult<()> {
  write_json_atomic(&paths.settings_library, settings, SELF_WRITE_TTL)
}
