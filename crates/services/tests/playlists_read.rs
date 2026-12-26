#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;

use presenting_core::AppErrorCode;
use presenting_core::service::ServiceItem;
use presenting_infra::paths::resolve_data_paths;
use presenting_services::playlists::{
  CURRENT_PLAYLIST_SCHEMA_VERSION, create_playlist, list_playlists, playlist_file_path,
  random_short_id, read_playlist, sanitize_playlist_slug,
};
use serde_json::{Value, json};
use tempfile::TempDir;

fn mixed_items() -> Vec<ServiceItem> {
  serde_json::from_value(json!([
    {
      "id": "item-1",
      "kind": "song",
      "title": "Amazing Grace",
      "subtitle": "Key G",
      "songSlug": "amazing-grace",
      "note": "Acoustic intro"
    },
    {
      "id": "item-2",
      "kind": "verse",
      "title": "John 3:16-17 (KJV)",
      "subtitle": "2 verses",
      "bibleRef": {
        "translationId": "kjv",
        "translationAbbreviation": "KJV",
        "reference": "John 3:16-17",
        "verses": [
          { "bookId": 43, "bookName": "John", "chapter": 3, "verse": 16, "text": "For God so loved the world." },
          { "bookId": 43, "bookName": "John", "chapter": 3, "verse": 17, "text": "For God sent not his Son." }
        ]
      }
    },
    {
      "id": "item-3",
      "kind": "media",
      "title": "DuskWorship.mp4",
      "subtitle": "Background Video",
      "mediaId": "med-1",
      "mediaKind": "video",
      "mediaSrc": "media://local/DuskWorship.mp4",
      "durationSec": 30
    },
    {
      "id": "item-4",
      "kind": "note",
      "title": "Benediction",
      "note": "Pastor steps up — dim house lights"
    }
  ]))
  .unwrap()
}

#[test]
fn playlist_read_create_list_read() {
  let dir = TempDir::new().unwrap();
  let paths = resolve_data_paths(dir.path(), None).unwrap();

  let initial = list_playlists(&paths).unwrap();
  assert!(initial.playlists.is_empty());
  assert_eq!(initial.corrupt_count, 0);

  let created = create_playlist(&paths, "Sunday Morning Service", &mixed_items()).unwrap();
  assert_eq!(created.name, "Sunday Morning Service");
  assert_eq!(created.schema_version, CURRENT_PLAYLIST_SCHEMA_VERSION);
  assert_eq!(created.items.len(), 4);

  let listed = list_playlists(&paths).unwrap();
  assert_eq!(listed.corrupt_count, 0);
  assert_eq!(listed.playlists.len(), 1);
  assert_eq!(listed.playlists[0].item_count, 4);

  let loaded = read_playlist(&paths, &created.id).unwrap();
  let ids: Vec<&str> = loaded.items.iter().map(|i| i.id.as_str()).collect();
  assert_eq!(ids, vec!["item-1", "item-2", "item-3", "item-4"]);
  assert_eq!(
    loaded.items[3].note.as_deref(),
    Some("Pastor steps up — dim house lights")
  );
}

#[test]
fn playlist_read_corrupt_listed() {
  let dir = TempDir::new().unwrap();
  let paths = resolve_data_paths(dir.path(), None).unwrap();

  create_playlist(&paths, "Valid Service", &[]).unwrap();
  fs::write(paths.playlists_dir.join("broken.json"), "{not valid json").unwrap();

  let listed = list_playlists(&paths).unwrap();
  assert_eq!(listed.corrupt_count, 1);
  assert!(
    listed
      .playlists
      .iter()
      .any(|pl| pl.name == "Valid Service" && pl.corrupt != Some(true))
  );
  assert!(listed.playlists.iter().any(|pl| {
    pl.id == "broken" && pl.corrupt == Some(true) && pl.name == "broken" && pl.updated_at.is_empty()
  }));
}

#[test]
fn playlist_read_slug_and_ids() {
  let dir = TempDir::new().unwrap();
  let paths = resolve_data_paths(dir.path(), None).unwrap();

  assert_eq!(
    sanitize_playlist_slug("Sunday Morning Service!", "abc123"),
    "sunday-morning-service-abc123"
  );
  assert_eq!(sanitize_playlist_slug("  ", "abc123"), "service-abc123");
  let long_name = "a".repeat(50);
  assert_eq!(
    sanitize_playlist_slug(&long_name, "abc123"),
    format!("{}-abc123", "a".repeat(40))
  );

  let short = random_short_id();
  assert_eq!(short.len(), 6);
  assert!(
    short
      .chars()
      .all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c))
  );

  let err = playlist_file_path(&paths, "../x").unwrap_err();
  assert_eq!(err.code, AppErrorCode::InvalidInput);

  let created = create_playlist(&paths, "Sunday Morning Service", &[]).unwrap();
  assert!(created.id.starts_with("sunday-morning-service-"));
  assert_eq!(created.id.len(), "sunday-morning-service-".len() + 6);
}

#[test]
fn playlist_read_migrates_v0() {
  let dir = TempDir::new().unwrap();
  let paths = resolve_data_paths(dir.path(), None).unwrap();
  fs::create_dir_all(&paths.playlists_dir).unwrap();
  let file_path = paths.playlists_dir.join("old.json");
  fs::write(
    &file_path,
    r#"{"schemaVersion":0,"name":"  Old  ","items":"x"}"#,
  )
  .unwrap();

  let loaded = read_playlist(&paths, "old").unwrap();
  assert_eq!(loaded.id, "playlist");
  assert_eq!(loaded.name, "Old");
  assert!(loaded.items.is_empty());

  let disk: Value = serde_json::from_str(&fs::read_to_string(&file_path).unwrap()).unwrap();
  assert_eq!(disk["schemaVersion"], json!(1));
}

#[test]
fn playlist_read_sorted() {
  let dir = TempDir::new().unwrap();
  let paths = resolve_data_paths(dir.path(), None).unwrap();
  fs::create_dir_all(&paths.playlists_dir).unwrap();

  fs::write(
    paths.playlists_dir.join("a.json"),
    json!({
      "schemaVersion": 1,
      "id": "a",
      "name": "A",
      "createdAt": "2026-12-01T00:00:00.000Z",
      "updatedAt": "2026-12-01T00:00:00.000Z",
      "items": []
    })
    .to_string(),
  )
  .unwrap();
  fs::write(
    paths.playlists_dir.join("b.json"),
    json!({
      "schemaVersion": 1,
      "id": "b",
      "name": "B",
      "createdAt": "2026-12-02T00:00:00.000Z",
      "updatedAt": "2026-12-02T00:00:00.000Z",
      "items": []
    })
    .to_string(),
  )
  .unwrap();

  let listed = list_playlists(&paths).unwrap();
  let ids: Vec<&str> = listed.playlists.iter().map(|p| p.id.as_str()).collect();
  assert_eq!(ids, vec!["b", "a"]);
}
