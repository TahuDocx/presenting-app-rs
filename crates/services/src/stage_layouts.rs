//! presenting_services::stage_layouts -- Stage display layouts list, normalize, save, duplicate, and delete.
//! Layer: services  Rank: 2  (imports presenting_core, presenting_infra; never ui, remote-server, or app)
//! Invariant: On-disk JSON stays byte-compatible with presenting-app (`camelCase`, `schemaVersion`).

use std::cmp::Ordering;
use std::collections::HashSet;
use std::fs;
use std::io::ErrorKind;
use std::path::PathBuf;

use presenting_core::js_text::js_trim;
use presenting_core::library_types::{CorruptFileSummary, StageLayoutListResult};
use presenting_core::migrate::migrate_json;
use presenting_core::types::{StageItem, StageLayout, default_stage_layout};
use presenting_core::{AppError, AppErrorCode, AppResult};
use presenting_infra::json::{SELF_WRITE_TTL, read_json, write_json_atomic};
use presenting_infra::paths::DataPaths;
use serde_json::{Map, Value, json};

/// Current on-disk schema version for stage layout JSON files.
pub const CURRENT_STAGE_LAYOUT_SCHEMA_VERSION: u32 = 1;

const VALID_KINDS: &[&str] = &[
  "current",
  "next",
  "clock",
  "countdown",
  "timer",
  "message",
  "text",
];

fn is_safe_id_pattern(id: &str) -> bool {
  let mut chars = id.chars();
  let Some(first) = chars.next() else {
    return false;
  };
  if !(first.is_ascii_lowercase() || first.is_ascii_digit()) {
    return false;
  }
  chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// Validate that `id` is a safe stage layout identifier matching `^[a-z0-9][a-z0-9-]*$`.
///
/// # Errors
/// Returns `InvalidInput` with message `Invalid stage layout id: "<id>".` when `id` is empty,
/// contains path separators or `..`, or fails the safe ID pattern.
pub fn assert_safe_layout_id(id: &str) -> AppResult<String> {
  let trimmed = js_trim(id);
  if trimmed.is_empty()
    || trimmed.contains('/')
    || trimmed.contains('\\')
    || trimmed.contains("..")
    || !is_safe_id_pattern(trimmed)
  {
    return Err(AppError::new(
      AppErrorCode::InvalidInput,
      format!("Invalid stage layout id: \"{id}\"."),
    ));
  }
  Ok(trimmed.to_string())
}

fn clamp01(value: Option<&Value>, fallback: f64) -> f64 {
  match value.and_then(Value::as_f64) {
    Some(n) if n.is_finite() => ((n * 10000.0).round() / 10000.0).clamp(0.0, 1.0),
    _ => fallback,
  }
}

fn normalize_stage_item(raw: &Value, index: usize) -> AppResult<StageItem> {
  let empty = Map::new();
  let obj = raw.as_object().unwrap_or(&empty);

  let kind = obj
    .get("kind")
    .and_then(Value::as_str)
    .filter(|k| VALID_KINDS.contains(k))
    .unwrap_or("text");

  let w = clamp01(obj.get("w"), 0.3).max(0.04);
  let h = clamp01(obj.get("h"), 0.2).max(0.04);
  let x = clamp01(obj.get("x"), 0.05).min((1.0 - w).max(0.0));
  let y = clamp01(obj.get("y"), 0.05).min((1.0 - h).max(0.0));

  let id = obj
    .get("id")
    .and_then(Value::as_str)
    .map(js_trim)
    .filter(|s| !s.is_empty())
    .map_or_else(|| format!("stage-item-{}", index + 1), str::to_string);

  let mut out = Map::new();
  out.insert("id".to_string(), Value::String(id));
  out.insert("kind".to_string(), Value::String(kind.to_string()));
  out.insert("x".to_string(), json!(x));
  out.insert("y".to_string(), json!(y));
  out.insert("w".to_string(), json!(w));
  out.insert("h".to_string(), json!(h));

  if let Some(label) = obj.get("label").and_then(Value::as_str) {
    out.insert("label".to_string(), Value::String(label.to_string()));
  }
  if let Some(text) = obj.get("text").and_then(Value::as_str) {
    out.insert("text".to_string(), Value::String(text.to_string()));
  }
  if let Some(fill) = obj
    .get("fill")
    .and_then(Value::as_str)
    .map(js_trim)
    .filter(|s| !s.is_empty())
  {
    out.insert("fill".to_string(), Value::String(fill.to_string()));
  }
  if let Some(border_color) = obj
    .get("borderColor")
    .and_then(Value::as_str)
    .map(js_trim)
    .filter(|s| !s.is_empty())
  {
    out.insert(
      "borderColor".to_string(),
      Value::String(border_color.to_string()),
    );
  }
  if let Some(radius) = obj
    .get("radius")
    .and_then(Value::as_f64)
    .filter(|n| n.is_finite())
  {
    out.insert("radius".to_string(), json!(radius.clamp(0.0, 64.0)));
  }
  if let Some(style) = obj
    .get("style")
    .filter(|v| !v.is_null() && !matches!(v, Value::Bool(false)))
  {
    out.insert("style".to_string(), style.clone());
  }

  serde_json::from_value(Value::Object(out)).map_err(|err| {
    AppError::new(
      AppErrorCode::CorruptData,
      format!("Invalid stage layout item at index {index}: {err}"),
    )
  })
}

/// Normalize a raw JSON stage layout payload into a valid [`StageLayout`] (React `normalizeStageLayout`).
///
/// # Errors
/// Returns `InvalidInput` if the resolved id is unsafe, or `CorruptData` if a normalized item
/// cannot be deserialized into `StageItem`.
pub fn normalize_stage_layout(
  raw: &serde_json::Value,
  fallback_id: &str,
) -> AppResult<StageLayout> {
  let raw_id = raw.get("id").and_then(Value::as_str).unwrap_or(fallback_id);
  let safe_id = assert_safe_layout_id(raw_id)?;

  let name = raw
    .get("name")
    .and_then(Value::as_str)
    .map(js_trim)
    .filter(|s| !s.is_empty())
    .unwrap_or(&safe_id)
    .to_string();

  let items = match raw.get("items").and_then(Value::as_array) {
    Some(arr) if !arr.is_empty() => arr
      .iter()
      .enumerate()
      .map(|(idx, item)| normalize_stage_item(item, idx))
      .collect::<AppResult<Vec<_>>>()?,
    _ => {
      let default_items = serde_json::to_value(default_stage_layout().items).map_err(|err| {
        AppError::new(
          AppErrorCode::CorruptData,
          format!("Failed to serialize default stage layout items: {err}"),
        )
      })?;
      default_items
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
        .map(|(idx, item)| normalize_stage_item(item, idx))
        .collect::<AppResult<Vec<_>>>()?
    }
  };

  Ok(StageLayout {
    schema_version: CURRENT_STAGE_LAYOUT_SCHEMA_VERSION,
    id: safe_id,
    name,
    items,
  })
}

fn resolve_layout_path(paths: &DataPaths, id: &str) -> AppResult<PathBuf> {
  let safe_id = assert_safe_layout_id(id)?;
  Ok(paths.stage_layouts_dir.join(format!("{safe_id}.json")))
}

fn stage_layout_step0(data: Value) -> AppResult<Value> {
  Ok(data)
}

fn seeded_default_layout() -> AppResult<StageLayout> {
  let default = default_stage_layout();
  let raw = serde_json::to_value(&default).map_err(|err| {
    AppError::new(
      AppErrorCode::CorruptData,
      format!("Failed to serialize default stage layout: {err}"),
    )
  })?;
  normalize_stage_layout(&raw, &default.id)
}

/// List all Stage Display layouts under `stagelayouts/*.json`, seeding `default-stage.json` on first run unless read-only.
///
/// # Errors
/// Returns `IoError` when reading the directory or seeding the default layout fails.
pub fn list_stage_layouts(paths: &DataPaths, read_only: bool) -> AppResult<StageLayoutListResult> {
  let mut entries = Vec::new();
  match fs::read_dir(&paths.stage_layouts_dir) {
    Ok(read_dir) => {
      for entry in read_dir {
        let entry = entry.map_err(|err| {
          AppError::new(
            AppErrorCode::IoError,
            "Failed to read stagelayouts directory.",
          )
          .with_detail(err.to_string())
        })?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.ends_with(".json") {
          entries.push(name);
        }
      }
    }
    Err(err) if err.kind() == ErrorKind::NotFound => {}
    Err(err) => {
      return Err(
        AppError::new(
          AppErrorCode::IoError,
          "Failed to read stagelayouts directory.",
        )
        .with_detail(err.to_string()),
      );
    }
  }

  if entries.is_empty() {
    let seeded = seeded_default_layout()?;
    if !read_only {
      write_json_atomic(
        &resolve_layout_path(paths, &seeded.id)?,
        &seeded,
        SELF_WRITE_TTL,
      )?;
    }
    return Ok(StageLayoutListResult {
      layouts: vec![seeded],
      corrupt: Vec::new(),
    });
  }

  let mut layouts = Vec::new();
  let mut corrupt = Vec::new();

  for file_name in entries {
    let stem = file_name
      .strip_suffix(".json")
      .unwrap_or(&file_name)
      .to_string();
    if !is_safe_id_pattern(&stem) {
      continue;
    }

    let file_path = paths.stage_layouts_dir.join(&file_name);
    let loaded = read_json::<Value, _>(&file_path, |value| {
      migrate_json(
        value,
        CURRENT_STAGE_LAYOUT_SCHEMA_VERSION,
        &[stage_layout_step0],
      )
      .map(|(migrated, _)| migrated)
    })
    .and_then(|res| {
      let mut data = res.data;
      if let Some(obj) = data.as_object_mut() {
        obj.insert("id".to_string(), Value::String(stem.clone()));
      }
      normalize_stage_layout(&data, &stem)
    });

    match loaded {
      Ok(layout) => layouts.push(layout),
      Err(err) => corrupt.push(CorruptFileSummary {
        id: stem,
        file_name,
        message: err.message,
      }),
    }
  }

  if layouts.is_empty() {
    layouts.push(seeded_default_layout()?);
  }

  let default_id = default_stage_layout().id;
  layouts.sort_by(|a, b| {
    if a.id == default_id && b.id != default_id {
      return Ordering::Less;
    }
    if b.id == default_id && a.id != default_id {
      return Ordering::Greater;
    }
    a.name.to_lowercase().cmp(&b.name.to_lowercase())
  });

  Ok(StageLayoutListResult { layouts, corrupt })
}

/// Validate and atomically save a Stage Display layout under `stagelayouts/<id>.json`.
///
/// # Errors
/// Returns `InvalidInput` for an unsafe id, or `IoError`/`CorruptData` on serialization or write failure.
pub fn save_stage_layout(paths: &DataPaths, layout: &StageLayout) -> AppResult<StageLayout> {
  let raw = serde_json::to_value(layout).map_err(|err| {
    AppError::new(
      AppErrorCode::CorruptData,
      format!("Failed to serialize stage layout: {err}"),
    )
  })?;
  let normalized = normalize_stage_layout(&raw, &layout.id)?;
  write_json_atomic(
    &resolve_layout_path(paths, &normalized.id)?,
    &normalized,
    SELF_WRITE_TTL,
  )?;
  Ok(normalized)
}

/// Duplicate an existing Stage Display layout with a collision-safe ID and `" (Copy)"` name suffix.
///
/// # Errors
/// Returns `InvalidInput` for an unsafe source id, `NotFound` when the source layout does not exist,
/// or `IoError`/`CorruptData` on read/write failure.
pub fn duplicate_stage_layout(paths: &DataPaths, source_id: &str) -> AppResult<StageLayout> {
  let safe_source = assert_safe_layout_id(source_id)?;
  let listed = list_stage_layouts(paths, false)?;
  let source = listed
    .layouts
    .iter()
    .find(|item| item.id == safe_source)
    .ok_or_else(|| {
      AppError::new(
        AppErrorCode::NotFound,
        format!("Stage layout \"{safe_source}\" not found."),
      )
    })?;

  let existing_ids: HashSet<&str> = listed.layouts.iter().map(|item| item.id.as_str()).collect();
  let base_slug = format!("{}-copy", source.id);
  let mut next_id = base_slug.clone();
  let mut suffix = 2u32;
  while existing_ids.contains(next_id.as_str()) {
    next_id = format!("{base_slug}-{suffix}");
    suffix += 1;
  }

  let copy = StageLayout {
    schema_version: source.schema_version,
    id: next_id,
    name: format!("{} (Copy)", source.name),
    items: source.items.clone(),
  };
  save_stage_layout(paths, &copy)
}

/// Delete a Stage Display layout file, refusing to remove the last remaining valid layout.
///
/// # Errors
/// Returns `InvalidInput` for an unsafe id or when deleting the last remaining layout, `NotFound`
/// when the file does not exist, or `IoError` on other filesystem errors.
pub fn delete_stage_layout(paths: &DataPaths, id: &str) -> AppResult<()> {
  let safe_id = assert_safe_layout_id(id)?;
  let listed = list_stage_layouts(paths, false)?;
  if listed.layouts.len() <= 1 {
    return Err(AppError::new(
      AppErrorCode::InvalidInput,
      "Cannot delete the last remaining stage layout.",
    ));
  }
  let target_path = resolve_layout_path(paths, &safe_id)?;
  fs::remove_file(&target_path).map_err(|err| {
    if err.kind() == ErrorKind::NotFound {
      AppError::new(
        AppErrorCode::NotFound,
        format!("Stage layout \"{safe_id}\" not found."),
      )
    } else {
      AppError::new(
        AppErrorCode::IoError,
        format!("Failed to delete stage layout \"{safe_id}\"."),
      )
      .with_detail(err.to_string())
    }
  })
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
  use super::*;
  use presenting_infra::paths::resolve_data_paths;
  use tempfile::tempdir;

  const B: &str = "\u{feff}";
  const N: &str = "\u{85}";

  fn save(id: &str, name: &str, extras: &[Value]) -> AppResult<StageLayout> {
    let items: Vec<Value> = extras
      .iter()
      .map(|extra| {
        let mut item = json!({"kind": "text", "x": 0.1, "y": 0.1, "w": 0.3, "h": 0.2});
        if let (Some(base), Some(over)) = (item.as_object_mut(), extra.as_object()) {
          for (key, value) in over {
            base.insert(key.clone(), value.clone());
          }
        }
        item
      })
      .collect();
    let layout: StageLayout =
      serde_json::from_value(json!({"schemaVersion": 1, "id": id, "name": name, "items": items}))
        .unwrap();
    let dir = tempdir().unwrap();
    let paths = resolve_data_paths(dir.path(), None).unwrap();
    save_stage_layout(&paths, &layout)
  }

  #[test]
  fn trims_stage_ids_names() {
    let items = [json!({"id": "i"})];
    assert_eq!(save("a", "a", &items).unwrap().id, "a");
    assert_eq!(save(&format!("{B}a{B}"), "a", &items).unwrap().id, "a");
    assert!(save(&format!("{N}a"), "a", &items).is_err());
    assert!(save(&format!("a{N}"), "a", &items).is_err());
    assert!(save(B, "a", &items).is_err());
    assert_eq!(save("a", B, &items).unwrap().name, "a");
    assert_eq!(save("a", N, &items).unwrap().name, N);
    assert_eq!(save("a", &format!("{B}Nm{B}"), &items).unwrap().name, "Nm");
  }

  #[test]
  fn trims_stage_items() {
    let items = [
      json!({"id": format!("{B}i1{B}"), "fill": format!("{B}#fff{B}"), "borderColor": B}),
      json!({"id": B, "fill": N, "borderColor": format!("{N}#000")}),
      json!({"id": N}),
    ];
    let layout = save("a", "a", &items).unwrap();
    let got: Vec<(String, Option<String>, Option<String>)> = layout
      .items
      .iter()
      .map(|item| {
        (
          item.id.clone(),
          item.fill.clone(),
          item.border_color.clone(),
        )
      })
      .collect();
    assert_eq!(
      got,
      vec![
        ("i1".to_string(), Some("#fff".to_string()), None),
        (
          "stage-item-2".to_string(),
          Some(N.to_string()),
          Some(format!("{N}#000"))
        ),
        (N.to_string(), None, None),
      ]
    );
  }
}
