//! presenting_services::templates -- Built-in templates, v0 migration, validation, seed, list, and read.
//! Layer: services  Rank: 2  (imports presenting_core, presenting_infra; never ui, remote-server, or app)
//! Invariant: On-disk JSON stays byte-compatible with presenting-app (`camelCase`, `schemaVersion`).

use std::cmp::Ordering;
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use presenting_core::js_text::js_trim;
use presenting_core::library_types::{CorruptFileSummary, TemplateListResult};
use presenting_core::migrate::{MigrateOutcome, migrate_json};
use presenting_core::portable_paths::{hydrate_media_ref_to_url, to_portable_media_ref};
use presenting_core::slug::{allocate_unique_slug, slugify_ascii};
use presenting_core::types::{Template, default_template};
use presenting_core::{AppError, AppErrorCode, AppResult};
use presenting_infra::json::{SELF_WRITE_TTL, read_json, write_json_atomic};
use serde_json::{Map, Value, json};

/// Current on-disk schema version for template JSON files.
pub const CURRENT_TEMPLATE_SCHEMA_VERSION: u32 = 1;

const BUILT_IN_JSON: &str = include_str!("templates_builtin.json");

const VALID_ELEMENT_TYPES: &[&str] = &[
  "content",
  "text",
  "copyright",
  "image",
  "shape",
  "media",
  "timer",
];

fn is_valid_element_type(kind: &str) -> bool {
  VALID_ELEMENT_TYPES.contains(&kind)
}

fn is_safe_template_id_pattern(id: &str) -> bool {
  let mut chars = id.chars();
  let Some(first) = chars.next() else {
    return false;
  };
  if !(first.is_ascii_lowercase() || first.is_ascii_digit()) {
    return false;
  }
  chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

fn finite_number(value: Option<&Value>) -> Option<Value> {
  let n = value?.as_number()?;
  if n.as_f64().is_some_and(f64::is_finite) {
    Some(Value::Number(n.clone()))
  } else {
    None
  }
}

fn positive_finite_number(value: Option<&Value>) -> Option<Value> {
  let n = value?.as_number()?;
  if n.as_f64().is_some_and(|x| x.is_finite() && x > 0.0) {
    Some(Value::Number(n.clone()))
  } else {
    None
  }
}

fn normalize_element_for_migration(raw: &Value, idx: usize) -> Value {
  let empty = Map::new();
  let obj = raw.as_object().unwrap_or(&empty);

  let id = obj
    .get("id")
    .and_then(Value::as_str)
    .map(js_trim)
    .filter(|s| !s.is_empty())
    .map_or_else(|| format!("el-{}", idx + 1), str::to_string);

  let element_type = obj
    .get("type")
    .and_then(Value::as_str)
    .filter(|t| is_valid_element_type(t))
    .unwrap_or("content");

  let mut out = Map::new();
  out.insert("id".to_string(), Value::String(id));
  out.insert("type".to_string(), Value::String(element_type.to_string()));
  out.insert(
    "x".to_string(),
    finite_number(obj.get("x")).unwrap_or_else(|| json!(0.08)),
  );
  out.insert(
    "y".to_string(),
    finite_number(obj.get("y")).unwrap_or_else(|| json!(0.14)),
  );
  out.insert(
    "w".to_string(),
    positive_finite_number(obj.get("w")).unwrap_or_else(|| json!(0.84)),
  );
  out.insert(
    "h".to_string(),
    positive_finite_number(obj.get("h")).unwrap_or_else(|| json!(0.72)),
  );
  out.insert(
    "z".to_string(),
    finite_number(obj.get("z")).unwrap_or_else(|| json!(idx + 1)),
  );

  if let Some(rotation) = finite_number(obj.get("rotation")) {
    out.insert("rotation".to_string(), rotation);
  }
  if let Some(opacity) = finite_number(obj.get("opacity")) {
    out.insert("opacity".to_string(), opacity);
  }
  if let Some(fill) = obj.get("fill").and_then(Value::as_str) {
    out.insert("fill".to_string(), Value::String(fill.to_string()));
  }
  if let Some(stroke) = obj.get("stroke").and_then(Value::as_str) {
    out.insert("stroke".to_string(), Value::String(stroke.to_string()));
  }
  if let Some(radius) = finite_number(obj.get("radius")) {
    out.insert("radius".to_string(), radius);
  }
  if let Some(src) = obj.get("src").and_then(Value::as_str) {
    out.insert("src".to_string(), Value::String(src.to_string()));
  }
  if let Some(is_bg) = obj.get("isBackground").and_then(Value::as_bool) {
    out.insert("isBackground".to_string(), Value::Bool(is_bg));
  }
  if let Some(text) = obj.get("text").and_then(Value::as_str) {
    out.insert("text".to_string(), Value::String(text.to_string()));
  }

  let style = obj
    .get("style")
    .and_then(Value::as_object)
    .cloned()
    .map_or_else(|| Value::Object(Map::new()), Value::Object);
  out.insert("style".to_string(), style);

  Value::Object(out)
}

fn hydrate_template_media(template: &mut Template, templates_dir: &Path) {
  let Some(lib_dir) = templates_dir.parent() else {
    return;
  };
  let lib_str = lib_dir.to_string_lossy();
  for element in &mut template.elements {
    if let Some(src) = element.src.as_deref() {
      element.src = Some(hydrate_media_ref_to_url(src, &lib_str));
    }
  }
}

fn dehydrate_template_media(template: &Template, templates_dir: &Path) -> Template {
  let Some(lib_dir) = templates_dir.parent() else {
    return template.clone();
  };
  let lib_str = lib_dir.to_string_lossy();
  let mut out = template.clone();
  for element in &mut out.elements {
    if let Some(src) = element.src.as_deref() {
      element.src = Some(to_portable_media_ref(src, &lib_str));
    }
  }
  out
}

fn read_and_migrate_template(file_path: &Path, fallback_id: &str) -> AppResult<(Template, bool)> {
  let mut migrated = false;
  let loaded = read_json::<Value, _>(file_path, |raw| {
    let (val, outcome) =
      migrate_json(raw, CURRENT_TEMPLATE_SCHEMA_VERSION, &[migrate_template_v0])?;
    migrated = matches!(outcome, MigrateOutcome::Migrated { .. });
    Ok(val)
  })?;

  let mut data = loaded.data;
  if let Some(obj) = data.as_object_mut() {
    let has_non_empty_id = obj
      .get("id")
      .and_then(Value::as_str)
      .is_some_and(|s| !s.is_empty());
    if !has_non_empty_id {
      obj.insert("id".to_string(), Value::String(fallback_id.to_string()));
    }
  }

  let mut template = validate_and_normalize_template(&data)?;
  if let Some(templates_dir) = file_path.parent() {
    hydrate_template_media(&mut template, templates_dir);
  }
  Ok((template, migrated))
}

fn io_error(message: String, err: &std::io::Error) -> AppError {
  AppError::new(AppErrorCode::IoError, message).with_detail(err.to_string())
}

/// The 5 React built-ins (`default-song` first); falls back to `[default_template()]` if the JSON breaks.
#[must_use]
pub fn built_in_templates() -> Vec<Template> {
  serde_json::from_str::<Vec<Template>>(BUILT_IN_JSON)
    .ok()
    .filter(|list| !list.is_empty())
    .unwrap_or_else(|| vec![default_template()])
}

/// Trimmed id if it matches `^[a-z0-9][a-z0-9-]*$`, else `InvalidInput` `Invalid template id "<id>".`
///
/// # Errors
/// Returns `InvalidInput` if `template_id` does not match the safe pattern.
pub fn assert_safe_template_id(template_id: &str) -> AppResult<String> {
  let trimmed = js_trim(template_id);
  if !is_safe_template_id_pattern(trimmed) {
    return Err(AppError::new(
      AppErrorCode::InvalidInput,
      format!("Invalid template id \"{template_id}\"."),
    ));
  }
  Ok(trimmed.to_string())
}

/// Resolve `<templates_dir>/<id>.json` after validating `template_id`.
///
/// # Errors
/// Returns `InvalidInput` if `template_id` fails `assert_safe_template_id`.
pub fn resolve_template_path(templates_dir: &Path, template_id: &str) -> AppResult<PathBuf> {
  let safe_id = assert_safe_template_id(template_id)?;
  Ok(templates_dir.join(format!("{safe_id}.json")))
}

/// React `TEMPLATE_MIGRATORS[0]` (with `normalizeElementForMigration`) on raw JSON.
///
/// # Errors
/// Returns `CorruptData` if `data` is not a JSON object.
pub fn migrate_template_v0(mut data: serde_json::Value) -> AppResult<serde_json::Value> {
  let Some(obj) = data.as_object_mut() else {
    return Err(AppError::new(
      AppErrorCode::CorruptData,
      "Expected a JSON object for template migration.",
    ));
  };

  let transition_type = obj
    .get("transition")
    .and_then(Value::as_object)
    .and_then(|t| t.get("type"))
    .and_then(Value::as_str)
    .filter(|t| *t == "none")
    .unwrap_or("fade")
    .to_string();

  let transition_ms = obj
    .get("transition")
    .and_then(Value::as_object)
    .and_then(|t| t.get("durationMs"))
    .and_then(Value::as_number)
    .filter(|n| n.as_f64().is_some_and(|x| x.is_finite() && x >= 0.0))
    .map_or_else(|| json!(300), |n| Value::Number(n.clone()));

  let elements = match obj.get("elements").and_then(Value::as_array) {
    Some(raw_elements) => Value::Array(
      raw_elements
        .iter()
        .enumerate()
        .map(|(idx, el)| normalize_element_for_migration(el, idx))
        .collect(),
    ),
    None => serde_json::to_value(default_template().elements).map_err(|err| {
      AppError::new(
        AppErrorCode::CorruptData,
        "Failed to serialize default template elements.",
      )
      .with_detail(err.to_string())
    })?,
  };

  let id = obj
    .get("id")
    .and_then(Value::as_str)
    .map(js_trim)
    .filter(|s| !s.is_empty())
    .unwrap_or("template")
    .to_string();

  let name = obj
    .get("name")
    .and_then(Value::as_str)
    .map(js_trim)
    .filter(|s| !s.is_empty())
    .unwrap_or("Untitled Template")
    .to_string();

  obj.insert(
    "schemaVersion".to_string(),
    json!(CURRENT_TEMPLATE_SCHEMA_VERSION),
  );
  obj.insert("id".to_string(), Value::String(id));
  obj.insert("name".to_string(), Value::String(name));
  obj.insert(
    "transition".to_string(),
    json!({ "type": transition_type, "durationMs": transition_ms }),
  );
  obj.insert("elements".to_string(), elements);

  Ok(data)
}

/// React `validateAndNormalizeTemplate` on raw JSON (so bad types give `InvalidInput`, not a serde error).
///
/// # Errors
/// Returns `InvalidInput` if any field fails validation.
pub fn validate_and_normalize_template(input: &serde_json::Value) -> AppResult<Template> {
  let Some(obj) = input.as_object() else {
    return Err(AppError::new(
      AppErrorCode::InvalidInput,
      "Template must be a JSON object.",
    ));
  };

  let raw_id = obj.get("id").and_then(Value::as_str).unwrap_or("");
  let safe_id = assert_safe_template_id(raw_id)?;

  let name = obj
    .get("name")
    .and_then(Value::as_str)
    .map(js_trim)
    .unwrap_or("");
  if name.is_empty() {
    return Err(AppError::new(
      AppErrorCode::InvalidInput,
      "Template name cannot be empty.",
    ));
  }

  let transition = obj.get("transition").and_then(Value::as_object);
  let transition_type = transition
    .and_then(|t| t.get("type"))
    .and_then(Value::as_str);
  let duration_ms = transition
    .and_then(|t| t.get("durationMs"))
    .and_then(Value::as_f64);

  let (Some(valid_type), Some(valid_ms)) = (
    transition_type.filter(|t| *t == "none" || *t == "fade"),
    duration_ms.filter(|ms| ms.is_finite() && (0.0..=5000.0).contains(ms)),
  ) else {
    return Err(AppError::new(
      AppErrorCode::InvalidInput,
      "Template transition must be none/fade with 0..5000ms.",
    ));
  };

  let Some(raw_elements) = obj.get("elements").and_then(Value::as_array) else {
    return Err(AppError::new(
      AppErrorCode::InvalidInput,
      "Template elements must be an array.",
    ));
  };

  let mut normalized_elements = Vec::with_capacity(raw_elements.len());
  for (idx, raw_el) in raw_elements.iter().enumerate() {
    let Some(el_obj) = raw_el.as_object() else {
      return Err(AppError::new(
        AppErrorCode::InvalidInput,
        format!("Invalid element type at index {idx}."),
      ));
    };
    let Some(el_type) = el_obj.get("type").and_then(Value::as_str) else {
      return Err(AppError::new(
        AppErrorCode::InvalidInput,
        format!("Invalid element type at index {idx}."),
      ));
    };
    if !is_valid_element_type(el_type) {
      return Err(AppError::new(
        AppErrorCode::InvalidInput,
        format!("Invalid element type at index {idx}."),
      ));
    }

    let x = el_obj.get("x").and_then(Value::as_f64);
    let y = el_obj.get("y").and_then(Value::as_f64);
    let w = el_obj.get("w").and_then(Value::as_f64);
    let h = el_obj.get("h").and_then(Value::as_f64);
    let z = el_obj.get("z").and_then(Value::as_f64);

    let geom_ok = matches!((x, y, w, h, z), (Some(xv), Some(yv), Some(wv), Some(hv), Some(zv))
      if xv.is_finite() && yv.is_finite() && wv.is_finite() && hv.is_finite() && wv > 0.0 && hv > 0.0 && zv.is_finite());
    if !geom_ok {
      return Err(AppError::new(
        AppErrorCode::InvalidInput,
        format!("Invalid element geometry at index {idx}."),
      ));
    }

    let mut el_out = el_obj.clone();
    let el_id = el_obj
      .get("id")
      .and_then(Value::as_str)
      .map(js_trim)
      .filter(|s| !s.is_empty())
      .map_or_else(|| format!("el-{}", idx + 1), str::to_string);
    el_out.insert("id".to_string(), Value::String(el_id));

    let style = el_obj
      .get("style")
      .and_then(Value::as_object)
      .cloned()
      .map_or_else(|| Value::Object(Map::new()), Value::Object);
    el_out.insert("style".to_string(), style);

    normalized_elements.push(Value::Object(el_out));
  }

  let mut out = Map::new();
  out.insert(
    "schemaVersion".to_string(),
    json!(CURRENT_TEMPLATE_SCHEMA_VERSION),
  );
  out.insert("id".to_string(), Value::String(safe_id));
  out.insert("name".to_string(), Value::String(name.to_string()));
  if let Some(tags_arr) = obj.get("tags").and_then(Value::as_array) {
    let cleaned: Vec<Value> = tags_arr
      .iter()
      .filter_map(Value::as_str)
      .map(js_trim)
      .filter(|s| !s.is_empty())
      .map(|s| Value::String(s.to_string()))
      .collect();
    out.insert("tags".to_string(), Value::Array(cleaned));
  }
  if let Some(category) = obj
    .get("category")
    .and_then(Value::as_str)
    .map(js_trim)
    .filter(|s| !s.is_empty())
  {
    out.insert("category".to_string(), Value::String(category.to_string()));
  }
  out.insert(
    "transition".to_string(),
    json!({ "type": valid_type, "durationMs": valid_ms.round() }),
  );
  if let Some(show_verse_numbers) = obj.get("showVerseNumbers").and_then(Value::as_bool) {
    out.insert(
      "showVerseNumbers".to_string(),
      Value::Bool(show_verse_numbers),
    );
  }
  out.insert("elements".to_string(), Value::Array(normalized_elements));

  serde_json::from_value::<Template>(Value::Object(out)).map_err(|err| {
    AppError::new(
      AppErrorCode::InvalidInput,
      format!("Invalid template data: {err}"),
    )
  })
}

/// Seed the 5 built-in templates into `templates_dir` if it has no `.json` files.
///
/// # Errors
/// Returns `IoError` if the directory cannot be created, read, or written.
pub fn ensure_built_in_templates(templates_dir: &Path) -> AppResult<()> {
  fs::create_dir_all(templates_dir).map_err(|err| {
    io_error(
      format!(
        "Failed to create templates directory: {}",
        templates_dir.display()
      ),
      &err,
    )
  })?;

  let mut has_json = false;
  let entries = fs::read_dir(templates_dir).map_err(|err| {
    io_error(
      format!(
        "Failed to read templates directory: {}",
        templates_dir.display()
      ),
      &err,
    )
  })?;
  for entry_result in entries {
    let entry = entry_result.map_err(|err| {
      io_error(
        format!(
          "Failed to read templates directory: {}",
          templates_dir.display()
        ),
        &err,
      )
    })?;
    if entry
      .file_name()
      .to_string_lossy()
      .to_ascii_lowercase()
      .ends_with(".json")
    {
      has_json = true;
      break;
    }
  }

  if has_json {
    return Ok(());
  }

  for built_in in built_in_templates() {
    let file_path = resolve_template_path(templates_dir, &built_in.id)?;
    write_json_atomic(&file_path, &built_in, SELF_WRITE_TTL)?;
  }
  Ok(())
}

/// List all templates in `templates_dir`, migrating v0 files and flagging corrupt or too-new files.
///
/// # Errors
/// Returns `IoError` if `templates_dir` cannot be created or read.
pub fn list_templates(templates_dir: &Path) -> AppResult<TemplateListResult> {
  ensure_built_in_templates(templates_dir)?;

  let mut json_files = Vec::new();
  let entries = fs::read_dir(templates_dir).map_err(|err| {
    io_error(
      format!(
        "Failed to read templates directory: {}",
        templates_dir.display()
      ),
      &err,
    )
  })?;
  for entry_result in entries {
    let entry = entry_result.map_err(|err| {
      io_error(
        format!(
          "Failed to read templates directory: {}",
          templates_dir.display()
        ),
        &err,
      )
    })?;
    let file_name = entry.file_name().to_string_lossy().into_owned();
    if file_name.to_ascii_lowercase().ends_with(".json") {
      json_files.push(file_name);
    }
  }

  let mut templates = Vec::new();
  let mut corrupt = Vec::new();

  for file_name in json_files {
    let id_from_file = &file_name[..file_name.len() - ".json".len()];
    let file_path = templates_dir.join(&file_name);
    let outcome =
      read_and_migrate_template(&file_path, id_from_file).and_then(|(tpl, migrated)| {
        if migrated {
          write_json_atomic(&file_path, &tpl, SELF_WRITE_TTL)?;
        }
        Ok(tpl)
      });
    match outcome {
      Ok(tpl) => templates.push(tpl),
      Err(err) => corrupt.push(CorruptFileSummary {
        id: id_from_file.to_string(),
        file_name,
        message: err.message,
      }),
    }
  }

  templates.sort_by(|a, b| {
    let a_default = a.id == "default-song";
    let b_default = b.id == "default-song";
    match (a_default, b_default) {
      (true, false) => Ordering::Less,
      (false, true) => Ordering::Greater,
      _ => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
    }
  });

  Ok(TemplateListResult { templates, corrupt })
}

/// Read a single template by id, migrating older schema versions atomically when needed.
///
/// # Errors
/// Returns `InvalidInput`, `NotFound`, `IoError`, `CorruptData`, or `SchemaTooNew`.
pub fn read_template(templates_dir: &Path, template_id: &str) -> AppResult<Template> {
  let file_path = resolve_template_path(templates_dir, template_id)?;
  let (template, migrated) = read_and_migrate_template(&file_path, template_id)?;
  if migrated {
    write_json_atomic(&file_path, &template, SELF_WRITE_TTL)?;
  }
  Ok(template)
}

fn read_existing_template_ids(templates_dir: &Path) -> AppResult<HashSet<String>> {
  let mut ids = HashSet::new();
  let entries = fs::read_dir(templates_dir).map_err(|err| {
    io_error(
      format!(
        "Failed to read templates directory: {}",
        templates_dir.display()
      ),
      &err,
    )
  })?;
  for entry_result in entries {
    let entry = entry_result.map_err(|err| {
      io_error(
        format!(
          "Failed to read templates directory: {}",
          templates_dir.display()
        ),
        &err,
      )
    })?;
    let file_name = entry.file_name().to_string_lossy().into_owned();
    if file_name.to_ascii_lowercase().ends_with(".json") {
      ids.insert(file_name[..file_name.len() - ".json".len()].to_string());
    }
  }
  Ok(ids)
}

/// Validate and atomically save a template to `templates/<id>.json`.
///
/// If `template.id` is empty, derives a unique ASCII slug from `template.name`.
///
/// # Errors
/// Returns `InvalidInput`, `IoError`, or `CorruptData` if validation or persistence fails.
pub fn save_template(templates_dir: &Path, template: &Template) -> AppResult<Template> {
  fs::create_dir_all(templates_dir).map_err(|err| {
    io_error(
      format!(
        "Failed to create templates directory: {}",
        templates_dir.display()
      ),
      &err,
    )
  })?;

  let mut target_id = js_trim(&template.id).to_string();
  if target_id.is_empty() {
    let existing_ids = read_existing_template_ids(templates_dir)?;
    let name_or_default = if template.name.is_empty() {
      "template"
    } else {
      &template.name
    };
    let raw_slug = slugify_ascii(name_or_default);
    let base_slug = if raw_slug.is_empty() {
      "template"
    } else {
      &raw_slug
    };
    target_id = allocate_unique_slug(base_slug, &existing_ids);
  }

  let mut raw = serde_json::to_value(template).map_err(|err| {
    AppError::new(
      AppErrorCode::InvalidInput,
      format!("Invalid template data: {err}"),
    )
  })?;
  if let Some(obj) = raw.as_object_mut() {
    obj.insert("id".to_string(), Value::String(target_id));
  }

  let normalized = validate_and_normalize_template(&raw)?;
  let file_path = resolve_template_path(templates_dir, &normalized.id)?;
  let on_disk = dehydrate_template_media(&normalized, templates_dir);
  write_json_atomic(&file_path, &on_disk, SELF_WRITE_TTL)?;
  let mut hydrated = on_disk;
  hydrate_template_media(&mut hydrated, templates_dir);
  Ok(hydrated)
}

/// Duplicate an existing template with a collision-safe ASCII slug and `(Copy)` suffix.
///
/// # Errors
/// Returns `InvalidInput`, `NotFound`, `IoError`, `CorruptData`, or `SchemaTooNew`.
pub fn duplicate_template(templates_dir: &Path, source_id: &str) -> AppResult<Template> {
  let source = read_template(templates_dir, source_id)?;
  let existing_ids = read_existing_template_ids(templates_dir)?;
  let copy_id = allocate_unique_slug(&format!("{}-copy", source.id), &existing_ids);
  let mut copy = source.clone();
  copy.id = copy_id;
  copy.name = format!("{} (Copy)", source.name);
  save_template(templates_dir, &copy)
}

/// Delete a template JSON file while preventing deletion of the last remaining valid template.
///
/// # Errors
/// Returns `InvalidInput`, `NotFound`, or `IoError`.
pub fn delete_template(templates_dir: &Path, template_id: &str) -> AppResult<()> {
  let safe_id = assert_safe_template_id(template_id)?;
  let file_path = resolve_template_path(templates_dir, &safe_id)?;
  let listed = list_templates(templates_dir)?;
  let target_exists = listed.templates.iter().any(|item| item.id == safe_id);
  if !target_exists {
    return Err(AppError::new(
      AppErrorCode::NotFound,
      format!("Template \"{safe_id}\" was not found."),
    ));
  }
  if listed.templates.len() <= 1 {
    return Err(AppError::new(
      AppErrorCode::InvalidInput,
      "Cannot delete the last remaining template.",
    ));
  }
  fs::remove_file(&file_path).map_err(|err| {
    io_error(
      format!("Failed to delete template: {}", file_path.display()),
      &err,
    )
  })?;
  Ok(())
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
  use std::fs;

  use presenting_core::AppErrorCode;
  use presenting_core::types::{
    LayoutElement, TextAlign, TransitionKind, TransitionSpec, default_template,
  };
  use serde_json::{Value, json};
  use tempfile::tempdir;

  use super::*;

  const B: &str = "\u{feff}";
  const N: &str = "\u{85}";

  fn tpl_json(id: &str, name: &str, extra: Value) -> Value {
    let mut v = serde_json::to_value(default_template()).unwrap();
    let obj = v.as_object_mut().unwrap();
    obj.insert("id".to_string(), json!(id));
    obj.insert("name".to_string(), json!(name));
    for (k, val) in extra.as_object().unwrap() {
      obj.insert(k.clone(), val.clone());
    }
    v
  }

  fn tsum(
    t: &Template,
  ) -> (
    String,
    String,
    Option<Vec<String>>,
    Option<String>,
    Vec<String>,
  ) {
    (
      t.id.clone(),
      t.name.clone(),
      t.tags.clone(),
      t.category.clone(),
      t.elements.iter().map(|e| e.id.clone()).collect(),
    )
  }

  #[test]
  fn tpl_jstrim_ids() {
    let fresh = |id: &str| {
      let dir = tempdir().unwrap();
      let mut t = default_template();
      t.name = "My".to_string();
      t.id = id.to_string();
      save_template(dir.path(), &t).map(|s| s.id)
    };
    assert_eq!(fresh("lower").unwrap(), "lower");
    assert_eq!(fresh(&format!("{B}lower{B}")).unwrap(), "lower");
    assert!(fresh(&format!("{N}lower")).is_err());
    assert!(fresh(&format!("lower{N}")).is_err());
    assert_eq!(fresh(B).unwrap(), "my");
    assert_eq!(fresh("").unwrap(), "my");
  }

  #[test]
  fn tpl_jstrim_validate() {
    let err = validate_and_normalize_template(&tpl_json("x", B, json!({}))).unwrap_err();
    assert_eq!(err.message, "Template name cannot be empty.");

    let t = validate_and_normalize_template(&tpl_json("x", N, json!({}))).unwrap();
    assert_eq!(t.name, N);

    let t = validate_and_normalize_template(&tpl_json(
      "x",
      &format!("{B}Nm{B}"),
      json!({"tags": [format!("{B}a"), N, B], "category": format!("{B}cat{B}")}),
    ))
    .unwrap();
    assert_eq!(t.name, "Nm");
    assert_eq!(t.tags, Some(vec!["a".to_string(), N.to_string()]));
    assert_eq!(t.category.as_deref(), Some("cat"));

    let t = validate_and_normalize_template(&tpl_json("x", "N", json!({"category": B}))).unwrap();
    assert_eq!(t.category, None);

    let mut el = serde_json::to_value(&default_template().elements[0]).unwrap();
    let mut e1 = el.clone();
    e1["id"] = json!(B);
    el["id"] = json!(format!("{B}e{B}"));
    let mut e3 = el.clone();
    e3["id"] = json!(N);
    let t = validate_and_normalize_template(&tpl_json("x", "N", json!({"elements": [e1, el, e3]})))
      .unwrap();
    let ids: Vec<String> = t.elements.iter().map(|e| e.id.clone()).collect();
    assert_eq!(
      ids,
      vec!["el-1".to_string(), "e".to_string(), N.to_string()]
    );
    assert_eq!(tsum(&t).0, "x");
  }

  #[test]
  fn tpl_jstrim_read_v0() {
    let dir = tempdir().unwrap();
    let x = json!({
      "schemaVersion": 0,
      "id": format!("{B}x"),
      "name": format!("{B}Nm{B}"),
      "elements": [
        {"id": format!("{B}e1{B}"), "type": "content", "x": 0.1, "y": 0.1, "w": 0.5, "h": 0.5, "style": {}},
        {"id": N, "type": "content"}
      ]
    });
    fs::write(dir.path().join("x.json"), x.to_string()).unwrap();
    let t = read_template(dir.path(), "x").unwrap();
    assert_eq!(t.id, "x");
    assert_eq!(t.name, "Nm");
    let ids: Vec<String> = t.elements.iter().map(|e| e.id.clone()).collect();
    assert_eq!(ids, vec!["e1".to_string(), N.to_string()]);

    let y = json!({
      "schemaVersion": 0,
      "id": B,
      "name": B,
      "elements": [{"id": B}]
    });
    fs::write(dir.path().join("y.json"), y.to_string()).unwrap();
    let t = read_template(dir.path(), "y").unwrap();
    assert_eq!(t.id, "template");
    assert_eq!(t.name, "Untitled Template");
    let ids: Vec<String> = t.elements.iter().map(|e| e.id.clone()).collect();
    assert_eq!(ids, vec!["el-1".to_string()]);
  }

  #[test]
  fn tpl_read_seeds_5_builtins() {
    let dir = tempdir().unwrap();
    let templates_dir = dir.path().join("templates");

    let result = list_templates(&templates_dir).unwrap();
    assert!(result.corrupt.is_empty());
    let ids: Vec<&str> = result.templates.iter().map(|t| t.id.as_str()).collect();
    assert_eq!(
      ids,
      vec![
        "default-song",
        "lower-third",
        "default-scripture",
        "title-card",
        "top-half"
      ]
    );

    let top_half = result
      .templates
      .iter()
      .find(|t| t.id == "top-half")
      .unwrap();
    assert_eq!(top_half.name, "Top Half Centered");
    let content_el = &top_half.elements[0];
    assert_eq!(content_el.style.align, Some(TextAlign::Center));
    assert_eq!(content_el.style.stroke.as_deref(), Some("2px #000000"));
    assert!(content_el.y + content_el.h <= 0.5);
    assert!((content_el.y + content_el.h / 2.0 - 0.25).abs() < 1e-4);

    let mut entries: Vec<String> = fs::read_dir(&templates_dir)
      .unwrap()
      .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
      .collect();
    entries.sort();
    assert_eq!(
      entries,
      vec![
        "default-scripture.json",
        "default-song.json",
        "lower-third.json",
        "title-card.json",
        "top-half.json"
      ]
    );
  }

  #[test]
  fn tpl_read_builtins_equal_react() {
    let built_ins = built_in_templates();
    assert_eq!(built_ins.len(), 5);
    assert_eq!(built_ins[0], default_template());
    let expected: Vec<Template> = serde_json::from_str(BUILT_IN_JSON).unwrap();
    assert_eq!(built_ins, expected);
  }

  #[test]
  fn tpl_read_migrates_and_flags() {
    let dir = tempdir().unwrap();
    let templates_dir = dir.path().join("templates");
    fs::create_dir_all(&templates_dir).unwrap();

    fs::write(
      templates_dir.join("legacy-box.json"),
      serde_json::to_string(&json!({
        "schemaVersion": 0,
        "id": "legacy-box",
        "name": "Legacy Box",
        "elements": [
          {
            "id": "el-1",
            "type": "content",
            "x": 0.1,
            "y": 0.2,
            "w": 0.8,
            "h": 0.6,
            "z": 1,
            "style": { "fontSize": 56 }
          }
        ]
      }))
      .unwrap(),
    )
    .unwrap();
    fs::write(templates_dir.join("broken.json"), "{not-valid-json").unwrap();
    fs::write(
      templates_dir.join("future.json"),
      serde_json::to_string(&json!({
        "schemaVersion": 99,
        "id": "future",
        "name": "Future",
        "elements": []
      }))
      .unwrap(),
    )
    .unwrap();

    let listed = list_templates(&templates_dir).unwrap();
    assert_eq!(listed.templates.len(), 1);
    assert_eq!(listed.templates[0].id, "legacy-box");
    assert_eq!(listed.templates[0].schema_version, 1);
    assert_eq!(
      listed.templates[0].transition,
      TransitionSpec {
        transition_type: TransitionKind::Fade,
        duration_ms: 300.0
      }
    );

    let mut corrupt_names: Vec<&str> = listed
      .corrupt
      .iter()
      .map(|c| c.file_name.as_str())
      .collect();
    corrupt_names.sort();
    assert_eq!(corrupt_names, vec!["broken.json", "future.json"]);

    let disk_raw: Value =
      serde_json::from_str(&fs::read_to_string(templates_dir.join("legacy-box.json")).unwrap())
        .unwrap();
    assert_eq!(disk_raw["schemaVersion"], json!(1));
  }

  #[test]
  fn tpl_read_guards_and_messages() {
    let dir = tempdir().unwrap();
    let templates_dir = dir.path().join("templates");

    let err = read_template(&templates_dir, "../evil").unwrap_err();
    assert_eq!(err.code, AppErrorCode::InvalidInput);
    assert_eq!(err.message, "Invalid template id \"../evil\".");

    let bad_transition = validate_and_normalize_template(&json!({
      "schemaVersion": 1,
      "id": "valid-id",
      "name": "Good",
      "transition": { "type": "slide", "durationMs": 10 },
      "elements": []
    }))
    .unwrap_err();
    assert_eq!(bad_transition.code, AppErrorCode::InvalidInput);
    assert_eq!(
      bad_transition.message,
      "Template transition must be none/fade with 0..5000ms."
    );

    let bad_el_type = validate_and_normalize_template(&json!({
      "schemaVersion": 1,
      "id": "valid-id",
      "name": "Good",
      "transition": { "type": "fade", "durationMs": 300 },
      "elements": [
        { "id": "el-1", "type": "bogus", "x": 0, "y": 0, "w": 1, "h": 1, "z": 1, "style": {} }
      ]
    }))
    .unwrap_err();
    assert_eq!(bad_el_type.code, AppErrorCode::InvalidInput);
    assert_eq!(bad_el_type.message, "Invalid element type at index 0.");

    let bad_el_geom = validate_and_normalize_template(&json!({
      "schemaVersion": 1,
      "id": "valid-id",
      "name": "Good",
      "transition": { "type": "fade", "durationMs": 300 },
      "elements": [
        { "id": "el-1", "type": "content", "x": 0, "y": 0, "w": 0, "h": 1, "z": 1, "style": {} }
      ]
    }))
    .unwrap_err();
    assert_eq!(bad_el_geom.code, AppErrorCode::InvalidInput);
    assert_eq!(bad_el_geom.message, "Invalid element geometry at index 0.");

    let empty_name = validate_and_normalize_template(&json!({
      "schemaVersion": 1,
      "id": "valid-id",
      "name": "  ",
      "transition": { "type": "fade", "durationMs": 300 },
      "elements": []
    }))
    .unwrap_err();
    assert_eq!(empty_name.code, AppErrorCode::InvalidInput);
    assert_eq!(empty_name.message, "Template name cannot be empty.");
  }

  #[test]
  fn tpl_read_v0_element_defaults() {
    let migrated = migrate_template_v0(json!({
      "schemaVersion": 0,
      "elements": [{ "type": "zzz" }, 5]
    }))
    .unwrap();
    assert_eq!(migrated["id"], json!("template"));
    assert_eq!(migrated["name"], json!("Untitled Template"));
    assert_eq!(
      migrated["transition"],
      json!({ "type": "fade", "durationMs": 300 })
    );
    assert_eq!(
      migrated["elements"][0],
      json!({
        "id": "el-1",
        "type": "content",
        "x": 0.08,
        "y": 0.14,
        "w": 0.84,
        "h": 0.72,
        "z": 1,
        "style": {}
      })
    );
    assert_eq!(
      migrated["elements"][1],
      json!({
        "id": "el-2",
        "type": "content",
        "x": 0.08,
        "y": 0.14,
        "w": 0.84,
        "h": 0.72,
        "z": 2,
        "style": {}
      })
    );

    let missing_els = migrate_template_v0(json!({ "schemaVersion": 0 })).unwrap();
    let parsed_els: Vec<LayoutElement> =
      serde_json::from_value(missing_els["elements"].clone()).unwrap();
    assert_eq!(parsed_els, default_template().elements);
  }

  #[test]
  fn tpl_write_save_dup_delete_guards() {
    let dir = tempdir().unwrap();
    let templates_dir = dir.path().join("templates");
    list_templates(&templates_dir).unwrap();

    let custom: Template = serde_json::from_value(json!({
      "schemaVersion": 1,
      "id": "sermon-notes",
      "name": "Sermon Notes",
      "transition": { "type": "fade", "durationMs": 250 },
      "elements": [
        {
          "id": "el-content",
          "type": "content",
          "x": 0.06,
          "y": 0.12,
          "w": 0.88,
          "h": 0.76,
          "z": 1,
          "style": { "fontFamily": "Montserrat", "fontSize": 50, "color": "#FFFFFF", "align": "left" }
        }
      ]
    }))
    .unwrap();

    let saved = save_template(&templates_dir, &custom).unwrap();
    assert_eq!(saved.id, "sermon-notes");
    let reread = read_template(&templates_dir, "sermon-notes").unwrap();
    assert_eq!(reread.name, "Sermon Notes");

    let copy = duplicate_template(&templates_dir, "sermon-notes").unwrap();
    assert_eq!(copy.id, "sermon-notes-copy");
    assert_eq!(copy.name, "Sermon Notes (Copy)");

    delete_template(&templates_dir, &copy.id).unwrap();
    assert!(read_template(&templates_dir, &copy.id).is_err());

    assert!(read_template(&templates_dir, "../evil").is_err());
    assert!(delete_template(&templates_dir, "../evil").is_err());

    let remaining = list_templates(&templates_dir).unwrap();
    for item in &remaining.templates[1..] {
      delete_template(&templates_dir, &item.id).unwrap();
    }
    let err = delete_template(&templates_dir, &remaining.templates[0].id).unwrap_err();
    assert_eq!(err.code, AppErrorCode::InvalidInput);
    assert_eq!(err.message, "Cannot delete the last remaining template.");
  }

  #[test]
  fn tpl_write_slug_from_name() {
    let dir = tempdir().unwrap();
    let templates_dir = dir.path().join("templates");
    let mut tpl = default_template();
    tpl.id = String::new();
    tpl.name = "My Lower Third!".to_string();

    let first = save_template(&templates_dir, &tpl).unwrap();
    assert_eq!(first.id, "my-lower-third");
    let second = save_template(&templates_dir, &tpl).unwrap();
    assert_eq!(second.id, "my-lower-third-2");
  }

  #[test]
  fn tpl_write_delete_missing() {
    let dir = tempdir().unwrap();
    let templates_dir = dir.path().join("templates");
    list_templates(&templates_dir).unwrap();

    let err = delete_template(&templates_dir, "nope").unwrap_err();
    assert_eq!(err.code, AppErrorCode::NotFound);
    assert_eq!(err.message, "Template \"nope\" was not found.");
  }
}
