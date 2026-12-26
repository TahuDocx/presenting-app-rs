#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;

use presenting_core::content::{Presentation, Song};
use presenting_core::search::SearchItemKind;
use presenting_infra::paths::{DataPaths, resolve_data_paths};
use presenting_services::search::{
  remove_search_item, sync_search_index, upsert_presentation_in_index, upsert_song_in_index,
};
use serde_json::json;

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

#[test]
fn search_sync_upsert_replaces_song_row() {
  let temp = tempfile::tempdir().unwrap();
  let paths = resolve_data_paths(temp.path(), None).unwrap();

  write_song(
    &paths,
    "original-title",
    r#"{"schemaVersion":1,"slug":"original-title","title":"Original Title","tags":[],"collections":[]}"#,
    "Alpha beta gamma",
  );
  let created: Song = serde_json::from_value(json!({
    "schemaVersion": 1,
    "slug": "original-title",
    "title": "Original Title",
    "tags": [],
    "collections": [],
    "lyricsRaw": "Alpha beta gamma",
    "sections": []
  }))
  .unwrap();
  upsert_song_in_index(&paths, &created).unwrap();
  assert_eq!(fts_slugs(&paths, "\"alpha\"*"), vec!["original-title"]);

  write_song(
    &paths,
    "original-title",
    r#"{"schemaVersion":1,"slug":"original-title","title":"Original Title","tags":[],"collections":[]}"#,
    "[Verse 1]\nOmega delta epsilon",
  );
  let updated: Song = serde_json::from_value(json!({
    "schemaVersion": 1,
    "slug": "original-title",
    "title": "Original Title",
    "tags": [],
    "collections": [],
    "lyricsRaw": "[Verse 1]\nOmega delta epsilon",
    "sections": []
  }))
  .unwrap();
  upsert_song_in_index(&paths, &updated).unwrap();
  assert_eq!(fts_slugs(&paths, "\"alpha\"*"), Vec::<String>::new());
  assert_eq!(fts_slugs(&paths, "\"omega\"*"), vec!["original-title"]);
}

#[test]
fn search_sync_presentation_upsert_and_remove() {
  let temp = tempfile::tempdir().unwrap();
  let paths = resolve_data_paths(temp.path(), None).unwrap();

  let pres_json = json!({
    "schemaVersion": 1,
    "slug": "sermon-notes",
    "title": "Sermon Notes",
    "tags": [],
    "collections": [],
    "sections": [
      {
        "id": "sec-1",
        "label": "Slide 1",
        "type": "other",
        "slides": [
          {
            "id": "s1",
            "lines": ["Faithfulness"]
          }
        ]
      }
    ],
    "createdAt": "",
    "updatedAt": ""
  });
  write_pres(&paths, "sermon-notes", &pres_json.to_string());
  let pres: Presentation = serde_json::from_value(pres_json).unwrap();
  upsert_presentation_in_index(&paths, &pres).unwrap();
  assert_eq!(fts_slugs(&paths, "\"faithfulness\"*"), vec!["sermon-notes"]);

  let updated_json = json!({
    "schemaVersion": 1,
    "slug": "sermon-notes",
    "title": "Sermon Notes",
    "tags": [],
    "collections": [],
    "sections": [
      {
        "id": "sec-1",
        "label": "Slide 1",
        "type": "other",
        "slides": [
          {
            "id": "s1",
            "lines": ["Perseverance"],
            "elements": [
              {
                "id": "t1",
                "type": "text",
                "x": 0.0,
                "y": 0.0,
                "w": 1.0,
                "h": 1.0,
                "z": 1,
                "style": {},
                "text": "Perseverance"
              }
            ]
          }
        ]
      }
    ],
    "createdAt": "",
    "updatedAt": ""
  });
  write_pres(&paths, "sermon-notes", &updated_json.to_string());
  let updated: Presentation = serde_json::from_value(updated_json).unwrap();
  upsert_presentation_in_index(&paths, &updated).unwrap();
  assert_eq!(fts_slugs(&paths, "\"faithfulness\"*"), Vec::<String>::new());
  assert_eq!(fts_slugs(&paths, "\"perseverance\"*"), vec!["sermon-notes"]);

  remove_search_item(&paths, SearchItemKind::Presentation, "sermon-notes").unwrap();
  assert_eq!(fts_slugs(&paths, "\"perseverance\"*"), Vec::<String>::new());
}

#[test]
fn search_sync_picks_up_external_changes() {
  let temp = tempfile::tempdir().unwrap();
  let paths = resolve_data_paths(temp.path(), None).unwrap();

  write_song(
    &paths,
    "original-title",
    r#"{"schemaVersion":1,"slug":"original-title","title":"Original Title","tags":[],"collections":[]}"#,
    "[Verse 1]\nOmega delta epsilon",
  );
  let song: Song = serde_json::from_value(json!({
    "schemaVersion": 1,
    "slug": "original-title",
    "title": "Original Title",
    "tags": [],
    "collections": [],
    "lyricsRaw": "[Verse 1]\nOmega delta epsilon",
    "sections": []
  }))
  .unwrap();
  upsert_song_in_index(&paths, &song).unwrap();

  fs::remove_dir_all(paths.songs_dir.join("original-title")).unwrap();
  write_song(
    &paths,
    "external-song",
    r#"{"schemaVersion":1,"title":"External Song","tags":[],"collections":[]}"#,
    "[Verse 1]\nSynced from disk directly",
  );

  let first = sync_search_index(&paths).unwrap();
  assert_eq!(first.songs_indexed, 1);
  assert_eq!(fts_slugs(&paths, "\"omega\"*"), Vec::<String>::new());
  assert_eq!(fts_slugs(&paths, "\"synced\"*"), vec!["external-song"]);

  let second = sync_search_index(&paths).unwrap();
  assert_eq!(second.songs_indexed, 1);
  let conn = rusqlite::Connection::open(&paths.library_db).unwrap();
  let count: i64 = conn
    .query_row("SELECT COUNT(*) FROM library_hashes", [], |row| row.get(0))
    .unwrap();
  assert_eq!(count, 1);
}

#[test]
fn search_sync_rebuilds_when_corrupt() {
  let temp = tempfile::tempdir().unwrap();
  let paths = resolve_data_paths(temp.path(), None).unwrap();

  write_song(
    &paths,
    "resilient-song",
    r#"{"schemaVersion":1,"slug":"resilient-song","title":"Resilient Song","tags":[],"collections":[]}"#,
    "Unbreakable hope",
  );
  let song: Song = serde_json::from_value(json!({
    "schemaVersion": 1,
    "slug": "resilient-song",
    "title": "Resilient Song",
    "tags": [],
    "collections": [],
    "lyricsRaw": "Unbreakable hope",
    "sections": []
  }))
  .unwrap();

  fs::create_dir_all(&paths.library_dir).unwrap();
  fs::write(&paths.library_db, "not-a-valid-sqlite-database").unwrap();
  upsert_song_in_index(&paths, &song).unwrap();
  assert_eq!(
    fts_slugs(&paths, "\"unbreakable\"*"),
    vec!["resilient-song"]
  );

  fs::write(&paths.library_db, "not-a-valid-sqlite-database").unwrap();
  remove_search_item(&paths, SearchItemKind::Song, "x").unwrap();

  fs::write(&paths.library_db, "not-a-valid-sqlite-database").unwrap();
  let synced = sync_search_index(&paths).unwrap();
  assert_eq!(synced.songs_indexed, 1);
}
