//! presenting_services::confidence_layouts -- Confidence monitor layout load, seed, migrate, and save.
//! Layer: services  Rank: 2  (imports presenting_core, presenting_infra; never ui, remote-server, or app)
//! Invariant: On-disk JSON stays byte-compatible with presenting-app (`camelCase`, `schemaVersion`).

use std::path::PathBuf;

use presenting_core::js_text::js_trim;
use presenting_core::migrate::migrate_json;
use presenting_core::types::{ConfidenceLayout, default_confidence_layout};
use presenting_core::{AppError, AppErrorCode, AppResult};
use presenting_infra::json::{SELF_WRITE_TTL, read_json, write_json_atomic};
use presenting_infra::paths::DataPaths;
use serde_json::{Value, json};

/// Current on-disk schema version for confidence layout JSON files.
pub const CURRENT_CONFIDENCE_LAYOUT_VERSION: u32 = 1;

fn is_valid_layout_id(id: &str) -> bool {
  let len = id.len();
  if len == 0 || len > 64 {
    return false;
  }
  let mut bytes = id.bytes();
  let Some(first) = bytes.next() else {
    return false;
  };
  if !first.is_ascii_alphanumeric() {
    return false;
  }
  bytes.all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

fn migrate_step_0(data: Value) -> AppResult<Value> {
  let mut base = serde_json::to_value(default_confidence_layout())
    .ok()
    .and_then(|v| v.as_object().cloned())
    .unwrap_or_default();
  if let Some(obj) = data.as_object() {
    for (key, value) in obj {
      base.insert(key.clone(), value.clone());
    }
  }
  base.insert(
    "schemaVersion".to_string(),
    json!(CURRENT_CONFIDENCE_LAYOUT_VERSION),
  );
  Ok(Value::Object(base))
}

/// Validate `id` against `^[a-z0-9][a-z0-9-_]{0,63}$` (ASCII case-insensitive) and resolve `<confidence_layouts_dir>/<id>.json`.
///
/// # Errors
/// Returns `InvalidInput` when `id` fails the safe pattern or escapes the confidence layouts root.
pub fn resolve_confidence_layout_path(paths: &DataPaths, id: &str) -> AppResult<PathBuf> {
  if !is_valid_layout_id(id) {
    return Err(AppError::new(
      AppErrorCode::InvalidInput,
      format!("Invalid confidence layout id \"{id}\"."),
    ));
  }
  let base_dir = std::path::absolute(&paths.confidence_layouts_dir)
    .unwrap_or_else(|_| paths.confidence_layouts_dir.clone());
  let resolved = std::path::absolute(base_dir.join(format!("{id}.json")))
    .unwrap_or_else(|_| base_dir.join(format!("{id}.json")));
  if !resolved.starts_with(&base_dir) || resolved == base_dir {
    return Err(AppError::new(
      AppErrorCode::InvalidInput,
      "Confidence layout path escapes root.",
    ));
  }
  Ok(resolved)
}

fn trimmed_non_empty(raw: &Value, key: &str, fallback: String) -> String {
  raw
    .get(key)
    .and_then(Value::as_str)
    .map(js_trim)
    .filter(|s| !s.is_empty())
    .map_or(fallback, str::to_string)
}

fn bool_or(raw: &Value, key: &str, fallback: bool) -> bool {
  raw.get(key).and_then(Value::as_bool).unwrap_or(fallback)
}

fn clamped_font_size(raw: &Value, key: &str, min: f64, max: f64, fallback: f64) -> f64 {
  match raw.get(key).and_then(Value::as_f64) {
    Some(n) if n.is_finite() => n.clamp(min, max),
    _ => fallback,
  }
}

/// Normalize a raw JSON confidence layout payload, falling back to `default_confidence_layout()` for missing or invalid fields.
#[must_use]
pub fn normalize_confidence_layout(raw: &serde_json::Value, fallback_id: &str) -> ConfidenceLayout {
  let defaults = default_confidence_layout();
  let id = raw
    .get("id")
    .and_then(Value::as_str)
    .filter(|s| is_valid_layout_id(s))
    .unwrap_or(fallback_id)
    .to_string();
  ConfidenceLayout {
    schema_version: CURRENT_CONFIDENCE_LAYOUT_VERSION,
    id,
    name: trimmed_non_empty(raw, "name", defaults.name),
    background_color: trimmed_non_empty(raw, "backgroundColor", defaults.background_color),
    show_header: bool_or(raw, "showHeader", defaults.show_header),
    show_song_meta: bool_or(raw, "showSongMeta", defaults.show_song_meta),
    show_slide_counter: bool_or(raw, "showSlideCounter", defaults.show_slide_counter),
    show_timer: bool_or(raw, "showTimer", defaults.show_timer),
    show_next: bool_or(raw, "showNext", defaults.show_next),
    current_font_size: clamped_font_size(
      raw,
      "currentFontSize",
      24.0,
      180.0,
      defaults.current_font_size,
    ),
    next_font_size: clamped_font_size(raw, "nextFontSize", 18.0, 120.0, defaults.next_font_size),
    show_chords: bool_or(raw, "showChords", defaults.show_chords),
  }
}

/// Load `confidencelayouts/default.json`, seeding it atomically on first run unless `read_only` is true.
///
/// # Errors
/// Returns `InvalidInput` if the resolved default path is invalid, or `IoError` when seeding/persisting a migration fails.
pub fn get_default_confidence_layout(
  paths: &DataPaths,
  read_only: bool,
) -> AppResult<ConfidenceLayout> {
  let default_path = resolve_confidence_layout_path(paths, "default")?;
  match read_json::<Value, _>(&default_path, |value| {
    migrate_json(value, CURRENT_CONFIDENCE_LAYOUT_VERSION, &[migrate_step_0])
      .map(|(migrated, _)| migrated)
  }) {
    Ok(loaded) => {
      let normalized = normalize_confidence_layout(&loaded.data, "default");
      if loaded.migrated && !read_only {
        write_json_atomic(&default_path, &normalized, SELF_WRITE_TTL)?;
      }
      Ok(normalized)
    }
    Err(err) if err.code == AppErrorCode::NotFound => {
      let seeded = default_confidence_layout();
      if !read_only {
        write_json_atomic(&default_path, &seeded, SELF_WRITE_TTL)?;
      }
      Ok(seeded)
    }
    Err(_) => Ok(default_confidence_layout()),
  }
}

/// Validate and atomically save a confidence monitor layout under `confidencelayouts/<id>.json`.
///
/// # Errors
/// Returns `InvalidInput` on unsafe layout IDs, or `IoError` / `CorruptData` when persisting fails.
pub fn save_confidence_layout(
  paths: &DataPaths,
  layout: &ConfidenceLayout,
) -> AppResult<ConfidenceLayout> {
  let target_path = resolve_confidence_layout_path(paths, &layout.id)?;
  let raw = serde_json::to_value(layout).map_err(|err| {
    AppError::new(
      AppErrorCode::CorruptData,
      format!("Failed to serialize confidence layout: {err}"),
    )
  })?;
  let normalized = normalize_confidence_layout(&raw, &layout.id);
  write_json_atomic(&target_path, &normalized, SELF_WRITE_TTL)?;
  Ok(normalized)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
  use super::*;
  use presenting_infra::paths::resolve_data_paths;
  use tempfile::tempdir;

  const B: &str = "\u{feff}";
  const N: &str = "\u{85}";

  fn save(name: &str, background: &str) -> ConfidenceLayout {
    let dir = tempdir().unwrap();
    let paths = resolve_data_paths(dir.path(), None).unwrap();
    let mut layout = get_default_confidence_layout(&paths, true).unwrap();
    layout.id = "a".to_string();
    layout.name = name.to_string();
    layout.background_color = background.to_string();
    save_confidence_layout(&paths, &layout).unwrap()
  }

  #[test]
  fn trims_confidence_fields() {
    assert_eq!(save(B, "#111").name, "Default Confidence");
    assert_eq!(save(N, "#111").name, N);
    assert_eq!(save(&format!("{B}Nm{B}"), "#111").name, "Nm");
    assert_eq!(save("n", B).background_color, "#000000");
    assert_eq!(save("n", N).background_color, N);
    assert_eq!(save("n", &format!("{B}#123{B}")).background_color, "#123");
  }
}
