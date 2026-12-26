//! presenting_services::shortcuts -- Load, migrate, validate, save, and reset `<library>/shortcuts.json`.
//! Layer: services  Rank: 2  (imports presenting_core, presenting_infra, serde_json)
//! Invariant: on-disk JSON matches presenting-app (`camelCase`, `schemaVersion`); missing file writes `leftRight` defaults; invalid input fails with `InvalidInput` (save) or `CorruptData` (load).

use std::collections::HashSet;

use presenting_core::migrate::migrate_json;
use presenting_core::shortcuts::{
  CURRENT_SHORTCUTS_VERSION, SHORTCUT_ACTION_IDS, ShortcutArrowPreset, ShortcutsConfig,
  create_default_shortcuts_config, normalize_shortcut_binding,
};
use presenting_core::{AppError, AppErrorCode, AppResult};
use presenting_infra::json::{SELF_WRITE_TTL, read_json, write_json_atomic};
use presenting_infra::paths::DataPaths;
use serde_json::Value;

/// Migration step from schema version 0 to 1: default missing/null `arrowPreset` to `"leftRight"`.
fn migrate_v0(mut data: Value) -> AppResult<Value> {
  if let Some(object) = data.as_object_mut() {
    let missing_preset = matches!(object.get("arrowPreset"), None | Some(Value::Null));
    if missing_preset {
      object.insert("arrowPreset".to_string(), Value::from("leftRight"));
    }
  }
  Ok(data)
}

/// Format an invalid binding JSON item for error messages (strings without quotes, others as JSON).
fn format_invalid_item(item: &Value) -> String {
  match item {
    Value::String(text) => text.clone(),
    other => other.to_string(),
  }
}

/// Validate and normalize a raw keymap JSON value (React `normalizeShortcutsConfig`).
///
/// # Errors
/// Returns `error_code` (`InvalidInput` or `CorruptData`) when the payload is not an object,
/// `arrowPreset` is invalid, `bindings` is not an object, any action entry is not an array, or any
/// shortcut binding string is invalid.
pub fn normalize_shortcuts_config(
  raw: &Value,
  error_code: AppErrorCode,
) -> AppResult<ShortcutsConfig> {
  let Some(raw_obj) = raw.as_object() else {
    return Err(AppError::new(
      error_code,
      "Shortcuts config must be an object.",
    ));
  };

  let arrow_preset = match raw_obj.get("arrowPreset").and_then(Value::as_str) {
    Some("leftRight") => ShortcutArrowPreset::LeftRight,
    Some("upDown") => ShortcutArrowPreset::UpDown,
    _ => {
      return Err(AppError::new(
        error_code,
        "Shortcuts arrowPreset must be \"leftRight\" or \"upDown\".",
      ));
    }
  };

  let Some(raw_bindings) = raw_obj.get("bindings").and_then(Value::as_object) else {
    return Err(AppError::new(
      error_code,
      "Shortcuts bindings must be an object.",
    ));
  };

  let mut bindings = create_default_shortcuts_config(arrow_preset).bindings;

  for action_id in SHORTCUT_ACTION_IDS {
    let key_value = serde_json::to_value(action_id).map_err(|err| {
      AppError::new(
        error_code,
        format!("Failed to serialize shortcut action id: {err}"),
      )
    })?;
    let Some(action_key) = key_value.as_str() else {
      continue;
    };
    let Some(entry) = raw_bindings.get(action_key) else {
      continue;
    };
    let Some(items) = entry.as_array() else {
      return Err(AppError::new(
        error_code,
        format!("Shortcut bindings for \"{action_key}\" must be an array."),
      ));
    };

    let mut seen = HashSet::new();
    let mut normalized = Vec::with_capacity(items.len());
    for item in items {
      let Some(binding) = item.as_str().and_then(normalize_shortcut_binding) else {
        let display = format_invalid_item(item);
        return Err(AppError::new(
          error_code,
          format!("Invalid shortcut \"{display}\" for action \"{action_key}\"."),
        ));
      };
      if seen.insert(binding.clone()) {
        normalized.push(binding);
      }
    }
    bindings.insert(action_id, normalized);
  }

  Ok(ShortcutsConfig {
    schema_version: CURRENT_SHORTCUTS_VERSION,
    arrow_preset,
    bindings,
  })
}

/// Load the keymap from `paths.shortcuts_file`, materializing defaults on first run and persisting migrations.
///
/// # Errors
/// Returns `SchemaTooNew` for a newer schema version, `CorruptData` for invalid JSON or malformed
/// keymap data, or `IoError` for filesystem failures.
///
/// # Side Effects
/// Reads `shortcuts.json` and writes defaults when missing or the migrated file when upgraded.
pub fn load_shortcuts(paths: &DataPaths) -> AppResult<ShortcutsConfig> {
  match read_json::<Value, _>(&paths.shortcuts_file, |value| {
    migrate_json(value, CURRENT_SHORTCUTS_VERSION, &[migrate_v0]).map(|(next, _)| next)
  }) {
    Ok(load) => {
      let normalized = normalize_shortcuts_config(&load.data, AppErrorCode::CorruptData)?;
      if load.migrated {
        write_json_atomic(&paths.shortcuts_file, &normalized, SELF_WRITE_TTL)?;
      }
      Ok(normalized)
    }
    Err(err) if err.code == AppErrorCode::NotFound => {
      let defaults = create_default_shortcuts_config(ShortcutArrowPreset::LeftRight);
      write_json_atomic(&paths.shortcuts_file, &defaults, SELF_WRITE_TTL)?;
      Ok(defaults)
    }
    Err(err) => Err(err),
  }
}

/// Validate, normalize, and atomically persist a keymap to `paths.shortcuts_file`.
///
/// # Errors
/// Returns `InvalidInput` when validation fails or `IoError` when writing fails.
///
/// # Side Effects
/// Atomically writes `shortcuts.json` on disk without touching the file if validation fails.
pub fn save_shortcuts(paths: &DataPaths, config: &ShortcutsConfig) -> AppResult<ShortcutsConfig> {
  let raw = serde_json::to_value(config).map_err(|err| {
    AppError::new(
      AppErrorCode::InvalidInput,
      format!("Failed to serialize shortcuts config: {err}"),
    )
  })?;
  let normalized = normalize_shortcuts_config(&raw, AppErrorCode::InvalidInput)?;
  write_json_atomic(&paths.shortcuts_file, &normalized, SELF_WRITE_TTL)?;
  Ok(normalized)
}

/// Restore the default keymap for `preset` and atomically persist it to `paths.shortcuts_file`.
///
/// # Errors
/// Returns `IoError` when writing fails.
///
/// # Side Effects
/// Atomically writes `shortcuts.json` on disk.
pub fn reset_shortcuts(
  paths: &DataPaths,
  preset: ShortcutArrowPreset,
) -> AppResult<ShortcutsConfig> {
  let defaults = create_default_shortcuts_config(preset);
  write_json_atomic(&paths.shortcuts_file, &defaults, SELF_WRITE_TTL)?;
  Ok(defaults)
}
