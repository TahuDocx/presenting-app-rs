//! presenting_services::search -- `library.sqlite` FTS5 schema, record writes, and full rebuild.
//! Layer: services  Rank: 2  (imports presenting_core, presenting_infra, rusqlite, serde_json)
//! Invariant: Schema and row layout match presenting-app `search.ts` (`library_meta`, `library_hashes`, `library_fts`).

use std::collections::{HashMap, HashSet};
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Instant, UNIX_EPOCH};

use presenting_core::content::{Presentation, Song, SongSummary};
use presenting_core::js_text::js_trim;
use presenting_core::migrate::migrate_json;
use presenting_core::search::{
  IndexedRecord, RebuildSearchIndexResult, RemoteSongHit, SearchItemKind, SearchLibraryHit,
  SearchLibraryResponse, SongSearchInput, build_fts_match_query,
  extract_presentation_search_fields, extract_song_search_fields, fold_search_text,
};
use presenting_core::{AppError, AppErrorCode, AppResult};
use presenting_infra::db::{open_database, open_database_readonly};
use presenting_infra::error::{from_io, from_sqlite};
use presenting_infra::json::read_json;
use presenting_infra::paths::DataPaths;
use rusqlite::{OptionalExtension, params};
use serde_json::Value;

/// Current SQLite schema version for `library.sqlite` (matches React `SEARCH_DB_SCHEMA_VERSION`).
pub const SEARCH_DB_SCHEMA_VERSION: i64 = 1;

const SEARCH_SCHEMA_SQL: &str = "
  CREATE TABLE IF NOT EXISTS library_meta (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL
  );

  CREATE TABLE IF NOT EXISTS library_hashes (
    item_key TEXT PRIMARY KEY,
    kind TEXT NOT NULL,
    slug TEXT NOT NULL,
    stamp TEXT NOT NULL
  );

  CREATE VIRTUAL TABLE IF NOT EXISTS library_fts USING fts5(
    item_key UNINDEXED,
    kind UNINDEXED,
    slug UNINDEXED,
    title,
    author,
    tags,
    body,
    tokenize = 'unicode61 remove_diacritics 2'
  );

  INSERT OR REPLACE INTO library_meta (key, value) VALUES ('schemaVersion', '1');
  PRAGMA user_version = 1;
";

/// Match React `SAFE_SLUG_RE` (`/^[a-z0-9][a-z0-9-]*$/`) without pulling in `regex`.
fn is_safe_slug(slug: &str) -> bool {
  let bytes = slug.as_bytes();
  let Some((first, rest)) = bytes.split_first() else {
    return false;
  };
  let is_alnum = |b: &u8| b.is_ascii_lowercase() || b.is_ascii_digit();
  is_alnum(first) && rest.iter().all(|b| is_alnum(b) || *b == b'-')
}

/// Convert `SearchItemKind` to its stored SQLite text value.
fn kind_as_str(kind: SearchItemKind) -> &'static str {
  match kind {
    SearchItemKind::Song => "song",
    SearchItemKind::Presentation => "presentation",
  }
}

/// Build `"<mtimeMs>:<size>"` for `path`, or `None` when metadata or mtime cannot be read.
fn file_stamp(path: &Path) -> Option<String> {
  let meta = fs::metadata(path).ok()?;
  let modified = meta.modified().ok()?;
  let mtime_ms = modified.duration_since(UNIX_EPOCH).ok()?.as_secs_f64() * 1000.0;
  Some(format!("{mtime_ms}:{}", meta.len()))
}

/// Create the search schema tables, metadata row, and `PRAGMA user_version = 1`.
fn init_library_search_schema(conn: &rusqlite::Connection) -> AppResult<()> {
  conn
    .execute_batch(SEARCH_SCHEMA_SQL)
    .map_err(|err| from_sqlite(&err, "Failed to initialize library search schema."))
}

/// Append a suffix such as `"-wal"` or `"-shm"` to a database path.
fn db_sidecar_path(db_path: &Path, suffix: &str) -> PathBuf {
  let mut name: OsString = db_path.as_os_str().to_owned();
  name.push(suffix);
  PathBuf::from(name)
}

/// Best-effort removal of `library.sqlite`, `-wal`, and `-shm`.
fn unlink_search_db_files(db_path: &Path) {
  let _ = fs::remove_file(db_path);
  let _ = fs::remove_file(db_sidecar_path(db_path, "-wal"));
  let _ = fs::remove_file(db_sidecar_path(db_path, "-shm"));
}

/// Return `true` when `haystack` contains any corrupt-SQLite substring (ASCII case-insensitive).
fn contains_corrupt_sqlite_pattern(haystack: &str) -> bool {
  let lower = haystack.to_ascii_lowercase();
  [
    "sqlite_corrupt",
    "sqlite_notadb",
    "database disk image is malformed",
    "file is not a database",
    "no such table",
  ]
  .iter()
  .any(|needle| lower.contains(needle))
}

/// Return `true` when `err` represents a corrupt or uninitialized SQLite database.
///
/// Matches React `isCorruptSqliteError`: `CorruptData` code, or message/detail containing
/// (ASCII case-insensitive) `SQLITE_CORRUPT`, `SQLITE_NOTADB`,
/// `"database disk image is malformed"`, `"file is not a database"`, or `"no such table"`.
#[must_use]
pub fn is_corrupt_sqlite_error(err: &AppError) -> bool {
  if err.code == AppErrorCode::CorruptData {
    return true;
  }
  if contains_corrupt_sqlite_pattern(&err.message) {
    return true;
  }
  err
    .detail
    .as_deref()
    .is_some_and(contains_corrupt_sqlite_pattern)
}

/// Open or create `<library>/library.sqlite` for writing and ensure the search schema exists.
///
/// # Errors
/// Returns `IoError` when the library directory cannot be created or SQLite operations fail,
/// or `CorruptData` when the existing file is not a valid SQLite database.
pub fn open_writable_search_db(paths: &DataPaths) -> AppResult<rusqlite::Connection> {
  fs::create_dir_all(&paths.library_dir).map_err(|err| {
    from_io(
      &err,
      format!(
        "Failed to create library directory: {}",
        paths.library_dir.display()
      ),
    )
  })?;
  let conn = open_database(&paths.library_db)?;
  let version: i64 = conn
    .pragma_query_value(None, "user_version", |row| row.get(0))
    .map_err(|err| from_sqlite(&err, "Failed to read library.sqlite user_version."))?;
  if version != SEARCH_DB_SCHEMA_VERSION {
    init_library_search_schema(&conn)?;
    return Ok(conn);
  }
  let fts_exists: Option<String> = conn
    .query_row(
      "SELECT name FROM sqlite_master WHERE type = 'table' AND name = 'library_fts'",
      [],
      |row| row.get(0),
    )
    .optional()
    .map_err(|err| from_sqlite(&err, "Failed to inspect library.sqlite schema."))?;
  if fts_exists.is_none() {
    init_library_search_schema(&conn)?;
  }
  Ok(conn)
}

/// Insert or replace one indexed record in `library_fts` and `library_hashes`.
///
/// # Errors
/// Returns `CorruptData` or `IoError` mapped via `presenting_infra::error::from_sqlite`.
pub fn upsert_record(conn: &rusqlite::Connection, record: &IndexedRecord) -> AppResult<()> {
  let kind = kind_as_str(record.kind);
  conn
    .execute(
      "DELETE FROM library_fts WHERE item_key = ?1",
      params![record.item_key],
    )
    .map_err(|err| from_sqlite(&err, "Failed to delete stale library_fts row."))?;
  conn
    .execute(
      "INSERT INTO library_fts (item_key, kind, slug, title, author, tags, body) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
      params![
        record.item_key,
        kind,
        record.slug,
        record.title,
        record.author,
        record.tags,
        record.body,
      ],
    )
    .map_err(|err| from_sqlite(&err, "Failed to insert library_fts row."))?;
  conn
    .execute(
      "INSERT OR REPLACE INTO library_hashes (item_key, kind, slug, stamp) VALUES (?1, ?2, ?3, ?4)",
      params![record.item_key, kind, record.slug, record.stamp],
    )
    .map_err(|err| from_sqlite(&err, "Failed to upsert library_hashes row."))?;
  Ok(())
}

/// Remove one indexed record by `item_key` from `library_fts` and `library_hashes`.
///
/// # Errors
/// Returns `CorruptData` or `IoError` mapped via `presenting_infra::error::from_sqlite`.
pub fn delete_record(conn: &rusqlite::Connection, item_key: &str) -> AppResult<()> {
  conn
    .execute(
      "DELETE FROM library_fts WHERE item_key = ?1",
      params![item_key],
    )
    .map_err(|err| from_sqlite(&err, "Failed to delete library_fts row."))?;
  conn
    .execute(
      "DELETE FROM library_hashes WHERE item_key = ?1",
      params![item_key],
    )
    .map_err(|err| from_sqlite(&err, "Failed to delete library_hashes row."))?;
  Ok(())
}

/// Return `"<mtimeMs>:<size>|<mtimeMs>:<size>"` for a song's `song.json` and `lyrics.txt`.
///
/// Returns `None` if either file is missing or its metadata cannot be read.
#[must_use]
pub fn file_stamp_for_song(paths: &DataPaths, slug: &str) -> Option<String> {
  let folder = paths.songs_dir.join(slug);
  let meta_stamp = file_stamp(&folder.join("song.json"))?;
  let lyrics_stamp = file_stamp(&folder.join("lyrics.txt"))?;
  Some(format!("{meta_stamp}|{lyrics_stamp}"))
}

/// Return `"<mtimeMs>:<size>"` for a presentation's `presentation.json`.
///
/// Returns `None` if the file is missing or its metadata cannot be read.
#[must_use]
pub fn file_stamp_for_presentation(paths: &DataPaths, slug: &str) -> Option<String> {
  file_stamp(&paths.presentations_dir.join(slug).join("presentation.json"))
}

/// Read and extract a searchable song record from disk, or `None` for invalid/missing entries.
#[must_use]
pub fn read_song_record_from_disk(paths: &DataPaths, slug: &str) -> Option<IndexedRecord> {
  if !is_safe_slug(slug) {
    return None;
  }
  let folder = paths.songs_dir.join(slug);
  let meta_path = folder.join("song.json");
  let lyrics_path = folder.join("lyrics.txt");
  let meta_stamp = file_stamp(&meta_path)?;
  let lyrics_stamp = file_stamp(&lyrics_path)?;
  let meta = read_json::<Value, _>(&meta_path, |value| {
    migrate_json(value, 1, &[]).map(|(migrated, _)| migrated)
  })
  .ok()?
  .data;
  let lyrics_raw = fs::read_to_string(&lyrics_path).ok()?;
  let title = meta.get("title")?.as_str()?;
  let author = meta.get("author").and_then(Value::as_str);
  let max_lines_per_slide = meta
    .get("maxLinesPerSlide")
    .and_then(Value::as_u64)
    .and_then(|value| u32::try_from(value).ok())
    .or(Some(2));
  let tags: Vec<String> = meta
    .get("tags")
    .and_then(Value::as_array)
    .map(|items| {
      items
        .iter()
        .filter_map(Value::as_str)
        .map(str::to_string)
        .collect()
    })
    .unwrap_or_default();
  let stamp = format!("{meta_stamp}|{lyrics_stamp}");
  Some(extract_song_search_fields(
    SongSearchInput {
      slug,
      title,
      author,
      tags: &tags,
      lyrics_raw: &lyrics_raw,
      max_lines_per_slide,
    },
    &stamp,
  ))
}

/// Read and extract a searchable presentation record from disk, or `None` for invalid/missing entries.
#[must_use]
pub fn read_presentation_record_from_disk(paths: &DataPaths, slug: &str) -> Option<IndexedRecord> {
  if !is_safe_slug(slug) {
    return None;
  }
  let deck_path = paths.presentations_dir.join(slug).join("presentation.json");
  let stamp = file_stamp(&deck_path)?;
  let raw = read_json::<Value, _>(&deck_path, |value| {
    migrate_json(value, 1, &[]).map(|(migrated, _)| migrated)
  })
  .ok()?
  .data;
  if raw.get("title").and_then(Value::as_str).is_none()
    || raw.get("sections").and_then(Value::as_array).is_none()
  {
    return None;
  }
  let mut presentation: Presentation = serde_json::from_value(raw).ok()?;
  presentation.slug = slug.to_string();
  Some(extract_presentation_search_fields(&presentation, &stamp))
}

/// Return sorted subfolder names matching `^[a-z0-9][a-z0-9-]*$`; a missing folder returns `[]`.
#[must_use]
pub fn list_subdir_slugs(dir: &Path) -> Vec<String> {
  let Ok(entries) = fs::read_dir(dir) else {
    return Vec::new();
  };
  let mut slugs: Vec<String> = entries
    .filter_map(Result::ok)
    .filter(|entry| entry.file_type().ok().is_some_and(|ft| ft.is_dir()))
    .filter_map(|entry| entry.file_name().into_string().ok())
    .filter(|name| is_safe_slug(name))
    .collect();
  slugs.sort();
  slugs
}

/// Delete `library.sqlite` (and `-wal`/`-shm`) and rebuild the full FTS5 index from disk.
///
/// # Errors
/// Returns `IoError` or `CorruptData` when opening the database or writing indexed rows fails.
pub fn rebuild_search_index(paths: &DataPaths) -> AppResult<RebuildSearchIndexResult> {
  let started = Instant::now();
  unlink_search_db_files(&paths.library_db);

  let song_slugs = list_subdir_slugs(&paths.songs_dir);
  let presentation_slugs = list_subdir_slugs(&paths.presentations_dir);

  let song_records: Vec<IndexedRecord> = song_slugs
    .iter()
    .filter_map(|slug| read_song_record_from_disk(paths, slug))
    .collect();
  let presentation_records: Vec<IndexedRecord> = presentation_slugs
    .iter()
    .filter_map(|slug| read_presentation_record_from_disk(paths, slug))
    .collect();

  let conn = open_writable_search_db(paths)?;
  let tx = conn
    .unchecked_transaction()
    .map_err(|err| from_sqlite(&err, "Failed to begin search index transaction."))?;
  for record in song_records.iter().chain(presentation_records.iter()) {
    upsert_record(&tx, record)?;
  }
  tx.commit()
    .map_err(|err| from_sqlite(&err, "Failed to commit search index transaction."))?;

  Ok(RebuildSearchIndexResult {
    songs_indexed: u32::try_from(song_records.len()).unwrap_or(u32::MAX),
    presentations_indexed: u32::try_from(presentation_records.len()).unwrap_or(u32::MAX),
    duration_ms: u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
  })
}

/// Format the composite `library_hashes` / `library_fts` key for an item.
fn item_key(kind: SearchItemKind, slug: &str) -> String {
  format!("{}:{slug}", kind_as_str(kind))
}

/// Run a single write closure against `library.sqlite`, rebuilding the index on corrupt errors.
fn run_write_or_rebuild<F>(paths: &DataPaths, write: F) -> AppResult<()>
where
  F: FnOnce(&rusqlite::Connection) -> AppResult<()>,
{
  let conn = match open_writable_search_db(paths) {
    Ok(conn) => conn,
    Err(err) if is_corrupt_sqlite_error(&err) => {
      let _ = rebuild_search_index(paths)?;
      return Ok(());
    }
    Err(err) => return Err(err),
  };

  match write(&conn) {
    Ok(()) => Ok(()),
    Err(err) if is_corrupt_sqlite_error(&err) => {
      drop(conn);
      let _ = rebuild_search_index(paths)?;
      Ok(())
    }
    Err(err) => Err(err),
  }
}

/// Execute the incremental sync queries and transactional writes on an open connection.
fn sync_with_conn(
  conn: &rusqlite::Connection,
  paths: &DataPaths,
  started: Instant,
) -> AppResult<RebuildSearchIndexResult> {
  let mut stmt = conn
    .prepare("SELECT item_key, stamp FROM library_hashes")
    .map_err(|err| from_sqlite(&err, "Failed to query library_hashes."))?;
  let rows = stmt
    .query_map([], |row| {
      Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
    })
    .map_err(|err| from_sqlite(&err, "Failed to read library_hashes rows."))?;

  let mut existing_stamps: HashMap<String, String> = HashMap::new();
  for row in rows {
    let (key, stamp) =
      row.map_err(|err| from_sqlite(&err, "Failed to decode library_hashes row."))?;
    existing_stamps.insert(key, stamp);
  }
  drop(stmt);

  let song_slugs = list_subdir_slugs(&paths.songs_dir);
  let presentation_slugs = list_subdir_slugs(&paths.presentations_dir);

  let mut live_keys: HashSet<String> = HashSet::new();
  let mut to_upsert: Vec<IndexedRecord> = Vec::new();
  let mut songs_count: u32 = 0;
  let mut presentations_count: u32 = 0;

  for slug in &song_slugs {
    let key = item_key(SearchItemKind::Song, slug);
    let Some(stamp) = file_stamp_for_song(paths, slug) else {
      continue;
    };
    live_keys.insert(key.clone());
    songs_count = songs_count.saturating_add(1);
    if existing_stamps.get(&key).map(String::as_str) != Some(stamp.as_str())
      && let Some(record) = read_song_record_from_disk(paths, slug)
    {
      to_upsert.push(record);
    }
  }

  for slug in &presentation_slugs {
    let key = item_key(SearchItemKind::Presentation, slug);
    let Some(stamp) = file_stamp_for_presentation(paths, slug) else {
      continue;
    };
    live_keys.insert(key.clone());
    presentations_count = presentations_count.saturating_add(1);
    if existing_stamps.get(&key).map(String::as_str) != Some(stamp.as_str())
      && let Some(record) = read_presentation_record_from_disk(paths, slug)
    {
      to_upsert.push(record);
    }
  }

  let to_delete: Vec<String> = existing_stamps
    .keys()
    .filter(|key| !live_keys.contains(*key))
    .cloned()
    .collect();

  if !to_upsert.is_empty() || !to_delete.is_empty() {
    let tx = conn
      .unchecked_transaction()
      .map_err(|err| from_sqlite(&err, "Failed to begin search index sync transaction."))?;
    for key in &to_delete {
      delete_record(&tx, key)?;
    }
    for record in &to_upsert {
      upsert_record(&tx, record)?;
    }
    tx.commit()
      .map_err(|err| from_sqlite(&err, "Failed to commit search index sync transaction."))?;
  }

  Ok(RebuildSearchIndexResult {
    songs_indexed: songs_count,
    presentations_indexed: presentations_count,
    duration_ms: u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
  })
}

/// Incrementally synchronize `library.sqlite` with canonical files on disk.
///
/// Rebuilds the entire index when `library.sqlite` is corrupt or uninitialized.
///
/// # Errors
/// Returns `IoError` when database operations fail with a non-corrupt error.
pub fn sync_search_index(paths: &DataPaths) -> AppResult<RebuildSearchIndexResult> {
  let started = Instant::now();
  let conn = match open_writable_search_db(paths) {
    Ok(conn) => conn,
    Err(err) if is_corrupt_sqlite_error(&err) => return rebuild_search_index(paths),
    Err(err) => return Err(err),
  };

  match sync_with_conn(&conn, paths, started) {
    Ok(result) => Ok(result),
    Err(err) if is_corrupt_sqlite_error(&err) => {
      drop(conn);
      rebuild_search_index(paths)
    }
    Err(err) => Err(err),
  }
}

/// Incrementally upsert a single `Song` into `library.sqlite`.
///
/// Rebuilds the entire index when `library.sqlite` is corrupt or uninitialized.
///
/// # Errors
/// Returns `IoError` when database operations fail with a non-corrupt error.
pub fn upsert_song_in_index(paths: &DataPaths, song: &Song) -> AppResult<()> {
  let stamp = file_stamp_for_song(paths, &song.slug).unwrap_or_default();
  let record = extract_song_search_fields(
    SongSearchInput {
      slug: &song.slug,
      title: &song.title,
      author: song.author.as_deref(),
      tags: &song.tags,
      lyrics_raw: &song.lyrics_raw,
      max_lines_per_slide: song.max_lines_per_slide,
    },
    &stamp,
  );
  run_write_or_rebuild(paths, |conn| upsert_record(conn, &record))
}

/// Incrementally upsert a single `Presentation` into `library.sqlite`.
///
/// Rebuilds the entire index when `library.sqlite` is corrupt or uninitialized.
///
/// # Errors
/// Returns `IoError` when database operations fail with a non-corrupt error.
pub fn upsert_presentation_in_index(
  paths: &DataPaths,
  presentation: &Presentation,
) -> AppResult<()> {
  let stamp = file_stamp_for_presentation(paths, &presentation.slug).unwrap_or_default();
  let record = extract_presentation_search_fields(presentation, &stamp);
  run_write_or_rebuild(paths, |conn| upsert_record(conn, &record))
}

/// Remove a deleted `Song` or `Presentation` from `library.sqlite`.
///
/// Rebuilds the entire index when `library.sqlite` is corrupt or uninitialized.
///
/// # Errors
/// Returns `IoError` when database operations fail with a non-corrupt error.
pub fn remove_search_item(paths: &DataPaths, kind: SearchItemKind, slug: &str) -> AppResult<()> {
  let key = item_key(kind, slug);
  run_write_or_rebuild(paths, |conn| delete_record(conn, &key))
}

struct SearchRow {
  kind: SearchItemKind,
  slug: String,
  title: String,
  score: f64,
}

fn parse_item_kind(raw: &str) -> AppResult<SearchItemKind> {
  match raw {
    "song" => Ok(SearchItemKind::Song),
    "presentation" => Ok(SearchItemKind::Presentation),
    other => Err(AppError::new(
      AppErrorCode::CorruptData,
      format!("Unknown search item kind in library_fts: {other}"),
    )),
  }
}

fn run_fts_query(
  conn: &rusqlite::Connection,
  match_expr: &str,
  kind: Option<SearchItemKind>,
) -> AppResult<Vec<SearchRow>> {
  let (sql, kind_filter) = if let Some(kind) = kind {
    (
      "SELECT item_key, kind, slug, title, bm25(library_fts, 10.0, 4.0, 3.0, 1.0) AS score
       FROM library_fts
       WHERE library_fts MATCH ?1 AND kind = ?2
       ORDER BY score ASC, title COLLATE NOCASE ASC",
      Some(kind_as_str(kind)),
    )
  } else {
    (
      "SELECT item_key, kind, slug, title, bm25(library_fts, 10.0, 4.0, 3.0, 1.0) AS score
       FROM library_fts
       WHERE library_fts MATCH ?1
       ORDER BY score ASC, title COLLATE NOCASE ASC",
      None,
    )
  };

  let mut stmt = conn
    .prepare(sql)
    .map_err(|err| from_sqlite(&err, "Failed to prepare library_fts query."))?;

  let mut decode = |row: &rusqlite::Row<'_>| -> rusqlite::Result<(String, String, String, f64)> {
    Ok((
      row.get::<_, String>(1)?,
      row.get::<_, String>(2)?,
      row.get::<_, String>(3)?,
      row.get::<_, f64>(4)?,
    ))
  };

  let raw_rows: Vec<(String, String, String, f64)> = if let Some(kind_str) = kind_filter {
    let iter = stmt
      .query_map(params![match_expr, kind_str], &mut decode)
      .map_err(|err| from_sqlite(&err, "Failed to execute library_fts query."))?;
    iter
      .collect::<Result<Vec<_>, _>>()
      .map_err(|err| from_sqlite(&err, "Failed to read library_fts row."))?
  } else {
    let iter = stmt
      .query_map(params![match_expr], &mut decode)
      .map_err(|err| from_sqlite(&err, "Failed to execute library_fts query."))?;
    iter
      .collect::<Result<Vec<_>, _>>()
      .map_err(|err| from_sqlite(&err, "Failed to read library_fts row."))?
  };

  raw_rows
    .into_iter()
    .map(|(raw_kind, slug, title, score)| {
      Ok(SearchRow {
        kind: parse_item_kind(&raw_kind)?,
        slug,
        title,
        score,
      })
    })
    .collect()
}

fn to_remote_song_hit(song: &SongSummary) -> RemoteSongHit {
  RemoteSongHit {
    slug: song.slug.clone(),
    title: song.title.clone(),
    author: song
      .author
      .as_deref()
      .filter(|value| !value.is_empty())
      .map(str::to_string),
    key: song
      .key
      .as_deref()
      .filter(|value| !value.is_empty())
      .map(str::to_string),
  }
}

/// Query `library.sqlite` FTS5 index with NFC-normalized, diacritic-insensitive prefix matching.
///
/// Automatically builds or rebuilds `library.sqlite` when missing or corrupt.
///
/// # Errors
/// Returns `IoError` or `CorruptData` when opening, rebuilding, or querying the index fails.
pub fn query_search_index(
  paths: &DataPaths,
  raw_query: &str,
  kind: Option<SearchItemKind>,
) -> AppResult<SearchLibraryResponse> {
  let Some(match_expr) = build_fts_match_query(raw_query) else {
    return Ok(SearchLibraryResponse {
      query: raw_query.to_string(),
      song_slugs: Vec::new(),
      presentation_slugs: Vec::new(),
      hits: Vec::new(),
    });
  };

  let rows = match open_database_readonly(&paths.library_db)
    .and_then(|conn| run_fts_query(&conn, &match_expr, kind))
  {
    Ok(rows) => rows,
    Err(err) if err.code == AppErrorCode::NotFound || is_corrupt_sqlite_error(&err) => {
      let _ = rebuild_search_index(paths)?;
      let conn = open_database_readonly(&paths.library_db)?;
      run_fts_query(&conn, &match_expr, kind)?
    }
    Err(err) => return Err(err),
  };

  let prefix_needle = fold_search_text(raw_query);
  let mut ranked: Vec<(SearchRow, u8, String)> = rows
    .into_iter()
    .map(|row| {
      let title_key = fold_search_text(&row.title);
      let prefix_tier = if !prefix_needle.is_empty() && title_key.starts_with(&prefix_needle) {
        0
      } else {
        1
      };
      (row, prefix_tier, title_key)
    })
    .collect();

  ranked.sort_by(|a, b| {
    a.1
      .cmp(&b.1)
      .then_with(|| a.0.score.total_cmp(&b.0.score))
      .then_with(|| a.2.cmp(&b.2))
  });

  let mut song_slugs: Vec<String> = Vec::new();
  let mut presentation_slugs: Vec<String> = Vec::new();
  let mut hits: Vec<SearchLibraryHit> = Vec::with_capacity(ranked.len());

  for (row, _, _) in ranked {
    hits.push(SearchLibraryHit {
      kind: row.kind,
      slug: row.slug.clone(),
      rank: row.score,
    });
    match row.kind {
      SearchItemKind::Song => song_slugs.push(row.slug),
      SearchItemKind::Presentation => presentation_slugs.push(row.slug),
    }
  }

  Ok(SearchLibraryResponse {
    query: raw_query.to_string(),
    song_slugs,
    presentation_slugs,
    hits,
  })
}

/// Search songs for the phone remote using the FTS5 index when `text` is non-blank.
///
/// Returns up to `limit` non-corrupt `RemoteSongHit` entries in relevance order, or sorted
/// alphabetically by folded title when `text` is blank.
///
/// # Errors
/// Returns `IoError` or `CorruptData` when querying or rebuilding the search index fails.
pub fn search_remote_songs(
  paths: &DataPaths,
  songs: &[SongSummary],
  text: &str,
  limit: usize,
) -> AppResult<Vec<RemoteSongHit>> {
  let mut by_slug: HashMap<&str, &SongSummary> = HashMap::new();
  for song in songs {
    if song.corrupt != Some(true) {
      by_slug.entry(song.slug.as_str()).or_insert(song);
    }
  }

  let trimmed = js_trim(text);
  if trimmed.is_empty() {
    let mut entries: Vec<(&SongSummary, String)> = by_slug
      .into_values()
      .map(|song| (song, fold_search_text(&song.title)))
      .collect();
    entries.sort_by(|a, b| a.1.cmp(&b.1));
    return Ok(
      entries
        .into_iter()
        .take(limit)
        .map(|(song, _)| to_remote_song_hit(song))
        .collect(),
    );
  }

  let result = query_search_index(paths, trimmed, Some(SearchItemKind::Song))?;
  let mut hits: Vec<RemoteSongHit> = Vec::new();
  for slug in result.song_slugs {
    if hits.len() >= limit {
      break;
    }
    if let Some(song) = by_slug.get(slug.as_str()) {
      hits.push(to_remote_song_hit(song));
    }
  }
  Ok(hits)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
  use super::*;
  use presenting_infra::paths::resolve_data_paths;
  use serde_json::json;

  const B: &str = "\u{feff}";
  const N: &str = "\u{85}";

  #[test]
  fn trimq_search_remote() {
    let dir = tempfile::tempdir().unwrap();
    let paths = resolve_data_paths(dir.path(), None).unwrap();
    for (slug, title) in [
      ("kasih-setia", "Kasih Setia"),
      ("amazing-grace", "Amazing Grace"),
    ] {
      let folder = paths.songs_dir.join(slug);
      fs::create_dir_all(&folder).unwrap();
      fs::write(
        folder.join("song.json"),
        json!({"schemaVersion":1,"title":title,"tags":[],"collections":[]}).to_string(),
      )
      .unwrap();
      fs::write(folder.join("lyrics.txt"), "[Verse 1]\nHello world\n").unwrap();
    }
    rebuild_search_index(&paths).unwrap();
    let songs: Vec<SongSummary> = ["kasih-setia", "amazing-grace"]
      .iter()
      .map(|slug| {
        serde_json::from_value(
          json!({"slug":slug,"title":slug,"tags":[],"collections":[],"slideCount":1}),
        )
        .unwrap()
      })
      .collect();
    let slugs = |q: &str| -> Vec<String> {
      search_remote_songs(&paths, &songs, q, 20)
        .unwrap()
        .into_iter()
        .map(|hit| hit.slug)
        .collect()
    };
    let both = vec!["amazing-grace".to_string(), "kasih-setia".to_string()];
    let grace = vec!["amazing-grace".to_string()];
    assert_eq!(slugs(""), both);
    assert_eq!(slugs(" "), both);
    assert_eq!(slugs(B), both);
    assert_eq!(slugs(N), Vec::<String>::new());
    assert_eq!(slugs(&format!("{B}grace{B}")), grace);
    assert_eq!(slugs(&format!("{N}grace")), grace);
  }
}
