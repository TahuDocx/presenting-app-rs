//! tests::json -- Behaviour tests for atomic JSON I/O and the self-write map (port of tests/main/infra/json.test.ts).
//! Layer: tests  Rank: test  (verifies infra::json)
//! Invariant: Writes go through a temp file and rename; reads never return corrupt or unmigrated payloads.
//! Note: the four `shared/migrate` cases of the TypeScript file belong to `core::migrate` and are not ported here.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::time::{Duration, Instant};

use presenting_core::{AppError, AppErrorCode};
use presenting_infra::json::{
  mark_self_write, mark_self_write_at, read_json, was_self_write, was_self_write_at,
  write_json_atomic,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct TestDoc {
  schema_version: u32,
  title: String,
  count: u32,
}

fn identity(value: Value) -> Result<Value, AppError> {
  Ok(value)
}

#[test]
fn writes_atomically_without_leaving_temp_files_and_marks_self_write() {
  let temp = tempfile::TempDir::new().unwrap();
  let target = temp.path().join("nested").join("doc.json");
  let payload = TestDoc {
    schema_version: 1,
    title: "Song".into(),
    count: 5,
  };

  write_json_atomic(&target, &payload, Duration::from_secs(2)).unwrap();

  assert!(was_self_write(&target));
  let entries: Vec<String> = std::fs::read_dir(target.parent().unwrap())
    .unwrap()
    .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
    .collect();
  assert_eq!(entries, vec!["doc.json".to_string()]);

  let loaded = read_json::<TestDoc, _>(&target, identity).unwrap();
  assert_eq!(loaded.data, payload);
  assert!(!loaded.migrated);
}

#[test]
fn expires_self_write_entries_after_ttl() {
  let temp = tempfile::TempDir::new().unwrap();
  let file_path = temp.path().join("song.json");
  let base = Instant::now();

  mark_self_write_at(&file_path, Duration::from_millis(2000), base);
  assert!(was_self_write_at(&file_path, base));
  assert!(was_self_write_at(
    &file_path,
    base + Duration::from_millis(1999)
  ));
  assert!(!was_self_write_at(
    &file_path,
    base + Duration::from_millis(2000)
  ));

  // A fresh mark with the real clock is active immediately.
  mark_self_write(&file_path, Duration::from_secs(5));
  assert!(was_self_write(&file_path));
}

#[test]
fn migrates_older_json_files_on_read() {
  let temp = tempfile::TempDir::new().unwrap();
  let file_path = temp.path().join("legacy.json");
  std::fs::write(
    &file_path,
    json!({"schemaVersion": 1, "title": "Old"}).to_string(),
  )
  .unwrap();

  let migrate = |mut value: Value| -> Result<Value, AppError> {
    value["schemaVersion"] = json!(2);
    value["count"] = json!(10);
    Ok(value)
  };

  let loaded = read_json::<TestDoc, _>(&file_path, migrate).unwrap();
  assert_eq!(
    loaded.data,
    TestDoc {
      schema_version: 2,
      title: "Old".into(),
      count: 10
    }
  );
  assert!(loaded.migrated);
}

#[test]
fn throws_app_failure_for_missing_corrupt_and_future_schema_files() {
  let temp = tempfile::TempDir::new().unwrap();

  let missing = temp.path().join("missing.json");
  let err = read_json::<TestDoc, _>(&missing, identity).unwrap_err();
  assert_eq!(err.code, AppErrorCode::NotFound);

  let corrupt = temp.path().join("corrupt.json");
  std::fs::write(&corrupt, "{ not valid json").unwrap();
  let err = read_json::<TestDoc, _>(&corrupt, identity).unwrap_err();
  assert_eq!(err.code, AppErrorCode::CorruptData);

  // The migrator owns the version check; read_json must propagate its error unchanged.
  let future = temp.path().join("future.json");
  std::fs::write(
    &future,
    json!({"schemaVersion": 5, "title": "New", "count": 1}).to_string(),
  )
  .unwrap();
  let reject_future = |value: Value| -> Result<Value, AppError> {
    if value["schemaVersion"].as_u64().unwrap_or(0) > 1 {
      return Err(AppError::new(AppErrorCode::SchemaTooNew, "schema too new"));
    }
    Ok(value)
  };
  let err = read_json::<TestDoc, _>(&future, reject_future).unwrap_err();
  assert_eq!(err.code, AppErrorCode::SchemaTooNew);
}

#[test]
fn serializes_concurrent_atomic_writes_to_same_path_without_temp_collision() {
  let temp = tempfile::TempDir::new().unwrap();
  let file_path = temp.path().join("concurrent.json");
  let payloads: Vec<TestDoc> = (1..=5)
    .map(|n| TestDoc {
      schema_version: 1,
      title: format!("Write {n}"),
      count: n,
    })
    .collect();

  std::thread::scope(|scope| {
    let handles: Vec<_> = payloads
      .iter()
      .map(|payload| scope.spawn(|| write_json_atomic(&file_path, payload, Duration::from_secs(2))))
      .collect();
    for handle in handles {
      handle.join().unwrap().unwrap();
    }
  });

  // Writes are serialized, so the file holds exactly one complete payload and no temp leftovers.
  let loaded = read_json::<TestDoc, _>(&file_path, identity).unwrap();
  assert!(payloads.contains(&loaded.data));
  let entries: Vec<String> = std::fs::read_dir(temp.path())
    .unwrap()
    .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
    .collect();
  assert_eq!(entries, vec!["concurrent.json".to_string()]);
}

#[test]
fn write_failure_maps_to_io_error_and_clears_self_write() {
  let temp = tempfile::TempDir::new().unwrap();
  // A regular file in the parent position makes create_dir_all fail.
  let blocker = temp.path().join("blocker");
  std::fs::write(&blocker, "x").unwrap();
  let target = blocker.join("child.json");

  let payload = TestDoc {
    schema_version: 1,
    title: "X".into(),
    count: 1,
  };
  let err = write_json_atomic(&target, &payload, Duration::from_secs(2)).unwrap_err();

  assert_eq!(err.code, AppErrorCode::IoError);
  assert!(!was_self_write(&target));
}
