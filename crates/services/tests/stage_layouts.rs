#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;

use presenting_core::AppErrorCode;
use presenting_core::types::{StageItemKind, StageLayout, default_stage_layout};
use presenting_infra::paths::resolve_data_paths;
use presenting_services::stage_layouts::{
  delete_stage_layout, duplicate_stage_layout, list_stage_layouts, normalize_stage_layout,
  save_stage_layout,
};
use serde_json::json;

#[test]
fn stage_layout_seed_and_read_only() {
  let dir = tempfile::tempdir().unwrap();
  let paths = resolve_data_paths(dir.path(), None).unwrap();

  let read_only_res = list_stage_layouts(&paths, true).unwrap();
  assert_eq!(read_only_res.layouts.len(), 1);
  assert_eq!(read_only_res.layouts[0].id, default_stage_layout().id);
  assert!(!paths.stage_layouts_dir.join("default-stage.json").exists());

  let seeded = list_stage_layouts(&paths, false).unwrap();
  assert_eq!(seeded.layouts.len(), 1);
  assert_eq!(seeded.corrupt.len(), 0);
  assert!(paths.stage_layouts_dir.join("default-stage.json").exists());
}

#[test]
fn stage_layout_migrate_and_corrupt() {
  let dir = tempfile::tempdir().unwrap();
  let paths = resolve_data_paths(dir.path(), None).unwrap();

  fs::create_dir_all(&paths.stage_layouts_dir).unwrap();
  let default_items = serde_json::to_value(default_stage_layout().items).unwrap();
  fs::write(
    paths.stage_layouts_dir.join("legacy.json"),
    serde_json::to_string(&json!({
      "schemaVersion": 0,
      "id": "legacy",
      "name": "Legacy Stage",
      "items": default_items
    }))
    .unwrap(),
  )
  .unwrap();
  fs::write(
    paths.stage_layouts_dir.join("broken.json"),
    "{not valid json",
  )
  .unwrap();

  let result = list_stage_layouts(&paths, false).unwrap();
  assert!(
    result
      .layouts
      .iter()
      .any(|l| l.id == "legacy" && l.schema_version == 1)
  );
  assert_eq!(result.corrupt.len(), 1);
  assert_eq!(result.corrupt[0].file_name, "broken.json");
}

#[test]
fn stage_layout_save_dup_delete_guards() {
  let dir = tempfile::tempdir().unwrap();
  let paths = resolve_data_paths(dir.path(), None).unwrap();

  list_stage_layouts(&paths, false).unwrap();

  let custom = StageLayout {
    schema_version: 1,
    id: "pastor-stage".to_string(),
    name: "Pastor Stage".to_string(),
    items: default_stage_layout().items.into_iter().take(3).collect(),
  };
  let saved = save_stage_layout(&paths, &custom).unwrap();
  assert_eq!(saved.id, "pastor-stage");

  let copy = duplicate_stage_layout(&paths, "pastor-stage").unwrap();
  assert_eq!(copy.id, "pastor-stage-copy");
  assert!(copy.name.contains("Copy"));

  delete_stage_layout(&paths, &copy.id).unwrap();
  delete_stage_layout(&paths, "pastor-stage").unwrap();

  let last_err = delete_stage_layout(&paths, &default_stage_layout().id).unwrap_err();
  assert_eq!(last_err.code, AppErrorCode::InvalidInput);
  assert_eq!(
    last_err.message,
    "Cannot delete the last remaining stage layout."
  );

  let mut bad = custom;
  bad.id = "../escape".to_string();
  let traversal_err = save_stage_layout(&paths, &bad).unwrap_err();
  assert_eq!(traversal_err.code, AppErrorCode::InvalidInput);
}

#[test]
fn stage_layout_normalize_items() {
  let raw = json!({
    "id": "x",
    "name": "  ",
    "items": [
      {
        "kind": "bogus",
        "x": 0.99,
        "y": -1,
        "w": 0.01,
        "h": 2,
        "radius": 99,
        "fill": "  ",
        "label": "L"
      }
    ]
  });
  let normalized = normalize_stage_layout(&raw, "x").unwrap();
  assert_eq!(normalized.name, "x");
  assert_eq!(normalized.items.len(), 1);
  let item = &normalized.items[0];
  assert_eq!(item.id, "stage-item-1");
  assert_eq!(item.kind, StageItemKind::Text);
  assert_eq!(item.w, 0.04);
  assert_eq!(item.h, 1.0);
  assert_eq!(item.x, 0.96);
  assert_eq!(item.y, 0.0);
  assert_eq!(item.radius, Some(64.0));
  assert_eq!(item.fill, None);
  assert_eq!(item.label.as_deref(), Some("L"));

  let empty_items = normalize_stage_layout(&json!({ "id": "x", "items": [] }), "x").unwrap();
  let expected_default = default_stage_layout().items;
  assert_eq!(empty_items.items, expected_default);
}
