#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;

use presenting_core::AppErrorCode;
use presenting_core::shortcuts::{
  SHORTCUT_ACTION_IDS, ShortcutActionId, ShortcutArrowPreset, ShortcutsConfig,
  create_default_shortcuts_config,
};
use presenting_infra::paths::resolve_data_paths;
use presenting_services::shortcuts::{
  load_shortcuts, normalize_shortcuts_config, reset_shortcuts, save_shortcuts,
};
use serde_json::{Value, json};
use tempfile::tempdir;

fn def(preset: ShortcutArrowPreset) -> ShortcutsConfig {
  create_default_shortcuts_config(preset)
}

#[test]
fn shortcuts_file_first_load_defaults() {
  let dir = tempdir().unwrap();
  let paths = resolve_data_paths(dir.path(), None).unwrap();

  let loaded = load_shortcuts(&paths).unwrap();
  assert_eq!(loaded, def(ShortcutArrowPreset::LeftRight));

  let raw: Value =
    serde_json::from_str(&fs::read_to_string(&paths.shortcuts_file).unwrap()).unwrap();
  assert_eq!(raw["schemaVersion"], json!(1));
  assert_eq!(raw["arrowPreset"], json!("leftRight"));
  assert_eq!(raw["bindings"]["nextSlide"], json!(["Space", "ArrowRight"]));
}

#[test]
fn shortcuts_file_save_normalizes_and_round_trips() {
  let dir = tempdir().unwrap();
  let paths = resolve_data_paths(dir.path(), None).unwrap();

  let mut config = def(ShortcutArrowPreset::UpDown);
  config.bindings.insert(
    ShortcutActionId::NextSlide,
    vec![
      "space".to_string(),
      "ArrowDown".to_string(),
      "pagedown".to_string(),
      "Space".to_string(),
    ],
  );
  config.bindings.insert(
    ShortcutActionId::ToggleBlack,
    vec!["ctrl+b".to_string(), "alt+b".to_string()],
  );

  let saved = save_shortcuts(&paths, &config).unwrap();
  assert_eq!(saved.arrow_preset, ShortcutArrowPreset::UpDown);
  assert_eq!(
    saved.bindings[&ShortcutActionId::NextSlide],
    vec!["Space", "ArrowDown", "PageDown"]
  );
  assert_eq!(
    saved.bindings[&ShortcutActionId::ToggleBlack],
    vec!["Mod+B", "Alt+B"]
  );

  let reloaded = load_shortcuts(&paths).unwrap();
  assert_eq!(reloaded, saved);
}

#[test]
fn shortcuts_file_migrates_v0_and_backfills() {
  let dir = tempdir().unwrap();
  let paths = resolve_data_paths(dir.path(), None).unwrap();

  fs::create_dir_all(paths.shortcuts_file.parent().unwrap()).unwrap();
  fs::write(
    &paths.shortcuts_file,
    r#"{"schemaVersion":0,"arrowPreset":"leftRight","bindings":{"toggleBlack":["Alt+B"]}}"#,
  )
  .unwrap();

  let loaded = load_shortcuts(&paths).unwrap();
  assert_eq!(loaded.schema_version, 1);
  assert_eq!(
    loaded.bindings[&ShortcutActionId::ToggleBlack],
    vec!["Alt+B"]
  );
  assert_eq!(
    loaded.bindings[&ShortcutActionId::NextSlide],
    vec!["Space", "ArrowRight"]
  );
  assert_eq!(loaded.bindings[&ShortcutActionId::JumpSection9], vec!["9"]);

  let on_disk: Value =
    serde_json::from_str(&fs::read_to_string(&paths.shortcuts_file).unwrap()).unwrap();
  assert_eq!(on_disk["schemaVersion"], json!(1));
  assert_eq!(
    on_disk["bindings"]["nextSlide"],
    json!(["Space", "ArrowRight"])
  );
}

#[test]
fn shortcuts_file_rejects_invalid_without_writing() {
  let dir = tempdir().unwrap();
  let paths = resolve_data_paths(dir.path(), None).unwrap();

  let mut bad_preset = serde_json::to_value(def(ShortcutArrowPreset::LeftRight)).unwrap();
  bad_preset["arrowPreset"] = json!("sideways");
  let err = normalize_shortcuts_config(&bad_preset, AppErrorCode::InvalidInput).unwrap_err();
  assert_eq!(err.code, AppErrorCode::InvalidInput);

  let mut bad_binding = serde_json::to_value(def(ShortcutArrowPreset::LeftRight)).unwrap();
  bad_binding["bindings"]["nextSlide"] = json!("Space");
  let err = normalize_shortcuts_config(&bad_binding, AppErrorCode::InvalidInput).unwrap_err();
  assert_eq!(err.code, AppErrorCode::InvalidInput);

  let mut bad_shortcut = def(ShortcutArrowPreset::LeftRight);
  bad_shortcut.bindings.insert(
    ShortcutActionId::ToggleBlack,
    vec!["Mod+Banana".to_string()],
  );
  let err = save_shortcuts(&paths, &bad_shortcut).unwrap_err();
  assert_eq!(err.code, AppErrorCode::InvalidInput);

  assert!(!paths.shortcuts_file.exists());
}

#[test]
fn shortcuts_file_rejects_corrupt() {
  let dir = tempdir().unwrap();
  let paths = resolve_data_paths(dir.path(), None).unwrap();

  fs::create_dir_all(paths.shortcuts_file.parent().unwrap()).unwrap();
  fs::write(
    &paths.shortcuts_file,
    r#"{"schemaVersion":1,"arrowPreset":"sideways","bindings":{}}"#,
  )
  .unwrap();
  assert_eq!(
    load_shortcuts(&paths).unwrap_err().code,
    AppErrorCode::CorruptData
  );

  fs::write(&paths.shortcuts_file, "{not json").unwrap();
  assert_eq!(
    load_shortcuts(&paths).unwrap_err().code,
    AppErrorCode::CorruptData
  );
}

#[test]
fn shortcuts_file_reset() {
  let dir = tempdir().unwrap();
  let paths = resolve_data_paths(dir.path(), None).unwrap();

  let mut custom = def(ShortcutArrowPreset::LeftRight);
  custom
    .bindings
    .insert(ShortcutActionId::ToggleBlack, vec!["Alt+B".to_string()]);
  save_shortcuts(&paths, &custom).unwrap();

  let reset = reset_shortcuts(&paths, ShortcutArrowPreset::UpDown).unwrap();
  assert_eq!(reset, def(ShortcutArrowPreset::UpDown));

  let reloaded = load_shortcuts(&paths).unwrap();
  assert_eq!(reloaded, reset);
}

#[test]
fn shortcuts_file_messages_and_key_order() {
  let cases = [
    (json!(5), "Shortcuts config must be an object."),
    (
      json!({"arrowPreset":"x","bindings":{}}),
      "Shortcuts arrowPreset must be \"leftRight\" or \"upDown\".",
    ),
    (
      json!({"arrowPreset":"upDown","bindings":[]}),
      "Shortcuts bindings must be an object.",
    ),
    (
      json!({"arrowPreset":"upDown","bindings":{"nextSlide":"x"}}),
      "Shortcut bindings for \"nextSlide\" must be an array.",
    ),
    (
      json!({"arrowPreset":"upDown","bindings":{"toggleBlack":["Mod+Banana"]}}),
      "Invalid shortcut \"Mod+Banana\" for action \"toggleBlack\".",
    ),
  ];

  for (payload, expected_message) in cases {
    let err = normalize_shortcuts_config(&payload, AppErrorCode::InvalidInput).unwrap_err();
    assert_eq!(err.code, AppErrorCode::InvalidInput);
    assert_eq!(err.message, expected_message);
  }

  let dir = tempdir().unwrap();
  let paths = resolve_data_paths(dir.path(), None).unwrap();
  load_shortcuts(&paths).unwrap();
  let text = fs::read_to_string(&paths.shortcuts_file).unwrap();

  let mut prev_pos: Option<usize> = None;
  for action_id in SHORTCUT_ACTION_IDS {
    let key = serde_json::to_value(action_id)
      .unwrap()
      .as_str()
      .unwrap()
      .to_string();
    let needle = format!("\"{key}\"");
    let pos = text
      .find(&needle)
      .unwrap_or_else(|| panic!("missing key {needle} in shortcuts.json"));
    if let Some(prev) = prev_pos {
      assert!(
        pos > prev,
        "key {needle} at {pos} did not appear after previous key at {prev}"
      );
    }
    prev_pos = Some(pos);
  }
}
