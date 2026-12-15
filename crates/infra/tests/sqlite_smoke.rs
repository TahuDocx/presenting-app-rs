//! tests::sqlite_smoke -- SQLite + FTS5 diacritic-folding smoke tests (port of tests/main/infra/sqlite-smoke.test.ts).
//! Layer: tests  Rank: test  (verifies infra::db)
//! Invariant: The bundled SQLite loads, unicode61 folds diacritics, and user_version migrations run once in order.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use presenting_core::AppErrorCode;
use presenting_infra::db::{create_fts5_table, migrate_schema, normalize_query, open_database};

#[test]
fn loads_sqlite_and_folds_diacritics_with_unicode61_fts5() {
  let temp = tempfile::TempDir::new().unwrap();
  let conn = open_database(&temp.path().join("library.sqlite")).unwrap();
  create_fts5_table(&conn, "songs_fts", &["title", "body"]).unwrap();

  // Stored text is NFC ("K\u{e1}sih" = K + a-acute).
  conn
    .execute(
      "INSERT INTO songs_fts (title, body) VALUES (?1, ?2)",
      ["K\u{e1}sih Setia", "Tuhan penuh k\u{e1}sih dan rahmat"],
    )
    .unwrap();

  let query = normalize_query("kasih");
  let rows: Vec<String> = conn
    .prepare("SELECT title FROM songs_fts WHERE songs_fts MATCH ?1")
    .unwrap()
    .query_map([query], |row| row.get::<_, String>(0))
    .unwrap()
    .map(|r| r.unwrap())
    .collect();

  assert_eq!(rows, vec!["K\u{e1}sih Setia".to_string()]);
}

#[test]
fn normalize_query_composes_decomposed_input_to_nfc() {
  // "Ka" + combining acute + "sih" must match the composed form stored in the index.
  assert_eq!(normalize_query("Ka\u{301}sih"), "K\u{e1}sih");
}

#[test]
fn migrate_schema_applies_steps_once_and_records_user_version() {
  let temp = tempfile::TempDir::new().unwrap();
  let conn = open_database(&temp.path().join("library.sqlite")).unwrap();
  let steps = ["CREATE TABLE a (x INTEGER);", "CREATE TABLE b (y INTEGER);"];

  assert_eq!(migrate_schema(&conn, &steps).unwrap(), 2);
  assert_eq!(migrate_schema(&conn, &steps).unwrap(), 2);

  let version: i64 = conn
    .pragma_query_value(None, "user_version", |row| row.get(0))
    .unwrap();
  assert_eq!(version, 2);
  let tables: i64 = conn
    .query_row(
      "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table'",
      [],
      |row| row.get(0),
    )
    .unwrap();
  assert_eq!(tables, 2);
}

#[test]
fn migrate_schema_rejects_database_newer_than_known_steps() {
  let temp = tempfile::TempDir::new().unwrap();
  let conn = open_database(&temp.path().join("library.sqlite")).unwrap();
  conn.pragma_update(None, "user_version", 5).unwrap();

  let err = migrate_schema(&conn, &["CREATE TABLE a (x INTEGER);"]).unwrap_err();
  assert_eq!(err.code, AppErrorCode::SchemaTooNew);
}

#[test]
fn create_fts5_table_rejects_unsafe_identifiers() {
  let temp = tempfile::TempDir::new().unwrap();
  let conn = open_database(&temp.path().join("library.sqlite")).unwrap();

  let err = create_fts5_table(&conn, "songs; DROP TABLE x", &["title"]).unwrap_err();
  assert_eq!(err.code, AppErrorCode::InvalidInput);
}
