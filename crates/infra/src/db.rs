//! infra::db -- SQLite connection setup, `PRAGMA user_version` migrations, and FTS5 tables with diacritic folding.
//! Layer: infra  Rank: 2  (imports infra::error, rusqlite, unicode-normalization)
//! Invariant: Schema changes run in order inside one transaction per step; FTS5 tables use `unicode61 remove_diacritics 2`; queries are NFC-normalized.

use std::path::Path;

use presenting_core::{AppError, AppErrorCode, AppResult};
use rusqlite::Connection;
use unicode_normalization::UnicodeNormalization;

use crate::error::from_sqlite;

/// FTS5 tokenizer used for every searchable table; folds diacritics and case.
pub const FTS5_TOKENIZER: &str = "unicode61 remove_diacritics 2";

/// Open or create a SQLite database at `path` with foreign keys on and WAL journaling.
///
/// # Errors
/// Returns `IoError` when the file cannot be opened or configured, or `CorruptData` when it is not a SQLite database.
///
/// # Side Effects
/// Creates the file if it does not exist and sets `journal_mode = WAL`.
pub fn open_database(path: &Path) -> AppResult<Connection> {
  let conn = Connection::open(path).map_err(|err| {
    from_sqlite(
      &err,
      format!("Failed to open SQLite database: {}", path.display()),
    )
  })?;
  // Header problems on a non-database file only surface on the first statement, so configure inside the same guard.
  conn
    .pragma_update(None, "foreign_keys", "ON")
    .and_then(|()| conn.pragma_update(None, "journal_mode", "WAL"))
    .map_err(|err| {
      from_sqlite(
        &err,
        format!("Invalid SQLite database header: {}", path.display()),
      )
    })?;
  Ok(conn)
}

/// Apply the migration `steps` whose index is at or above the stored `user_version`, then record the new version.
///
/// Step `i` moves the database to version `i + 1`. Returns the resulting version.
///
/// # Errors
/// Returns `SchemaTooNew` when the stored version exceeds `steps.len()`, or `IoError` when a step fails.
///
/// # Side Effects
/// Runs each pending step and sets `PRAGMA user_version`, one transaction per step.
pub fn migrate_schema(conn: &Connection, steps: &[&str]) -> AppResult<u32> {
  let raw_version: i64 = conn
    .pragma_query_value(None, "user_version", |row| row.get(0))
    .map_err(|err| from_sqlite(&err, "Failed to read SQLite user_version."))?;
  let current = u32::try_from(raw_version).map_err(|_| {
    AppError::new(
      AppErrorCode::CorruptData,
      format!("Invalid SQLite user_version {raw_version}."),
    )
  })?;
  let target = u32::try_from(steps.len()).unwrap_or(u32::MAX);
  if current > target {
    return Err(AppError::new(
      AppErrorCode::SchemaTooNew,
      format!("Database schema v{current} is newer than supported v{target}."),
    ));
  }

  for (idx, step) in steps.iter().enumerate().skip(current as usize) {
    let version = idx as u32 + 1;
    let tx = conn
      .unchecked_transaction()
      .map_err(|err| from_sqlite(&err, "Failed to begin migration transaction."))?;
    tx.execute_batch(step)
      .map_err(|err| from_sqlite(&err, format!("Migration to v{version} failed.")))?;
    tx.pragma_update(None, "user_version", version)
      .map_err(|err| from_sqlite(&err, format!("Failed to record schema v{version}.")))?;
    tx.commit()
      .map_err(|err| from_sqlite(&err, format!("Failed to commit migration to v{version}.")))?;
  }
  Ok(target)
}

/// True when `name` is a plain ASCII SQL identifier (letters, digits, underscore; not starting with a digit).
fn is_plain_identifier(name: &str) -> bool {
  let mut chars = name.chars();
  matches!(chars.next(), Some(first) if first.is_ascii_alphabetic() || first == '_')
    && chars.all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
}

/// Create an FTS5 virtual table named `table` over `columns`, using `FTS5_TOKENIZER`.
///
/// # Errors
/// Returns `InvalidInput` when the table or a column name is not an ASCII identifier, or `IoError` when creation fails.
///
/// # Side Effects
/// Creates the virtual table if it does not exist.
pub fn create_fts5_table(conn: &Connection, table: &str, columns: &[&str]) -> AppResult<()> {
  // Identifiers are interpolated into DDL, so only plain names are accepted.
  if !is_plain_identifier(table)
    || columns.is_empty()
    || !columns.iter().all(|c| is_plain_identifier(c))
  {
    return Err(AppError::new(
      AppErrorCode::InvalidInput,
      format!("Invalid FTS5 table or column name for table \"{table}\"."),
    ));
  }
  let sql = format!(
    "CREATE VIRTUAL TABLE IF NOT EXISTS {table} USING fts5({}, tokenize = '{FTS5_TOKENIZER}');",
    columns.join(", ")
  );
  conn
    .execute_batch(&sql)
    .map_err(|err| from_sqlite(&err, format!("Failed to create FTS5 table \"{table}\".")))
}

/// NFC-normalize search text so composed and decomposed diacritics compare equal.
pub fn normalize_query(text: &str) -> String {
  text.nfc().collect()
}
