#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;

use presenting_core::{AppError, AppErrorCode};
use presenting_infra::paths::{DataPaths, resolve_data_paths};
use presenting_services::search::{
  file_stamp_for_song, is_corrupt_sqlite_error, rebuild_search_index,
};

fn write_song(paths: &DataPaths, slug: &str, meta_json: &str, lyrics: &str) {
  let dir = paths.songs_dir.join(slug);
  fs::create_dir_all(&dir).unwrap();
  fs::write(dir.join("song.json"), meta_json).unwrap();
  fs::write(dir.join("lyrics.txt"), lyrics).unwrap();
}

fn write_pres(paths: &DataPaths, slug: &str, json: &str) {
  let dir = paths.presentations_dir.join(slug);
  fs::create_dir_all(&dir).unwrap();
  fs::write(dir.join("presentation.json"), json).unwrap();
}

fn fts_slugs(paths: &DataPaths, match_expr: &str) -> Vec<String> {
  let conn = rusqlite::Connection::open(&paths.library_db).unwrap();
  let mut stmt = conn
    .prepare("SELECT slug FROM library_fts WHERE library_fts MATCH ?1 ORDER BY slug")
    .unwrap();
  let rows = stmt
    .query_map([match_expr], |row| row.get::<_, String>(0))
    .unwrap();
  rows.map(|r| r.unwrap()).collect()
}

fn seed_valid_items(paths: &DataPaths) {
  write_song(
    paths,
    "kasih-setia",
    r#"{"schemaVersion":1,"title":"Kásih Setia","author":"Wira Negara","tags":["Penyembahan"],"collections":[]}"#,
    "[Verse 1]\nTuhan sungguh baik\nDalam hidupku",
  );
  write_song(
    paths,
    "amazing-grace",
    r#"{"schemaVersion":1,"title":"Amazing Grace","author":"John Newton","tags":["Hymn"],"collections":[]}"#,
    "[Verse 1]\nAmazing grace how sweet the sound\n[Chorus]\nKasih Tuhan kekal selamanya",
  );
  write_pres(
    paths,
    "sunday-announcements",
    r#"{"schemaVersion":1,"slug":"sunday-announcements","title":"Sunday Announcements","tags":["Announcements","Youth"],"collections":[],"sections":[{"id":"sec-1","label":"Slide 1","type":"other","slides":[{"id":"s1","lines":["Youth Camp Registration closes Friday"]}]}],"createdAt":"","updatedAt":""}"#,
  );
}

#[test]
fn search_rebuild_indexes_songs_and_presentations() {
  let temp = tempfile::tempdir().unwrap();
  let paths = resolve_data_paths(temp.path(), None).unwrap();
  seed_valid_items(&paths);

  let result = rebuild_search_index(&paths).unwrap();
  assert_eq!(result.songs_indexed, 2);
  assert_eq!(result.presentations_indexed, 1);

  assert_eq!(
    fts_slugs(&paths, "\"kasih\"*"),
    vec!["amazing-grace", "kasih-setia"]
  );
  assert_eq!(fts_slugs(&paths, "\"newton\"*"), vec!["amazing-grace"]);
  assert_eq!(fts_slugs(&paths, "\"penyembahan\"*"), vec!["kasih-setia"]);
  assert_eq!(
    fts_slugs(&paths, "\"youth\"* \"camp\"*"),
    vec!["sunday-announcements"]
  );
}

#[test]
fn search_rebuild_skips_bad_entries() {
  let temp = tempfile::tempdir().unwrap();
  let paths = resolve_data_paths(temp.path(), None).unwrap();
  seed_valid_items(&paths);

  write_song(
    &paths,
    "Bad_Name",
    r#"{"schemaVersion":1,"title":"Bad Name","tags":[],"collections":[]}"#,
    "[Verse 1]\nHello",
  );
  write_song(
    &paths,
    "old-schema",
    r#"{"schemaVersion":0,"title":"Old Schema","tags":[],"collections":[]}"#,
    "[Verse 1]\nHello",
  );
  let no_lyrics_dir = paths.songs_dir.join("no-lyrics");
  fs::create_dir_all(&no_lyrics_dir).unwrap();
  fs::write(
    no_lyrics_dir.join("song.json"),
    r#"{"schemaVersion":1,"title":"No Lyrics","tags":[],"collections":[]}"#,
  )
  .unwrap();
  write_pres(
    &paths,
    "no-sections",
    r#"{"schemaVersion":1,"slug":"no-sections","title":"No Sections","tags":[],"collections":[],"createdAt":"","updatedAt":""}"#,
  );

  let result = rebuild_search_index(&paths).unwrap();
  assert_eq!(result.songs_indexed, 2);
  assert_eq!(result.presentations_indexed, 1);
}

#[test]
fn search_rebuild_replaces_corrupt_db() {
  let temp = tempfile::tempdir().unwrap();
  let paths = resolve_data_paths(temp.path(), None).unwrap();
  seed_valid_items(&paths);

  fs::create_dir_all(&paths.library_dir).unwrap();
  fs::write(&paths.library_db, "not-a-valid-sqlite-database").unwrap();

  let result = rebuild_search_index(&paths).unwrap();
  assert_eq!(result.songs_indexed, 2);

  let conn = rusqlite::Connection::open(&paths.library_db).unwrap();
  let user_version: i64 = conn
    .pragma_query_value(None, "user_version", |row| row.get(0))
    .unwrap();
  assert_eq!(user_version, 1);
  let meta_version: String = conn
    .query_row(
      "SELECT value FROM library_meta WHERE key = 'schemaVersion'",
      [],
      |row| row.get(0),
    )
    .unwrap();
  assert_eq!(meta_version, "1");
}

#[test]
fn search_rebuild_stamps() {
  let temp = tempfile::tempdir().unwrap();
  let paths = resolve_data_paths(temp.path(), None).unwrap();
  seed_valid_items(&paths);

  let _ = rebuild_search_index(&paths).unwrap();

  let stamp = file_stamp_for_song(&paths, "kasih-setia").expect("stamp should exist");
  assert_eq!(stamp.matches('|').count(), 1);

  let conn = rusqlite::Connection::open(&paths.library_db).unwrap();
  let db_stamp: String = conn
    .query_row(
      "SELECT stamp FROM library_hashes WHERE item_key = 'song:kasih-setia'",
      [],
      |row| row.get(0),
    )
    .unwrap();
  assert_eq!(stamp, db_stamp);
  assert_eq!(file_stamp_for_song(&paths, "missing-slug"), None);
}

#[test]
fn search_rebuild_corrupt_error_check() {
  assert!(is_corrupt_sqlite_error(
    &AppError::new(AppErrorCode::IoError, "x").with_detail("SQLITE_NOTADB: file is not a database")
  ));
  assert!(is_corrupt_sqlite_error(&AppError::new(
    AppErrorCode::IoError,
    "no such table: library_fts"
  )));
  assert!(is_corrupt_sqlite_error(&AppError::new(
    AppErrorCode::CorruptData,
    "y"
  )));
  assert!(!is_corrupt_sqlite_error(&AppError::new(
    AppErrorCode::IoError,
    "disk full"
  )));
}
