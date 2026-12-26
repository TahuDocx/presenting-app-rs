//! Integration tests for `presenting_services::storage::{save_song, update_song_properties, duplicate_song, delete_song}`.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::BTreeMap;
use std::fs;

use presenting_core::AppErrorCode;
use presenting_core::content::SongMeta;
use presenting_core::library_types::{ImportSongInput, SaveSongInput, UpdateSongPropertiesInput};
use presenting_infra::paths::resolve_data_paths;
use presenting_services::storage::{
  delete_song, duplicate_song, import_song, list_songs, read_song, save_song,
  update_song_properties,
};
use rusqlite::Connection;
use tempfile::tempdir;

#[test]
fn storage_save_section_dup_save_delete() {
  let dir = tempdir().unwrap();
  let paths = resolve_data_paths(dir.path(), None).unwrap();

  let imported = import_song(
    &paths,
    &ImportSongInput {
      lyrics_text: "Title: Alpha Praise\n\n[Bait 1]\nLine 1\n\n[Reff]\nLine 2".to_string(),
      ..ImportSongInput::default()
    },
    2,
  )
  .unwrap();
  let section_types: Vec<&str> = imported
    .sections
    .iter()
    .map(|s| s.section_type.as_str())
    .collect();
  assert_eq!(section_types, vec!["verse", "chorus"]);

  let copy = duplicate_song(&paths, "alpha-praise").unwrap();
  assert_eq!(copy.slug, "alpha-praise-2");
  assert_eq!(copy.title, "Alpha Praise");

  let mut saved_section_types = BTreeMap::new();
  saved_section_types.insert("Bait 1".to_string(), "verse".to_string());
  saved_section_types.insert("Reff".to_string(), "chorus".to_string());

  let updated = save_song(
    &paths,
    &SaveSongInput {
      slug: "alpha-praise".to_string(),
      meta: SongMeta {
        title: "Alpha Praise Edited".to_string(),
        author: Some("Grace Choir".to_string()),
        tags: vec!["worship".to_string()],
        collections: vec!["sunday".to_string()],
        max_lines_per_slide: Some(3),
        section_types: Some(saved_section_types),
        ..SongMeta::default()
      },
      lyrics_raw: "Title: Alpha Praise Edited\n\n[Bait 1]\nLine 1\n\n[Reff]\nLine 2".to_string(),
    },
  )
  .unwrap();
  assert_eq!(updated.title, "Alpha Praise Edited");
  assert_eq!(updated.sections[1].section_type, "chorus");

  delete_song(&paths, "alpha-praise-2").unwrap();
  let after_delete = list_songs(&paths).unwrap();
  let remaining_slugs: Vec<&str> = after_delete.songs.iter().map(|s| s.slug.as_str()).collect();
  assert_eq!(remaining_slugs, vec!["alpha-praise"]);

  let missing_err = delete_song(&paths, "missing-slug").unwrap_err();
  assert_eq!(missing_err.code, AppErrorCode::NotFound);
  assert_eq!(missing_err.message, "Song not found: \"missing-slug\".");

  let escape_err = read_song(&paths, "../escape").unwrap_err();
  assert_eq!(escape_err.code, AppErrorCode::InvalidInput);
}

#[test]
fn storage_save_update_properties() {
  let dir = tempdir().unwrap();
  let paths = resolve_data_paths(dir.path(), None).unwrap();

  let lyrics = [
    "Title: Original Title",
    "Author: Original Author",
    "Key: C",
    "",
    "[Bait 1]",
    "Line one",
    "Line two",
    "Line three",
    "Line four",
  ]
  .join("\n");

  let mut section_types = BTreeMap::new();
  section_types.insert("Bait 1".to_string(), "bridge".to_string());

  import_song(
    &paths,
    &ImportSongInput {
      lyrics_text: lyrics.clone(),
      max_lines_per_slide: Some(2),
      section_types: Some(section_types.clone()),
      ..ImportSongInput::default()
    },
    2,
  )
  .unwrap();

  save_song(
    &paths,
    &SaveSongInput {
      slug: "original-title".to_string(),
      meta: SongMeta {
        title: "Original Title".to_string(),
        author: Some("Original Author".to_string()),
        key: Some("C".to_string()),
        tags: Vec::new(),
        collections: vec!["sunday-am".to_string()],
        max_lines_per_slide: Some(2),
        section_types: Some(section_types.clone()),
        ..SongMeta::default()
      },
      lyrics_raw: lyrics,
    },
  )
  .unwrap();

  let updated = update_song_properties(
    &paths,
    &UpdateSongPropertiesInput {
      slug: "original-title".to_string(),
      title: "Renamed Praise Song".to_string(),
      author: Some("   ".to_string()),
      ccli: Some(" 7654321 ".to_string()),
      key: Some(" G ".to_string()),
      copyright: Some(" Public Domain ".to_string()),
      tags: vec![
        " worship ".to_string(),
        "Opener".to_string(),
        "WORSHIP".to_string(),
        String::new(),
        " sunday ".to_string(),
      ],
      max_lines_per_slide: Some(4),
    },
  )
  .unwrap();

  assert_eq!(updated.slug, "original-title");
  assert_eq!(updated.title, "Renamed Praise Song");
  assert_eq!(updated.author, None);
  assert_eq!(updated.ccli.as_deref(), Some("7654321"));
  assert_eq!(updated.key.as_deref(), Some("G"));
  assert_eq!(updated.copyright.as_deref(), Some("Public Domain"));
  assert_eq!(updated.tags, vec!["worship", "Opener", "sunday"]);
  assert_eq!(updated.collections, vec!["sunday-am"]);
  assert_eq!(updated.section_types, Some(section_types));
  assert_eq!(updated.max_lines_per_slide, Some(4));
  assert_eq!(updated.sections[0].slides.len(), 1);
  assert_eq!(updated.sections[0].section_type, "bridge");

  assert!(fs::metadata(paths.songs_dir.join("renamed-praise-song")).is_err());

  let reread = read_song(&paths, "original-title").unwrap();
  assert_eq!(reread.title, "Renamed Praise Song");
  assert_eq!(reread.author, None);
  assert_eq!(reread.tags, vec!["worship", "Opener", "sunday"]);

  let list_result = list_songs(&paths).unwrap();
  assert_eq!(list_result.songs[0].slug, "original-title");
  assert_eq!(list_result.songs[0].title, "Renamed Praise Song");
  assert_eq!(list_result.songs[0].key.as_deref(), Some("G"));
  assert_eq!(list_result.songs[0].ccli.as_deref(), Some("7654321"));
  assert_eq!(
    list_result.songs[0].tags,
    vec!["worship", "Opener", "sunday"]
  );
  assert_eq!(list_result.songs[0].slide_count, 1);

  let empty_title_err = update_song_properties(
    &paths,
    &UpdateSongPropertiesInput {
      slug: "original-title".to_string(),
      title: "   ".to_string(),
      tags: Vec::new(),
      ..UpdateSongPropertiesInput::default()
    },
  )
  .unwrap_err();
  assert_eq!(empty_title_err.code, AppErrorCode::InvalidInput);
  assert_eq!(empty_title_err.message, "Song title cannot be empty.");

  let missing_err = update_song_properties(
    &paths,
    &UpdateSongPropertiesInput {
      slug: "does-not-exist".to_string(),
      title: "Valid".to_string(),
      tags: Vec::new(),
      ..UpdateSongPropertiesInput::default()
    },
  )
  .unwrap_err();
  assert_eq!(missing_err.code, AppErrorCode::NotFound);
}

#[test]
fn storage_save_duplicate_drops_last_presented() {
  let dir = tempdir().unwrap();
  let paths = resolve_data_paths(dir.path(), None).unwrap();

  let imported = import_song(
    &paths,
    &ImportSongInput {
      lyrics_text: "Title: Grace\n\n[Verse 1]\nAmazing grace".to_string(),
      ..ImportSongInput::default()
    },
    2,
  )
  .unwrap();

  let with_presented = save_song(
    &paths,
    &SaveSongInput {
      slug: "grace".to_string(),
      meta: SongMeta {
        title: imported.title.clone(),
        tags: imported.tags.clone(),
        collections: imported.collections.clone(),
        last_presented_at: Some("2026-12-11T09:00:00.000Z".to_string()),
        max_lines_per_slide: imported.max_lines_per_slide,
        ..SongMeta::default()
      },
      lyrics_raw: imported.lyrics_raw.clone(),
    },
  )
  .unwrap();
  assert_eq!(
    with_presented.last_presented_at.as_deref(),
    Some("2026-12-11T09:00:00.000Z")
  );

  let copy = duplicate_song(&paths, "grace").unwrap();
  assert_eq!(copy.last_presented_at, None);
  assert_eq!(copy.sections, with_presented.sections);
  assert_eq!(copy.lyrics_raw, with_presented.lyrics_raw);
}

#[test]
fn storage_save_index_follows() {
  let dir = tempdir().unwrap();
  let paths = resolve_data_paths(dir.path(), None).unwrap();

  let imported = import_song(
    &paths,
    &ImportSongInput {
      lyrics_text: "Title: Index Song\n\n[Verse 1]\nSing praise".to_string(),
      ..ImportSongInput::default()
    },
    2,
  )
  .unwrap();

  save_song(
    &paths,
    &SaveSongInput {
      slug: imported.slug.clone(),
      meta: SongMeta {
        title: "Index Song Edited".to_string(),
        tags: vec!["hymn".to_string()],
        collections: Vec::new(),
        max_lines_per_slide: Some(2),
        ..SongMeta::default()
      },
      lyrics_raw: imported.lyrics_raw,
    },
  )
  .unwrap();

  let conn = Connection::open(&paths.library_db).unwrap();
  let count_after_save: i64 = conn
    .query_row(
      "SELECT COUNT(*) FROM library_hashes WHERE item_key = 'song:index-song'",
      [],
      |row| row.get(0),
    )
    .unwrap();
  assert_eq!(count_after_save, 1);

  delete_song(&paths, "index-song").unwrap();

  let count_after_delete: i64 = conn
    .query_row(
      "SELECT COUNT(*) FROM library_hashes WHERE item_key = 'song:index-song'",
      [],
      |row| row.get(0),
    )
    .unwrap();
  assert_eq!(count_after_delete, 0);
}
