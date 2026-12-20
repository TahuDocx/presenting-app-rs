//! infra::db -- SQLite connection setup, `PRAGMA user_version` migrations, and FTS5 tables with diacritic folding.
//! Layer: infra  Rank: 2  (imports infra::error, rusqlite, unicode-normalization)
//! Invariant: Schema changes run in order inside one transaction per step; FTS5 tables use `unicode61 remove_diacritics 2`; queries are NFC-normalized.

use std::collections::HashSet;
use std::path::Path;

use presenting_core::{AppError, AppErrorCode, AppResult};
use rusqlite::{Connection, OpenFlags};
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

/// Highest Bible database schema this build reads (React `BIBLE_DB_SCHEMA_VERSION`).
pub const BIBLE_DB_SCHEMA_VERSION: i64 = 1;

const REQUIRED_BIBLE_TABLES: &[&str] = &["meta", "books", "verses"];

/// Open an existing SQLite database at `path` in read-only mode with foreign keys on and no WAL.
///
/// # Errors
/// Returns `NotFound` when `path` does not exist, or `CorruptData` when opening or setting `foreign_keys` fails.
///
/// # Side Effects
/// Opens a read-only file handle and sets `foreign_keys = ON`.
pub fn open_database_readonly(path: &Path) -> AppResult<Connection> {
  if !path.exists() {
    return Err(AppError::new(
      AppErrorCode::NotFound,
      format!("SQLite database file not found: {}", path.display()),
    ));
  }

  let conn = Connection::open_with_flags(
    path,
    OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
  )
  .map_err(|err| {
    AppError::new(
      AppErrorCode::CorruptData,
      format!("Failed to open SQLite database: {}", path.display()),
    )
    .with_detail(err.to_string())
  })?;

  conn
    .pragma_update(None, "foreign_keys", "ON")
    .map_err(|err| {
      AppError::new(
        AppErrorCode::CorruptData,
        format!("Invalid SQLite database header: {}", path.display()),
      )
      .with_detail(err.to_string())
    })?;

  Ok(conn)
}

/// Initialize the shared M4/M16 Bible SQLite schema (including FTS5 diacritic-folding verse index) on a writable DB.
///
/// # Errors
/// Returns `IoError` when executing the schema DDL fails.
///
/// # Side Effects
/// Creates tables, indexes, virtual FTS5 table, and sets `PRAGMA user_version = 1`.
pub fn init_bible_database_schema(conn: &Connection) -> AppResult<()> {
  let sql = format!(
    "
      CREATE TABLE IF NOT EXISTS meta (
        key TEXT PRIMARY KEY,
        value TEXT NOT NULL
      );

      CREATE TABLE IF NOT EXISTS books (
        id INTEGER PRIMARY KEY,
        name TEXT NOT NULL,
        short_name TEXT NOT NULL,
        aliases TEXT NOT NULL DEFAULT ''
      );

      CREATE TABLE IF NOT EXISTS verses (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        book_id INTEGER NOT NULL REFERENCES books(id) ON DELETE CASCADE,
        chapter INTEGER NOT NULL,
        verse INTEGER NOT NULL,
        text TEXT NOT NULL,
        UNIQUE(book_id, chapter, verse)
      );

      CREATE INDEX IF NOT EXISTS idx_verses_book_chapter
        ON verses(book_id, chapter, verse);

      CREATE VIRTUAL TABLE IF NOT EXISTS verses_fts USING fts5(
        text,
        content='verses',
        content_rowid='id',
        tokenize='unicode61 remove_diacritics 2'
      );

      PRAGMA user_version = {BIBLE_DB_SCHEMA_VERSION};
    "
  );
  conn.execute_batch(&sql).map_err(|err| {
    AppError::new(
      AppErrorCode::IoError,
      "Failed to initialize Bible SQLite schema.",
    )
    .with_detail(err.to_string())
  })
}

/// Read `PRAGMA user_version` from `conn`.
///
/// # Errors
/// Returns `CorruptData` or `IoError` when reading `PRAGMA user_version` fails.
pub fn get_database_user_version(conn: &Connection) -> AppResult<i64> {
  conn
    .pragma_query_value(None, "user_version", |row| row.get(0))
    .map_err(|err| from_sqlite(&err, "Failed to read SQLite user_version."))
}

/// Validate that an opened Bible database has a supported `user_version` and required `meta`, `books`, and `verses` tables.
///
/// # Errors
/// Returns `CorruptData` when the database is unreadable, schema inspection fails, or a required table is missing; returns `SchemaTooNew` when `user_version > BIBLE_DB_SCHEMA_VERSION`.
pub fn validate_bible_database(conn: &Connection) -> AppResult<()> {
  let version = get_database_user_version(conn).map_err(|err| {
    AppError::new(
      AppErrorCode::CorruptData,
      "Database is corrupt or unreadable.",
    )
    .with_detail(err.detail.unwrap_or(err.message))
  })?;

  if version > BIBLE_DB_SCHEMA_VERSION {
    return Err(AppError::new(
      AppErrorCode::SchemaTooNew,
      format!(
        "Bible database schema v{version} is newer than supported v{BIBLE_DB_SCHEMA_VERSION}."
      ),
    ));
  }

  let table_names: HashSet<String> = conn
    .prepare("SELECT name FROM sqlite_master WHERE type = 'table'")
    .and_then(|mut stmt| {
      stmt
        .query_map([], |row| row.get::<_, String>(0))?
        .collect::<Result<HashSet<String>, _>>()
    })
    .map_err(|err| {
      AppError::new(
        AppErrorCode::CorruptData,
        "Failed to inspect SQLite schema.",
      )
      .with_detail(err.to_string())
    })?;

  for required in REQUIRED_BIBLE_TABLES {
    if !table_names.contains(*required) {
      return Err(AppError::new(
        AppErrorCode::CorruptData,
        format!("Bible database missing required table \"{required}\"."),
      ));
    }
  }

  Ok(())
}
