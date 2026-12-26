#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;

use presenting_core::AppErrorCode;
use presenting_core::types::{ConfidenceLayout, default_confidence_layout};
use presenting_infra::paths::resolve_data_paths;
use presenting_services::confidence_layouts::{
  get_default_confidence_layout, normalize_confidence_layout, save_confidence_layout,
};
use serde_json::{Value, json};
use tempfile::TempDir;

#[test]
fn confidence_layout_seed_read_only() {
  let dir = TempDir::new().unwrap();
  let paths = resolve_data_paths(dir.path(), None).unwrap();
  let expected = default_confidence_layout();

  let ro_layout = get_default_confidence_layout(&paths, true).unwrap();
  assert_eq!(ro_layout, expected);

  let default_path = paths.confidence_layouts_dir.join("default.json");
  assert!(!default_path.exists());

  let seeded = get_default_confidence_layout(&paths, false).unwrap();
  assert_eq!(seeded, expected);

  let raw = fs::read_to_string(&default_path).unwrap();
  let on_disk: Value = serde_json::from_str(&raw).unwrap();
  assert_eq!(on_disk["id"], "default");
  assert_eq!(on_disk["schemaVersion"], 1);
}

#[test]
fn confidence_layout_migrate_and_corrupt() {
  let dir = TempDir::new().unwrap();
  let paths = resolve_data_paths(dir.path(), None).unwrap();
  let expected = default_confidence_layout();

  fs::create_dir_all(&paths.confidence_layouts_dir).unwrap();
  let default_path = paths.confidence_layouts_dir.join("default.json");

  fs::write(
    &default_path,
    r#"{"schemaVersion":0,"id":"default","name":"Stage Musicians","currentFontSize":108}"#,
  )
  .unwrap();
  let migrated = get_default_confidence_layout(&paths, false).unwrap();
  assert_eq!(migrated.schema_version, 1);
  assert_eq!(migrated.name, "Stage Musicians");
  assert_eq!(migrated.current_font_size, 108.0);
  assert!(migrated.show_next);

  fs::write(&default_path, "{not-valid-json").unwrap();
  let fallback = get_default_confidence_layout(&paths, false).unwrap();
  assert_eq!(fallback, expected);
}

#[test]
fn confidence_layout_save_and_guard() {
  let dir = TempDir::new().unwrap();
  let paths = resolve_data_paths(dir.path(), None).unwrap();
  let base = default_confidence_layout();

  let saved = save_confidence_layout(
    &paths,
    &ConfidenceLayout {
      id: "default".to_string(),
      name: "Band Monitor".to_string(),
      current_font_size: 112.0,
      ..base.clone()
    },
  )
  .unwrap();
  assert_eq!(saved.name, "Band Monitor");

  let reloaded = get_default_confidence_layout(&paths, false).unwrap();
  assert_eq!(reloaded.name, "Band Monitor");
  assert_eq!(reloaded.current_font_size, 112.0);

  let err = save_confidence_layout(
    &paths,
    &ConfidenceLayout {
      id: "../evil".to_string(),
      ..base
    },
  )
  .unwrap_err();
  assert_eq!(err.code, AppErrorCode::InvalidInput);
}

#[test]
fn confidence_layout_clamps() {
  let expected = default_confidence_layout();
  let normalized = normalize_confidence_layout(
    &json!({
      "currentFontSize": 500,
      "nextFontSize": 1,
      "name": "  ",
      "backgroundColor": " #111 ",
      "showChords": "yes"
    }),
    "default",
  );
  assert_eq!(normalized.current_font_size, 180.0);
  assert_eq!(normalized.next_font_size, 18.0);
  assert_eq!(normalized.name, expected.name);
  assert_eq!(normalized.background_color, "#111");
  assert_eq!(normalized.show_chords, expected.show_chords);
}
