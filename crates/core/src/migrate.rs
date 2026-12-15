//! core::migrate -- Pure ordered JSON schemaVersion migrators.
//! Layer: core  Rank: 1 (imports core::error only; no fs, db, or ui)
//! Invariant: Files newer than current_version fail with SCHEMA_TOO_NEW; invalid payloads fail with CORRUPT_DATA.

use serde_json::Value;

use crate::error::{AppError, AppErrorCode, AppResult};

/// One migration step: upgrades a JSON object from version `v` to `v + 1` (`MigrationStep` in TS).
pub type MigrationStep = fn(Value) -> AppResult<Value>;

/// Outcome of a successful `migrate_json` call (`migrated` flag in TS).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MigrateOutcome {
  /// The payload already matched `current_version`; it was returned unchanged.
  Current,
  /// The payload was upgraded from `from_version` up to `current_version`.
  Migrated {
    /// Schema version the payload had before migration.
    from_version: u32,
  },
}

/// Upgrade a parsed JSON value step by step from its `schemaVersion` up to `current_version`.
///
/// `migrators[v]` upgrades version `v` to `v + 1`; each step's output gets `schemaVersion` set to
/// the new version before the next step runs.
///
/// # Errors
/// - `CorruptData` when `value` is not a JSON object, `schemaVersion` is missing or not a
///   non-negative integer, a step is missing, a step fails, or a step returns a non-object.
/// - `SchemaTooNew` when the stored version is greater than `current_version`.
///
/// # Side Effects
/// None; pure function over owned JSON.
pub fn migrate_json(
  value: Value,
  current_version: u32,
  migrators: &[MigrationStep],
) -> AppResult<(Value, MigrateOutcome)> {
  let raw_version = read_schema_version(&value)?;

  if raw_version > u64::from(current_version) {
    return Err(AppError::new(
      AppErrorCode::SchemaTooNew,
      format!("Schema version {raw_version} is newer than supported version {current_version}."),
    ));
  }
  if raw_version == u64::from(current_version) {
    return Ok((value, MigrateOutcome::Current));
  }

  // `raw_version < current_version <= u32::MAX`, so the narrowing cast is lossless.
  let from_version = raw_version as u32;
  let mut version = from_version;
  let mut current = value;
  while version < current_version {
    let step = migrators.get(version as usize).ok_or_else(|| {
      corrupt(format!(
        "Missing migration step for schema version {version}."
      ))
    })?;
    let mut next = step(current).map_err(|err| {
      corrupt(format!(
        "Migration from schema version {version} failed: {}",
        err.message
      ))
    })?;
    let Some(object) = next.as_object_mut() else {
      return Err(corrupt(format!(
        "Migration step for schema version {version} returned a non-object."
      )));
    };
    version += 1;
    object.insert("schemaVersion".to_string(), Value::from(version));
    current = next;
  }

  Ok((current, MigrateOutcome::Migrated { from_version }))
}

/// Read a non-negative integer `schemaVersion` from a JSON object, as `runMigrations` does.
///
/// # Errors
/// `CorruptData` when the value is not an object or the version is missing, not a number,
/// negative, or fractional.
fn read_schema_version(value: &Value) -> AppResult<u64> {
  let Some(object) = value.as_object() else {
    return Err(corrupt(
      "Expected a JSON object with a numeric schemaVersion.".to_string(),
    ));
  };
  object
    .get("schemaVersion")
    .and_then(Value::as_u64)
    .ok_or_else(|| corrupt("Missing or invalid numeric schemaVersion.".to_string()))
}

/// Build a `CorruptData` error with the given message.
fn corrupt(message: String) -> AppError {
  AppError::new(AppErrorCode::CorruptData, message)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
  use serde_json::json;

  use super::*;
  use crate::error::AppErrorCode;

  /// Step 1 -> 2 that adds `count: 1`, as in json.test.ts.
  fn step_1_to_2(mut data: Value) -> AppResult<Value> {
    data["count"] = json!(1);
    Ok(data)
  }

  /// Step 2 -> 3 that derives `title` from `name`, as in json.test.ts.
  fn step_2_to_3(mut data: Value) -> AppResult<Value> {
    let name = data["name"].as_str().unwrap_or("Untitled").to_string();
    data["title"] = json!(name);
    Ok(data)
  }

  /// Placeholder for index 0, which no test payload starts from.
  fn unused_step(data: Value) -> AppResult<Value> {
    Ok(data)
  }

  /// Step that always fails, to check error mapping.
  fn failing_step(_data: Value) -> AppResult<Value> {
    Err(crate::error::AppError::new(AppErrorCode::Internal, "boom"))
  }

  /// Step that returns a non-object, to check the non-object guard.
  fn array_step(_data: Value) -> AppResult<Value> {
    Ok(json!([1, 2, 3]))
  }

  #[test]
  fn returns_unmigrated_when_version_matches_current() {
    let raw = json!({ "schemaVersion": 2, "title": "Grace", "count": 3 });
    let (value, outcome) = migrate_json(raw.clone(), 2, &[]).expect("current version passes");
    assert_eq!(value, raw);
    assert_eq!(outcome, MigrateOutcome::Current);
  }

  #[test]
  fn upgrades_step_by_step_from_older_schema_version() {
    let raw = json!({ "schemaVersion": 1, "name": "Amazing" });
    let migrators: [MigrationStep; 3] = [unused_step, step_1_to_2, step_2_to_3];
    let (value, outcome) = migrate_json(raw, 3, &migrators).expect("older version migrates");
    assert_eq!(
      value,
      json!({ "schemaVersion": 3, "name": "Amazing", "count": 1, "title": "Amazing" })
    );
    assert_eq!(outcome, MigrateOutcome::Migrated { from_version: 1 });
  }

  #[test]
  fn returns_schema_too_new_when_version_exceeds_current() {
    let err = migrate_json(json!({ "schemaVersion": 99, "title": "Future" }), 2, &[])
      .expect_err("newer file is rejected");
    assert_eq!(err.code, AppErrorCode::SchemaTooNew);
  }

  #[test]
  fn returns_corrupt_data_for_non_object_or_missing_schema_version() {
    for raw in [
      json!(null),
      json!([]),
      json!("hello"),
      json!({ "title": "No version" }),
    ] {
      let err = migrate_json(raw, 1, &[]).expect_err("invalid payload is rejected");
      assert_eq!(err.code, AppErrorCode::CorruptData);
    }
  }

  #[test]
  fn returns_corrupt_data_when_schema_version_is_string_or_negative() {
    let as_string = migrate_json(json!({ "schemaVersion": "1" }), 1, &[])
      .expect_err("string version is rejected");
    assert_eq!(as_string.code, AppErrorCode::CorruptData);
    let negative = migrate_json(json!({ "schemaVersion": -1 }), 1, &[])
      .expect_err("negative version is rejected");
    assert_eq!(negative.code, AppErrorCode::CorruptData);
  }

  #[test]
  fn returns_corrupt_data_when_migrator_step_is_missing() {
    let err = migrate_json(
      json!({ "schemaVersion": 1 }),
      3,
      &[unused_step, step_1_to_2],
    )
    .expect_err("missing step 2 -> 3 is rejected");
    assert_eq!(err.code, AppErrorCode::CorruptData);
    assert!(
      err
        .message
        .contains("Missing migration step for schema version 2")
    );
  }

  #[test]
  fn wraps_failing_step_as_corrupt_data_with_original_message() {
    let migrators: [MigrationStep; 1] = [failing_step];
    let err = migrate_json(json!({ "schemaVersion": 0 }), 1, &migrators)
      .expect_err("failing step is reported");
    assert_eq!(err.code, AppErrorCode::CorruptData);
    assert!(
      err
        .message
        .contains("Migration from schema version 0 failed")
    );
    assert!(err.message.contains("boom"));
  }

  #[test]
  fn rejects_step_that_returns_non_object() {
    let migrators: [MigrationStep; 1] = [array_step];
    let err = migrate_json(json!({ "schemaVersion": 0 }), 1, &migrators)
      .expect_err("non-object step output is rejected");
    assert_eq!(err.code, AppErrorCode::CorruptData);
    assert!(err.message.contains("returned a non-object"));
  }
}
