#![allow(clippy::unwrap_used, clippy::expect_used)]

use presenting_core::AppErrorCode;
use presenting_core::service::{ServiceItem, ServicePlaylist};
use presenting_infra::paths::resolve_data_paths;
use presenting_services::playlists::{
  CURRENT_PLAYLIST_SCHEMA_VERSION, create_playlist, delete_playlist, list_playlists, read_playlist,
  save_playlist,
};
use serde_json::json;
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
fn playlist_write_reorder_and_delete() {
  let dir = TempDir::new().unwrap();
  let paths = resolve_data_paths(dir.path(), None).unwrap();

  let created = create_playlist(&paths, "Sunday Morning Service", &mixed_items()).unwrap();
  let loaded = read_playlist(&paths, &created.id).unwrap();

  let mut reordered_input = loaded.clone();
  reordered_input.items = vec![
    loaded.items[1].clone(),
    loaded.items[0].clone(),
    loaded.items[2].clone(),
    loaded.items[3].clone(),
  ];

  let reordered = save_playlist(&paths, &reordered_input).unwrap();
  let ids: Vec<&str> = reordered.items.iter().map(|i| i.id.as_str()).collect();
  assert_eq!(ids, vec!["item-2", "item-1", "item-3", "item-4"]);

  let reloaded = read_playlist(&paths, &created.id).unwrap();
  let reloaded_ids: Vec<&str> = reloaded.items.iter().map(|i| i.id.as_str()).collect();
  assert_eq!(reloaded_ids, vec!["item-2", "item-1", "item-3", "item-4"]);

  delete_playlist(&paths, &created.id).unwrap();
  let listed = list_playlists(&paths).unwrap();
  assert!(listed.playlists.is_empty());
}

#[test]
fn playlist_write_defaults() {
  let dir = TempDir::new().unwrap();
  let paths = resolve_data_paths(dir.path(), None).unwrap();

  let old_updated = "2020-01-01T00:00:00.000Z";
  let input = ServicePlaylist {
    schema_version: CURRENT_PLAYLIST_SCHEMA_VERSION,
    id: "defaults-test".to_string(),
    name: "   ".to_string(),
    created_at: String::new(),
    updated_at: old_updated.to_string(),
    items: Vec::new(),
  };

  let saved = save_playlist(&paths, &input).unwrap();
  assert_eq!(saved.name, "Untitled Service");
  assert!(!saved.created_at.is_empty());
  assert!(!saved.updated_at.is_empty());
  assert!(saved.updated_at.as_str() >= old_updated);
}

#[test]
fn playlist_write_delete_errors() {
  let dir = TempDir::new().unwrap();
  let paths = resolve_data_paths(dir.path(), None).unwrap();

  let err_not_found = delete_playlist(&paths, "nope").unwrap_err();
  assert_eq!(err_not_found.code, AppErrorCode::NotFound);
  assert_eq!(err_not_found.message, "Playlist not found: \"nope\"");

  let err_traversal = delete_playlist(&paths, "../x").unwrap_err();
  assert_eq!(err_traversal.code, AppErrorCode::InvalidInput);

  let bad_playlist = ServicePlaylist {
    schema_version: CURRENT_PLAYLIST_SCHEMA_VERSION,
    id: "bad id".to_string(),
    name: "Test".to_string(),
    created_at: String::new(),
    updated_at: String::new(),
    items: Vec::new(),
  };
  let err_bad_id = save_playlist(&paths, &bad_playlist).unwrap_err();
  assert_eq!(err_bad_id.code, AppErrorCode::InvalidInput);
}
