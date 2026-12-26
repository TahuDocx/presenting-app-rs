#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;

use presenting_core::recovery::{RecoveryDeckKind, RecoverySessionSnapshot};
use presenting_core::types::{BackgroundPriority, InitialOutputMode, create_initial_output_state};
use presenting_infra::paths::resolve_data_paths;
use presenting_services::recovery::{
  CURRENT_RECOVERY_SCHEMA_VERSION, clear_recovery_session, read_recovery_session,
  write_recovery_session,
};
use serde_json::Value;

fn snap() -> RecoverySessionSnapshot {
  let mut output_state = create_initial_output_state(
    BackgroundPriority::Slide,
    None,
    None,
    Some(InitialOutputMode::Black),
    0.0,
  );
  output_state.content.id = "s2".to_string();
  output_state.content.lines = vec!["I once was lost, but now am found".to_string()];
  output_state.rev = 7;

  RecoverySessionSnapshot {
    schema_version: 1,
    saved_at: "2026-12-14T13:00:00.000Z".to_string(),
    active_playlist_id: Some("sunday-morning".to_string()),
    active_service_item_id: Some("item-2".to_string()),
    active_deck_kind: Some(RecoveryDeckKind::Song),
    active_deck_slug: Some("amazing-grace".to_string()),
    active_slide_index: Some(2),
    output_state,
  }
}

#[test]
fn recovery_file_write_read_clear() {
  let dir = tempfile::tempdir().unwrap();
  let paths = resolve_data_paths(dir.path(), None).unwrap();

  assert!(read_recovery_session(&paths).is_none());

  let snapshot = snap();
  write_recovery_session(&paths, &snapshot, 0).unwrap();

  let loaded = read_recovery_session(&paths).unwrap();
  assert_eq!(loaded.active_playlist_id.as_deref(), Some("sunday-morning"));
  assert_eq!(loaded.active_deck_slug.as_deref(), Some("amazing-grace"));
  assert_eq!(
    loaded.output_state.content.lines,
    vec!["I once was lost, but now am found".to_string()]
  );

  clear_recovery_session(&paths);
  assert!(read_recovery_session(&paths).is_none());

  write_recovery_session(&paths, &snapshot, 0).unwrap();
  clear_recovery_session(&paths);
  clear_recovery_session(&paths);
  assert!(read_recovery_session(&paths).is_none());
}

#[test]
fn recovery_file_corrupt_is_none() {
  let dir = tempfile::tempdir().unwrap();
  let paths = resolve_data_paths(dir.path(), None).unwrap();

  fs::write(&paths.recovery_file, "{corrupt json!!!").unwrap();
  assert!(read_recovery_session(&paths).is_none());
}

#[test]
fn recovery_file_fills_saved_at_and_version() {
  let dir = tempfile::tempdir().unwrap();
  let paths = resolve_data_paths(dir.path(), None).unwrap();

  let mut snapshot = snap();
  snapshot.saved_at = String::new();
  snapshot.schema_version = 0;

  write_recovery_session(&paths, &snapshot, 1_797_156_000_000).unwrap();

  let raw = fs::read_to_string(&paths.recovery_file).unwrap();
  let parsed: Value = serde_json::from_str(&raw).unwrap();
  assert_eq!(
    parsed.get("savedAt").and_then(Value::as_str),
    Some("2026-12-13T10:00:00.000Z")
  );
  assert_eq!(
    parsed.get("schemaVersion").and_then(Value::as_u64),
    Some(u64::from(CURRENT_RECOVERY_SCHEMA_VERSION))
  );
}

#[test]
fn recovery_file_invalid_shape_is_none() {
  let dir = tempfile::tempdir().unwrap();
  let paths = resolve_data_paths(dir.path(), None).unwrap();

  fs::write(
    &paths.recovery_file,
    r#"{"schemaVersion":1,"savedAt":5,"outputState":{}}"#,
  )
  .unwrap();
  assert!(read_recovery_session(&paths).is_none());

  let mut too_new = serde_json::to_value(snap()).unwrap();
  too_new
    .as_object_mut()
    .unwrap()
    .insert("schemaVersion".to_string(), Value::from(2));
  fs::write(
    &paths.recovery_file,
    serde_json::to_string(&too_new).unwrap(),
  )
  .unwrap();
  assert!(read_recovery_session(&paths).is_none());
}
