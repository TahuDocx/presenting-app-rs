# Card 050: Bible SQLite schema, read-only open, user_version and validation (infra::db)
Milestone: M4 (Bible: bundled translations, lookup)
Tier: small
Size: large
Crate: presenting-infra
Filter: bible_db_
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\infra\src\db.rs
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\infra\tests\bible_db.rs (new)

## Goal
`init_bible_database_schema`, `get_database_user_version`, `validate_bible_database` and
`open_database_readonly` behave like React's `db.ts` (same tables, FTS5 index, `user_version` 1,
same error codes and messages), so Bible files are shared by both apps.

## Read (React, read only, only these lines)
- C:\Users\yahuariel\Documents\Code\presenting-app\src\main\infra\db.ts lines 10-172
- C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\infra\src\db.rs lines 1-50
  (`open_database`, imports)

## Rust shape (copy signatures exactly; append to db.rs)
    /// Highest Bible database schema this build reads (React `BIBLE_DB_SCHEMA_VERSION`).
    pub const BIBLE_DB_SCHEMA_VERSION: i64 = 1;
    pub fn open_database_readonly(path: &Path) -> AppResult<Connection>
    pub fn init_bible_database_schema(conn: &Connection) -> AppResult<()>
    pub fn get_database_user_version(conn: &Connection) -> AppResult<i64>
    pub fn validate_bible_database(conn: &Connection) -> AppResult<()>

## Tests
Write first, in `crates\infra\tests\bible_db.rs`, `#![allow(clippy::unwrap_used,
clippy::expect_used)]`, `tempfile::tempdir()`, `use presenting_infra::db::*;`.
- `bible_db_init_sets_version_and_tables`: `open_database(dir/"b.sqlite")`, init -> Ok;
  `get_database_user_version` == 1; `validate_bible_database` Ok; init a second time Ok (IF NOT
  EXISTS); `sqlite_master` has tables `meta`, `books`, `verses`, `verses_fts`.
- `bible_db_fts_folds_diacritics`: after init insert book `(1,'Genesis','Gen','')`, verse
  `(1,1,1,'Café crème')`, then `INSERT INTO verses_fts(rowid, text) SELECT id, text FROM verses`;
  `SELECT count(*) FROM verses_fts WHERE verses_fts MATCH 'cafe'` == 1.
- `bible_db_rejects_newer_schema`: init, then `PRAGMA user_version = 2`; validate -> Err code
  `SchemaTooNew`, message `Bible database schema v2 is newer than supported v1.`
- `bible_db_rejects_missing_table`: fresh db with only `CREATE TABLE meta(key TEXT, value TEXT);
  CREATE TABLE verses(id INTEGER);` -> validate Err code `CorruptData`, message
  `Bible database missing required table "books".`
- `bible_db_readonly_open`: missing file -> Err code `NotFound`, message
  `SQLite database file not found: <path display>`; after init + drop of a writable connection,
  `open_database_readonly` Ok and `validate_bible_database` Ok; `CREATE TABLE x(a)` on it is Err.
- `bible_db_readonly_rejects_non_sqlite`: file with text `hello, not sqlite` (> 100 bytes: repeat
  it 10 times) -> `open_database_readonly` is Ok (the foreign_keys pragma does not read the
  file), then `validate_bible_database` -> Err code `CorruptData`, message
  `Database is corrupt or unreadable.`
Non-sqlite behaviour checked with python sqlite3 (`mode=ro`: pragma ok, `user_version` ->
"file is not a database") 2026-12-20. Messages copied from React db.ts lines 32, 146, 168 (2026-12-20); React
bible.test.ts (uses this schema) 3 passed (vitest) 2026-12-20.

## Port notes
- Schema SQL: copy React lines 77-108 into one `conn.execute_batch` (the `PRAGMA user_version =
  1` line included); error -> `IoError` "Failed to initialize Bible SQLite schema." with
  `crate::error::from_sqlite`-style detail (build it with `AppError::new(..).with_detail(..)`).
- `open_database_readonly`: `!path.exists()` -> `NotFound` "SQLite database file not found:
  <path>"; `Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY |
  OpenFlags::SQLITE_OPEN_NO_MUTEX)` error -> `CorruptData` "Failed to open SQLite database:
  <path>"; `PRAGMA foreign_keys = ON` error -> `CorruptData` "Invalid SQLite database header:
  <path>". No WAL (read-only).
- `get_database_user_version`: `pragma_query_value(None, "user_version", |r| r.get(0))`.
- `validate_bible_database`: version read error -> `CorruptData` "Database is corrupt or
  unreadable."; > 1 -> `SchemaTooNew`; `SELECT name FROM sqlite_master WHERE type = 'table'`
  error -> `CorruptData` "Failed to inspect SQLite schema."; check `meta`, `books`, `verses` in
  that order.
- React's `closeSqliteDatabase` = drop the `Connection` in Rust: no fn.

## Edits outside the new code
- None (new imports in db.rs: `rusqlite::OpenFlags`).

## Out of scope
- Bundled Bible files and lookups (cards 076, 077); Cargo.toml.
