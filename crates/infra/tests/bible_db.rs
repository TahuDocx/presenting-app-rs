#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::HashSet;
use std::fs;

use presenting_core::AppErrorCode;
use presenting_infra::db::*;

#[test]
fn bible_db_init_sets_version_and_tables() {
  let dir = tempfile::tempdir().unwrap();
  let path = dir.path().join("b.sqlite");
  let conn = open_database(&path).unwrap();

  init_bible_database_schema(&conn).unwrap();
  assert_eq!(get_database_user_version(&conn).unwrap(), 1);
  validate_bible_database(&conn).unwrap();

  // Calling init a second time succeeds (IF NOT EXISTS).
  init_bible_database_schema(&conn).unwrap();

  let mut stmt = conn
    .prepare("SELECT name FROM sqlite_master WHERE type = 'table'")
    .unwrap();
  let tables: HashSet<String> = stmt
    .query_map([], |row| row.get(0))
    .unwrap()
    .map(|r| r.unwrap())
    .collect();

  for expected in ["meta", "books", "verses", "verses_fts"] {
    assert!(
      tables.contains(expected),
      "expected table '{expected}' in sqlite_master, found: {tables:?}"
    );
  }
}

#[test]
fn bible_db_fts_folds_diacritics() {
  let dir = tempfile::tempdir().unwrap();
  let path = dir.path().join("b.sqlite");
  let conn = open_database(&path).unwrap();
  init_bible_database_schema(&conn).unwrap();

  conn
    .execute(
      "INSERT INTO books (id, name, short_name, aliases) VALUES (1, 'Genesis', 'Gen', '')",
      [],
    )
    .unwrap();
  conn
    .execute(
      "INSERT INTO verses (book_id, chapter, verse, text) VALUES (1, 1, 1, 'Café crème')",
      [],
    )
    .unwrap();
  conn
    .execute(
      "INSERT INTO verses_fts(rowid, text) SELECT id, text FROM verses",
      [],
    )
    .unwrap();

  let count: i64 = conn
    .query_row(
      "SELECT count(*) FROM verses_fts WHERE verses_fts MATCH 'cafe'",
      [],
      |row| row.get(0),
    )
    .unwrap();
  assert_eq!(count, 1);
}

#[test]
fn bible_db_rejects_newer_schema() {
  let dir = tempfile::tempdir().unwrap();
  let path = dir.path().join("b.sqlite");
  let conn = open_database(&path).unwrap();
  init_bible_database_schema(&conn).unwrap();
  conn.execute_batch("PRAGMA user_version = 2;").unwrap();

  let err = validate_bible_database(&conn).unwrap_err();
  assert_eq!(err.code, AppErrorCode::SchemaTooNew);
  assert_eq!(
    err.message,
    "Bible database schema v2 is newer than supported v1."
  );
}

#[test]
fn bible_db_rejects_missing_table() {
  let dir = tempfile::tempdir().unwrap();
  let path = dir.path().join("b.sqlite");
  let conn = open_database(&path).unwrap();
  conn
    .execute_batch("CREATE TABLE meta(key TEXT, value TEXT); CREATE TABLE verses(id INTEGER);")
    .unwrap();

  let err = validate_bible_database(&conn).unwrap_err();
  assert_eq!(err.code, AppErrorCode::CorruptData);
  assert_eq!(
    err.message,
    "Bible database missing required table \"books\"."
  );
}

#[test]
fn bible_db_readonly_open() {
  let dir = tempfile::tempdir().unwrap();
  let missing = dir.path().join("missing.sqlite");
  let err = open_database_readonly(&missing).unwrap_err();
  assert_eq!(err.code, AppErrorCode::NotFound);
  assert_eq!(
    err.message,
    format!("SQLite database file not found: {}", missing.display())
  );

  let path = dir.path().join("b.sqlite");
  {
    let conn = open_database(&path).unwrap();
    init_bible_database_schema(&conn).unwrap();
  }

  let ro = open_database_readonly(&path).unwrap();
  validate_bible_database(&ro).unwrap();
  assert!(ro.execute_batch("CREATE TABLE x(a);").is_err());
}

#[test]
fn bible_db_readonly_rejects_non_sqlite() {
  let dir = tempfile::tempdir().unwrap();
  let path = dir.path().join("bad.sqlite");
  fs::write(&path, "hello, not sqlite".repeat(10)).unwrap();

  let ro = open_database_readonly(&path).unwrap();
  let err = validate_bible_database(&ro).unwrap_err();
  assert_eq!(err.code, AppErrorCode::CorruptData);
  assert_eq!(err.message, "Database is corrupt or unreadable.");
}
