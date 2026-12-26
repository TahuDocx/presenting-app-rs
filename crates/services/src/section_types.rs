//! presenting_services::section_types -- Load, migrate, validate, and save `<library>/sectiontypes.json`.
//! Layer: services  Rank: 2  (imports presenting_core, presenting_infra, serde, serde_json)
//! Invariant: on-disk JSON matches presenting-app (`camelCase`, `schemaVersion`); missing file writes 8 defaults; invalid input fails with `InvalidInput` (save) or `CorruptData` (load).

use std::collections::HashSet;

use presenting_core::group_colors::{SectionTypeDef, default_section_types};
use presenting_core::js_text::js_trim;
use presenting_core::migrate::migrate_json;
use presenting_core::{AppError, AppErrorCode, AppResult};
use presenting_infra::json::{SELF_WRITE_TTL, read_json, write_json_atomic};
use presenting_infra::paths::DataPaths;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// Current on-disk schema version for `sectiontypes.json`.
pub const CURRENT_SECTION_TYPES_VERSION: u32 = 1;

/// On-disk JSON shape of `<library>/sectiontypes.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SectionTypesFile {
  /// Schema version (`CURRENT_SECTION_TYPES_VERSION`).
  pub schema_version: u32,
  /// Ordered list of section type definitions.
  pub types: Vec<SectionTypeDef>,
}

/// Match React `/^--section-[a-z0-9-]+$/i` without pulling in `regex`.
fn is_valid_section_color_token(token: &str) -> bool {
  let prefix = "--section-";
  let bytes = token.as_bytes();
  if bytes.len() <= prefix.len() {
    return false;
  }
  let (head, rest) = bytes.split_at(prefix.len());
  if !head.eq_ignore_ascii_case(prefix.as_bytes()) {
    return false;
  }
  rest
    .iter()
    .all(|byte| byte.is_ascii_alphanumeric() || *byte == b'-')
}

/// Match React `/^#(?:[0-9a-f]{3}|[0-9a-f]{6}|[0-9a-f]{8})$/i` without pulling in `regex`.
fn is_safe_hex_color(color: &str) -> bool {
  let Some(hex) = color.strip_prefix('#') else {
    return false;
  };
  let len = hex.len();
  (len == 3 || len == 6 || len == 8) && hex.bytes().all(|byte| byte.is_ascii_hexdigit())
}

/// Migration step from schema version 0 to 1.
fn migrate_v0(data: Value) -> AppResult<Value> {
  let types = data
    .get("types")
    .filter(|value| value.is_array())
    .cloned()
    .unwrap_or_else(|| serde_json::to_value(default_section_types()).unwrap_or(Value::Null));
  let mut object = Map::new();
  object.insert("types".to_string(), types);
  object.insert(
    "schemaVersion".to_string(),
    Value::from(CURRENT_SECTION_TYPES_VERSION),
  );
  Ok(Value::Object(object))
}

/// Validate and normalize an untyped `types` JSON value (React `normalizeSectionTypes`).
///
/// # Errors
/// Returns `error_code` (`InvalidInput` or `CorruptData`) when the value is not a non-empty array
/// or any entry fails id, uniqueness, label, `colorToken`, or `customColor` validation.
pub fn normalize_section_types(
  raw_types: &Value,
  error_code: AppErrorCode,
) -> AppResult<Vec<SectionTypeDef>> {
  let Some(items) = raw_types.as_array() else {
    return Err(AppError::new(
      error_code,
      "Section types list must be a non-empty array.",
    ));
  };
  if items.is_empty() {
    return Err(AppError::new(
      error_code,
      "Section types list must be a non-empty array.",
    ));
  }

  let mut seen_ids = HashSet::new();
  let mut normalized = Vec::with_capacity(items.len());

  for (index, item) in items.iter().enumerate() {
    let Some(entry) = item.as_object() else {
      return Err(AppError::new(
        error_code,
        format!("Section type at index {index} must be an object."),
      ));
    };

    let trimmed_id = entry
      .get("id")
      .and_then(Value::as_str)
      .map(js_trim)
      .unwrap_or("");
    if trimmed_id.is_empty() {
      return Err(AppError::new(
        error_code,
        format!("Section type at index {index} must have a non-empty id."),
      ));
    }

    let normalized_key = trimmed_id.to_lowercase();
    if seen_ids.contains(&normalized_key) {
      return Err(AppError::new(
        error_code,
        format!("Duplicate section type id: \"{trimmed_id}\"."),
      ));
    }
    seen_ids.insert(normalized_key);

    let trimmed_label = entry
      .get("label")
      .and_then(Value::as_str)
      .map(js_trim)
      .unwrap_or("");
    if trimmed_label.is_empty() {
      return Err(AppError::new(
        error_code,
        format!("Section type \"{trimmed_id}\" must have a non-empty label."),
      ));
    }

    let raw_token = entry
      .get("colorToken")
      .and_then(Value::as_str)
      .map(js_trim)
      .unwrap_or("");
    if !raw_token.is_empty() && !is_valid_section_color_token(raw_token) {
      return Err(AppError::new(
        error_code,
        format!("Section type \"{trimmed_id}\" has invalid colorToken: \"{raw_token}\"."),
      ));
    }

    let raw_custom = match entry.get("customColor") {
      None => "",
      Some(Value::String(text)) => js_trim(text),
      Some(_) => {
        return Err(AppError::new(
          error_code,
          format!("Section type \"{trimmed_id}\" has non-string customColor."),
        ));
      }
    };
    if !raw_custom.is_empty() && !is_safe_hex_color(raw_custom) {
      return Err(AppError::new(
        error_code,
        format!("Section type \"{trimmed_id}\" has invalid hex customColor: \"{raw_custom}\"."),
      ));
    }

    let has_valid_token = is_valid_section_color_token(raw_token);
    let has_valid_hex = !raw_custom.is_empty() && is_safe_hex_color(raw_custom);
    if !has_valid_token && !has_valid_hex {
      return Err(AppError::new(
        error_code,
        format!(
          "Section type \"{trimmed_id}\" must specify a valid colorToken or safe hex customColor."
        ),
      ));
    }

    let custom_color = if raw_custom.is_empty() {
      None
    } else {
      Some(raw_custom.to_string())
    };
    normalized.push(SectionTypeDef {
      id: trimmed_id.to_string(),
      label: trimmed_label.to_string(),
      color_token: raw_token.to_string(),
      custom_color,
    });
  }

  Ok(normalized)
}

/// Load section type definitions from `paths.section_types_file`, materializing defaults on first
/// run or persisting migrations.
///
/// # Errors
/// Returns `SchemaTooNew` for a newer schema version, `CorruptData` for invalid JSON or invalid
/// entries, or `IoError` for filesystem failures.
///
/// # Side Effects
/// Reads `sectiontypes.json` and writes defaults when missing or the migrated file when upgraded.
pub fn load_section_types(paths: &DataPaths) -> AppResult<Vec<SectionTypeDef>> {
  match read_json::<Value, _>(&paths.section_types_file, |value| {
    migrate_json(value, CURRENT_SECTION_TYPES_VERSION, &[migrate_v0]).map(|(next, _)| next)
  }) {
    Ok(load) => {
      let raw_types = load.data.get("types").unwrap_or(&Value::Null);
      let normalized = normalize_section_types(raw_types, AppErrorCode::CorruptData)?;
      if load.migrated {
        let payload = SectionTypesFile {
          schema_version: CURRENT_SECTION_TYPES_VERSION,
          types: normalized.clone(),
        };
        write_json_atomic(&paths.section_types_file, &payload, SELF_WRITE_TTL)?;
      }
      Ok(normalized)
    }
    Err(err) if err.code == AppErrorCode::NotFound => {
      let defaults = default_section_types();
      let payload = SectionTypesFile {
        schema_version: CURRENT_SECTION_TYPES_VERSION,
        types: defaults.clone(),
      };
      write_json_atomic(&paths.section_types_file, &payload, SELF_WRITE_TTL)?;
      Ok(defaults)
    }
    Err(err) => Err(err),
  }
}

/// Validate, normalize, and atomically persist section type definitions to `paths.section_types_file`.
///
/// # Errors
/// Returns `InvalidInput` when validation fails or `IoError` when writing fails.
///
/// # Side Effects
/// Atomically writes `sectiontypes.json` on disk.
pub fn save_section_types(
  paths: &DataPaths,
  types: &[SectionTypeDef],
) -> AppResult<Vec<SectionTypeDef>> {
  let raw = serde_json::to_value(types).map_err(|err| {
    AppError::new(
      AppErrorCode::InvalidInput,
      format!("Failed to serialize section types: {err}"),
    )
  })?;
  let normalized = normalize_section_types(&raw, AppErrorCode::InvalidInput)?;
  let payload = SectionTypesFile {
    schema_version: CURRENT_SECTION_TYPES_VERSION,
    types: normalized.clone(),
  };
  write_json_atomic(&paths.section_types_file, &payload, SELF_WRITE_TTL)?;
  Ok(normalized)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
  use super::*;
  use presenting_infra::paths::resolve_data_paths;
  use serde_json::json;

  const B: &str = "\u{feff}";
  const N: &str = "\u{85}";

  fn save(extra: Value) -> AppResult<Value> {
    let dir = tempfile::tempdir().unwrap();
    let paths = resolve_data_paths(dir.path(), None).unwrap();
    let mut def = json!({"id":"verse","label":"Verse","colorToken":"--section-verse"});
    for (key, value) in extra.as_object().unwrap() {
      def[key] = value.clone();
    }
    let types = serde_json::from_value::<Vec<SectionTypeDef>>(json!([def])).unwrap();
    save_section_types(&paths, &types).map(|saved| serde_json::to_value(saved).unwrap())
  }

  fn v(id: &str, label: &str) -> Value {
    json!([{"id":id,"label":label,"colorToken":"--section-verse"}])
  }

  fn err_msg(extra: Value) -> String {
    save(extra).unwrap_err().message
  }

  #[test]
  fn trimq_section_ids_labels() {
    assert_eq!(
      save(json!({"id": format!("{B}verse{B}")})).unwrap(),
      v("verse", "Verse")
    );
    assert_eq!(
      save(json!({"id": format!("{N}verse")})).unwrap(),
      v(&format!("{N}verse"), "Verse")
    );
    assert_eq!(save(json!({"id": N})).unwrap(), v(N, "Verse"));
    assert_eq!(
      err_msg(json!({"id": B})),
      "Section type at index 0 must have a non-empty id."
    );
    assert_eq!(
      err_msg(json!({"label": B})),
      "Section type \"verse\" must have a non-empty label."
    );
    assert_eq!(save(json!({"label": N})).unwrap(), v("verse", N));
    assert_eq!(
      save(json!({"label": format!("{B}Verse{B}")})).unwrap(),
      v("verse", "Verse")
    );
  }

  #[test]
  fn trimq_section_colors() {
    assert_eq!(
      save(json!({"colorToken": format!("{B}--section-verse{B}")})).unwrap(),
      v("verse", "Verse")
    );
    assert_eq!(
      err_msg(json!({"colorToken": format!("{N}--section-verse")})),
      format!("Section type \"verse\" has invalid colorToken: \"{N}--section-verse\".")
    );
    assert_eq!(
      err_msg(json!({"colorToken": B})),
      "Section type \"verse\" must specify a valid colorToken or safe hex customColor."
    );
    assert_eq!(
      err_msg(json!({"colorToken": N})),
      format!("Section type \"verse\" has invalid colorToken: \"{N}\".")
    );
    assert_eq!(
      save(json!({"colorToken": "", "customColor": format!("{B}#aabbcc{B}")})).unwrap(),
      json!([{"id":"verse","label":"Verse","colorToken":"","customColor":"#aabbcc"}])
    );
    assert_eq!(
      err_msg(json!({"colorToken": "", "customColor": format!("{N}#aabbcc")})),
      format!("Section type \"verse\" has invalid hex customColor: \"{N}#aabbcc\".")
    );
    assert_eq!(
      err_msg(json!({"colorToken": "", "customColor": B})),
      "Section type \"verse\" must specify a valid colorToken or safe hex customColor."
    );
    assert_eq!(
      err_msg(json!({"colorToken": "", "customColor": N})),
      format!("Section type \"verse\" has invalid hex customColor: \"{N}\".")
    );
  }
}
