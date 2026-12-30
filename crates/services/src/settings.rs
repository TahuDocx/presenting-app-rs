//! services::settings -- Validate, deep-merge, and persist partial machine and library settings patches.
//! Layer: services  Rank: 2  (imports presenting_core::settings, screens, shortcuts, timer_names, presenting_infra::config, paths)
//! Invariant: Invalid patches fail with `InvalidInput` before any disk write; `schemaVersion` is pinned to the current version.

use std::path::Path;

use presenting_core::js_text::js_trim;
use presenting_core::portable_paths::{hydrate_media_ref_to_url, to_portable_media_ref};
use presenting_core::screens::{
  SCREEN_NAME_MAX_LENGTH, background_of, is_extra_screen_id, normalize_screen_name,
};
use presenting_core::settings::{
  EmptyBackground, LibrarySettings, MachineSettings, ScreenBackground, ScreenSettings,
};
use presenting_core::shortcuts::normalize_clicker_keys;
use presenting_core::timer_names::{TIMER_NAME_MAX_LENGTH, normalize_timer_name};
use presenting_core::{AppError, AppErrorCode, AppResult};
use presenting_infra::config::{save_library_settings, save_machine_settings};
use presenting_infra::paths::{DataPaths, resolve_data_paths};
use serde_json::{Map, Value, json};

/// React `MachinePatchResult`.
#[derive(Debug, Clone, PartialEq)]
pub struct MachinePatchResult {
  /// Updated machine settings after validation and merge.
  pub machine: MachineSettings,
  /// Data paths resolved against the updated `library_folder`.
  pub paths: DataPaths,
}

fn invalid_input(message: impl Into<String>) -> AppError {
  AppError::new(AppErrorCode::InvalidInput, message)
}

fn assert_integer_range(value: &Value, min: f64, max: f64, message: &str) -> AppResult<()> {
  let Some(num) = value.as_f64() else {
    return Err(invalid_input(message));
  };
  if !num.is_finite() || num.fract() != 0.0 || num < min || num > max {
    return Err(invalid_input(message));
  }
  Ok(())
}

fn assert_finite_range(value: &Value, min: f64, max: f64, message: &str) -> AppResult<()> {
  let Some(num) = value.as_f64() else {
    return Err(invalid_input(message));
  };
  if !num.is_finite() || num < min || num > max {
    return Err(invalid_input(message));
  }
  Ok(())
}

fn assert_enum(value: &Value, valid: &[&str], message: &str) -> AppResult<()> {
  let Some(s) = value.as_str() else {
    return Err(invalid_input(message));
  };
  if !valid.contains(&s) {
    return Err(invalid_input(message));
  }
  Ok(())
}

fn is_js_truthy(value: &Value) -> bool {
  match value {
    Value::Null => false,
    Value::Bool(b) => *b,
    Value::Number(n) => n.as_f64().is_some_and(|x| x != 0.0 && !x.is_nan()),
    Value::String(s) => !s.is_empty(),
    Value::Array(_) | Value::Object(_) => true,
  }
}

fn merge_key_object(base: &mut Map<String, Value>, key: &str, patch_value: &Value) {
  if let (Some(Value::Object(current_obj)), Some(patch_obj)) =
    (base.get_mut(key), patch_value.as_object())
  {
    for (sub_key, sub_value) in patch_obj {
      current_obj.insert(sub_key.clone(), sub_value.clone());
    }
  } else {
    base.insert(key.to_string(), patch_value.clone());
  }
}

/// Resolve portable `media/<rel>` references in `settings` (`logoMedia`, `emptyBackground`) to runtime `media://` URLs.
#[must_use]
pub fn hydrate_library_settings(
  paths: &DataPaths,
  mut settings: LibrarySettings,
) -> LibrarySettings {
  let lib_dir = paths.library_dir.to_string_lossy();
  if let Some(logo) = settings.logo_media.as_deref() {
    settings.logo_media = Some(hydrate_media_ref_to_url(logo, &lib_dir));
  }
  if let EmptyBackground::Media { media } = &mut settings.empty_background
    && let Some(src) = media.get("src").and_then(Value::as_str).map(str::to_string)
  {
    media["src"] = Value::String(hydrate_media_ref_to_url(&src, &lib_dir));
  }
  settings
}

/// Resolve the portable `media/<rel>` backgrounds of the outputs in `settings` to runtime `media://` URLs.
#[must_use]
pub fn hydrate_machine_settings(
  paths: &DataPaths,
  mut settings: MachineSettings,
) -> MachineSettings {
  let lib_dir = paths.library_dir.to_string_lossy();
  map_screen_sources(&mut settings, |src| hydrate_media_ref_to_url(src, &lib_dir));
  settings
}

/// Replace the address of every picture and video behind an output by what `change` makes of it.
fn map_screen_sources(settings: &mut MachineSettings, change: impl Fn(&str) -> String) {
  for screen in &mut settings.screens {
    if let Some(ScreenBackground::Media { media }) = &mut screen.background
      && let Some(src) = media.get("src").and_then(Value::as_str).map(&change)
    {
      media["src"] = Value::String(src);
    }
  }
}

/// Check the extra outputs of a patch: ids, names, template, background and safe area.
fn assert_screens(value: &Value) -> AppResult<()> {
  let screens: Vec<ScreenSettings> = serde_json::from_value(value.clone())
    .map_err(|err| invalid_input("Invalid settings patch.").with_detail(err.to_string()))?;
  for (index, screen) in screens.iter().enumerate() {
    let is_known = screens[..index].iter().any(|before| before.id == screen.id);
    if is_known || !is_extra_screen_id(&screen.id) {
      return Err(invalid_input(
        "The outputs need ids of their own, from output-2 on.",
      ));
    }
    if screen.name.is_empty() || normalize_screen_name(&screen.name) != screen.name {
      return Err(invalid_input(format!(
        "The name of an output must be 1 to {SCREEN_NAME_MAX_LENGTH} characters."
      )));
    }
    if let Some(safe_area_pct) = screen.safe_area_pct {
      assert_safe_area(&Value::from(safe_area_pct))?;
    }
    let template = screen.template_id.as_deref();
    if template.is_some_and(|id| js_trim(id).is_empty()) {
      return Err(invalid_input(
        "The template of an output must be a non-empty id.",
      ));
    }
    let is_media = matches!(screen.background, Some(ScreenBackground::Media { .. }));
    let spec = background_of(screen).flatten();
    if is_media && spec.is_none_or(|spec| spec.src.is_empty()) {
      return Err(invalid_input(
        "The background of an output must be a picture or video.",
      ));
    }
  }
  Ok(())
}

fn assert_safe_area(value: &Value) -> AppResult<()> {
  assert_finite_range(value, 0.0, 15.0, "Safe area must be between 0% and 15%.")
}

/// Convert in-folder media references in `settings` to portable `media/<rel>` before writing to disk.
fn dehydrate_library_settings(paths: &DataPaths, mut settings: LibrarySettings) -> LibrarySettings {
  let lib_dir = paths.library_dir.to_string_lossy();
  if let Some(logo) = settings.logo_media.as_deref() {
    settings.logo_media = Some(to_portable_media_ref(logo, &lib_dir));
  }
  if let EmptyBackground::Media { media } = &mut settings.empty_background
    && let Some(src) = media.get("src").and_then(Value::as_str).map(str::to_string)
  {
    media["src"] = Value::String(to_portable_media_ref(&src, &lib_dir));
  }
  settings
}

/// Validate, deep-merge, and persist a partial machine settings update.
///
/// `patch` is a JSON object holding only the changed keys (camelCase, like React's `Partial`).
///
/// # Errors
/// Returns `InvalidInput` when a patched field fails validation or deserialization,
/// or an infra error if writing `settings.machine.json` fails.
pub fn update_machine_settings(
  app_data_dir: &Path,
  current: &MachineSettings,
  patch: &serde_json::Value,
) -> AppResult<MachinePatchResult> {
  let Some(patch_obj) = patch.as_object() else {
    return Err(invalid_input("Invalid settings patch."));
  };

  if let Some(remote_port) = patch_obj
    .get("remote")
    .and_then(Value::as_object)
    .and_then(|remote| remote.get("port"))
  {
    assert_integer_range(
      remote_port,
      1.0,
      65535.0,
      "Remote port must be between 1 and 65535.",
    )?;
  }
  if let Some(pin_length) = patch_obj.get("pinLength") {
    assert_integer_range(pin_length, 4.0, 8.0, "PIN length must be between 4 and 8.")?;
  }
  if let Some(safe_area_pct) = patch_obj.get("safeAreaPct") {
    assert_safe_area(safe_area_pct)?;
  }
  if let Some(screens) = patch_obj.get("screens") {
    assert_screens(screens)?;
  }

  let mut next_val = serde_json::to_value(current)
    .map_err(|err| invalid_input("Invalid settings patch.").with_detail(err.to_string()))?;
  let Some(next_obj) = next_val.as_object_mut() else {
    return Err(invalid_input("Invalid settings patch."));
  };

  for (key, value) in patch_obj {
    if key == "remote" || key == "workspaceLayout" {
      merge_key_object(next_obj, key, value);
    } else {
      next_obj.insert(key.clone(), value.clone());
    }
  }
  next_obj.insert(
    "schemaVersion".to_string(),
    Value::from(current.schema_version),
  );

  let mut next_machine: MachineSettings = serde_json::from_value(next_val)
    .map_err(|err| invalid_input("Invalid settings patch.").with_detail(err.to_string()))?;

  // The backgrounds in Media move with the library, so the file holds their places inside it.
  let old_paths = resolve_data_paths(app_data_dir, current.library_folder.as_deref())?;
  let old_dir = old_paths.library_dir.to_string_lossy();
  map_screen_sources(&mut next_machine, |src| {
    to_portable_media_ref(src, &old_dir)
  });
  let next_paths = resolve_data_paths(app_data_dir, next_machine.library_folder.as_deref())?;
  save_machine_settings(app_data_dir, &next_machine)?;

  Ok(MachinePatchResult {
    machine: hydrate_machine_settings(&next_paths, next_machine),
    paths: next_paths,
  })
}

/// Validate, deep-merge, and persist a partial portable library settings update.
///
/// `patch` is a JSON object holding only the changed keys (camelCase, like React's `Partial`).
///
/// # Errors
/// Returns `InvalidInput` when a patched field fails validation or deserialization,
/// or an infra error if writing `settings.library.json` fails.
pub fn update_library_settings(
  paths: &DataPaths,
  current: &LibrarySettings,
  patch: &serde_json::Value,
) -> AppResult<LibrarySettings> {
  let Some(patch_obj) = patch.as_object() else {
    return Err(invalid_input("Invalid settings patch."));
  };

  if let Some(value) = patch_obj.get("maxLinesPerSlide") {
    assert_integer_range(
      value,
      1.0,
      16.0,
      "Max lines per slide must be between 1 and 16.",
    )?;
  }
  if let Some(value) = patch_obj.get("versesPerSlide") {
    assert_integer_range(
      value,
      1.0,
      10.0,
      "Verses per slide must be between 1 and 10.",
    )?;
  }
  if let Some(value) = patch_obj.get("autoShrinkMinPt") {
    assert_finite_range(
      value,
      8.0,
      72.0,
      "Auto-shrink minimum size must be between 8 and 72 pt.",
    )?;
  }
  if let Some(value) = patch_obj.get("autosaveIntervalMs") {
    assert_integer_range(
      value,
      250.0,
      60000.0,
      "Autosave interval must be between 250 ms and 60000 ms.",
    )?;
  }
  if let Some(value) = patch_obj.get("backupKeepN") {
    assert_integer_range(
      value,
      1.0,
      100.0,
      "Backup retention count must be between 1 and 100.",
    )?;
  }
  if let Some(value) = patch_obj.get("backgroundPriority") {
    assert_enum(
      value,
      &["slide", "media"],
      "Background priority must be slide or media.",
    )?;
  }
  if let Some(value) = patch_obj.get("initialOutput") {
    assert_enum(
      value,
      &["black", "logo"],
      "Initial output mode must be black or logo.",
    )?;
  }
  if let Some(value) = patch_obj.get("endOfDeckAction") {
    assert_enum(
      value,
      &["clear", "advance", "stop"],
      "End of deck action must be clear, advance, or stop.",
    )?;
  }
  if let Some(value) = patch_obj.get("crossItemNext") {
    assert_enum(
      value,
      &["nextItem", "blank"],
      "Cross-item next preview must be nextItem or blank.",
    )?;
  }
  if let Some(value) = patch_obj.get("defaultSongEmptySlide") {
    assert_enum(
      value,
      &["none", "start", "end", "both"],
      "Default song empty slide must be none, start, end, or both.",
    )?;
  }
  if let Some(value) = patch_obj.get("mediaClickBehavior") {
    assert_enum(
      value,
      &["singlePreviewDoubleShow", "singleClickShow"],
      "Media click behavior must be singlePreviewDoubleShow or singleClickShow.",
    )?;
  }

  if let Some(templates) = patch_obj.get("defaultTemplates").and_then(Value::as_object) {
    for (key, template_id) in templates {
      let valid = template_id
        .as_str()
        .is_some_and(|id| !js_trim(id).is_empty());
      if !valid {
        return Err(invalid_input(format!(
          "Default template for {key} must be a non-empty id."
        )));
      }
    }
  }

  if let Some(timer_names) = patch_obj.get("timerNames").and_then(Value::as_object) {
    for (timer_id, name) in timer_names {
      let valid = name
        .as_str()
        .is_some_and(|text| !text.is_empty() && normalize_timer_name(text) == text);
      if !valid {
        return Err(invalid_input(format!(
          "Name for {timer_id} must be 1 to {TIMER_NAME_MAX_LENGTH} characters."
        )));
      }
    }
  }

  let next_clicker = match patch_obj.get("clickerRejection") {
    Some(Value::Object(clicker_obj)) => {
      let enabled = clicker_obj.get("enabled").is_some_and(is_js_truthy);
      let raw_keys: Vec<String> = match clicker_obj.get("keys") {
        Some(Value::Array(items)) => items
          .iter()
          .filter_map(Value::as_str)
          .map(str::to_string)
          .collect(),
        _ => current.clicker_rejection.keys.clone(),
      };
      json!({
        "enabled": enabled,
        "keys": normalize_clicker_keys(&raw_keys)
      })
    }
    _ => json!({
      "enabled": current.clicker_rejection.enabled,
      "keys": current.clicker_rejection.keys
    }),
  };

  let mut next_val = serde_json::to_value(current)
    .map_err(|err| invalid_input("Invalid settings patch.").with_detail(err.to_string()))?;
  let Some(next_obj) = next_val.as_object_mut() else {
    return Err(invalid_input("Invalid settings patch."));
  };

  for (key, value) in patch_obj {
    if key == "defaultTemplates" {
      merge_key_object(next_obj, key, value);
    } else {
      next_obj.insert(key.clone(), value.clone());
    }
  }
  next_obj.insert("clickerRejection".to_string(), next_clicker);
  next_obj.insert(
    "schemaVersion".to_string(),
    Value::from(current.schema_version),
  );

  let next_library: LibrarySettings = serde_json::from_value(next_val)
    .map_err(|err| invalid_input("Invalid settings patch.").with_detail(err.to_string()))?;

  let on_disk = dehydrate_library_settings(paths, next_library.clone());
  save_library_settings(paths, &on_disk)?;
  Ok(hydrate_library_settings(paths, on_disk))
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
  use super::*;
  use tempfile::tempdir;

  const B: &str = "\u{feff}";
  const N: &str = "\u{85}";

  fn set_song_template(v: &str) -> AppResult<LibrarySettings> {
    let dir = tempdir().unwrap();
    let paths = resolve_data_paths(dir.path(), None).unwrap();
    update_library_settings(
      &paths,
      &LibrarySettings::default(),
      &json!({"defaultTemplates": {"song": v}}),
    )
  }

  #[test]
  fn trims_settings_default_template() {
    for v in [B, " ", ""] {
      let err = set_song_template(v).unwrap_err();
      assert_eq!(
        err.message,
        "Default template for song must be a non-empty id."
      );
    }
    assert!(set_song_template(N).is_ok());
    assert!(set_song_template(&format!("{B}x")).is_ok());
  }
}
