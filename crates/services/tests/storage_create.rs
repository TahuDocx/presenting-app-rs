//! Integration tests for `presenting_services::storage::{import_song, create_new_song, normalize_max_lines_per_slide}`.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;

use presenting_core::AppErrorCode;
use presenting_core::library_types::{CreateSongInput, ImportSongInput};
use presenting_infra::paths::resolve_data_paths;
use presenting_services::storage::{
  CURRENT_SONG_SCHEMA_VERSION, create_new_song, import_song, read_song, resolve_song_file_path,
};
use rusqlite::Connection;
use serde_json::{Value, json};
use tempfile::tempdir;

#[test]
fn storage_create_import_collisions() {
  let dir = tempdir().unwrap();
  let paths = resolve_data_paths(dir.path(), None).unwrap();

  let lyrics = [
    "Title: Kásih Bapa",
    "Author: Sari Simorangkir",
    "Key: D",
    "",
    "[Bait 1]",
    "[D]Line one",
    "[G]Line two",
    "[A]Line three",
    "[D]Line four",
  ]
  .join("\n");

  let first = import_song(
    &paths,
    &ImportSongInput {
      lyrics_text: lyrics,
      max_lines_per_slide: Some(2),
      ..ImportSongInput::default()
    },
    2,
  )
  .unwrap();

  assert_eq!(first.slug, "kasih-bapa");
  assert_eq!(first.title, "Kásih Bapa");
  assert_eq!(first.author.as_deref(), Some("Sari Simorangkir"));
  assert_eq!(first.key.as_deref(), Some("D"));
  assert_eq!(first.max_lines_per_slide, Some(2));
  assert_eq!(first.sections.len(), 1);
  assert_eq!(first.sections[0].slides.len(), 2);
  assert_eq!(
    first.sections[0].slides[0].lines,
    vec!["Line one", "Line two"]
  );

  let meta_text = fs::read_to_string(paths.songs_dir.join("kasih-bapa").join("song.json")).unwrap();
  let meta_raw: Value = serde_json::from_str(&meta_text).unwrap();
  assert_eq!(
    meta_raw.get("schemaVersion").and_then(Value::as_u64),
    Some(u64::from(CURRENT_SONG_SCHEMA_VERSION))
  );
  assert_eq!(
    meta_raw.get("slug").and_then(Value::as_str),
    Some("kasih-bapa")
  );

  let second = import_song(
    &paths,
    &ImportSongInput {
      lyrics_text: "Title: Kásih Bapa\n\n[Reff]\nLine one".to_string(),
      ..ImportSongInput::default()
    },
    2,
  )
  .unwrap();
  let third = import_song(
    &paths,
    &ImportSongInput {
      lyrics_text: "Title: Kásih Bapa\n\n[Reff]\nLine two".to_string(),
      ..ImportSongInput::default()
    },
    2,
  )
  .unwrap();
  assert_eq!(second.slug, "kasih-bapa-2");
  assert_eq!(third.slug, "kasih-bapa-3");

  let reread = read_song(&paths, "kasih-bapa").unwrap();
  assert_eq!(reread.sections[0].slides.len(), 2);
  assert_eq!(
    resolve_song_file_path(&paths, "kasih-bapa").unwrap(),
    paths.songs_dir.join("kasih-bapa").join("song.json")
  );
}

#[test]
fn storage_create_import_rejects_empty() {
  let dir = tempdir().unwrap();
  let paths = resolve_data_paths(dir.path(), None).unwrap();

  let empty_err = import_song(
    &paths,
    &ImportSongInput {
      lyrics_text: "  \n ".to_string(),
      ..ImportSongInput::default()
    },
    2,
  )
  .unwrap_err();
  assert_eq!(empty_err.code, AppErrorCode::InvalidInput);
  assert_eq!(empty_err.message, "Lyrics text cannot be empty.");

  let max_err = import_song(
    &paths,
    &ImportSongInput {
      lyrics_text: "Title: Valid\n\n[Verse 1]\nHello".to_string(),
      max_lines_per_slide: Some(21),
      ..ImportSongInput::default()
    },
    2,
  )
  .unwrap_err();
  assert_eq!(max_err.code, AppErrorCode::InvalidInput);
}

#[test]
fn storage_create_new_song_cases() {
  let dir = tempdir().unwrap();
  let paths = resolve_data_paths(dir.path(), None).unwrap();

  let created = create_new_song(
    &paths,
    &CreateSongInput {
      title: Some("Great Are You Lord".to_string()),
      max_lines_per_slide: Some(3),
      ..CreateSongInput::default()
    },
    2,
  )
  .unwrap();

  assert_eq!(created.slug, "great-are-you-lord");
  assert_eq!(created.title, "Great Are You Lord");
  assert_eq!(created.max_lines_per_slide, Some(3));
  assert_eq!(created.tags, Vec::<String>::new());
  assert!(created.lyrics_raw.contains("Title: Great Are You Lord"));

  let stored_text =
    fs::read_to_string(paths.songs_dir.join("great-are-you-lord").join("song.json")).unwrap();
  let stored_meta: Value = serde_json::from_str(&stored_text).unwrap();
  assert_eq!(
    stored_meta.get("schemaVersion").and_then(Value::as_u64),
    Some(u64::from(CURRENT_SONG_SCHEMA_VERSION))
  );
  assert_eq!(
    stored_meta.get("maxLinesPerSlide").and_then(Value::as_u64),
    Some(3)
  );

  let collision = create_new_song(
    &paths,
    &CreateSongInput {
      title: Some("Great Are You Lord".to_string()),
      lyrics_text: Some("[Verse 1]\nLine 1\nLine 2\nLine 3\nLine 4".to_string()),
      ..CreateSongInput::default()
    },
    2,
  )
  .unwrap();
  assert_eq!(collision.slug, "great-are-you-lord-2");
  assert_eq!(collision.max_lines_per_slide, Some(2));
  assert_eq!(collision.sections[0].slides.len(), 2);

  let with_details = create_new_song(
    &paths,
    &CreateSongInput {
      title: Some("Amazing Mercy".to_string()),
      max_lines_per_slide: Some(3),
      lyrics_text: Some("[Verse 1]\nLine 1\nLine 2\nLine 3\nLine 4".to_string()),
      author: Some(" Worship Team ".to_string()),
      key: Some(" A ".to_string()),
      ccli: Some(" 998877 ".to_string()),
      copyright: Some(" Public Domain ".to_string()),
      tags: Some(vec![
        " worship ".to_string(),
        "Opener".to_string(),
        "WORSHIP".to_string(),
        String::new(),
      ]),
    },
    2,
  )
  .unwrap();
  assert_eq!(with_details.slug, "amazing-mercy");
  assert_eq!(with_details.author.as_deref(), Some("Worship Team"));
  assert_eq!(with_details.key.as_deref(), Some("A"));
  assert_eq!(with_details.ccli.as_deref(), Some("998877"));
  assert_eq!(with_details.copyright.as_deref(), Some("Public Domain"));
  assert_eq!(with_details.tags, vec!["worship", "Opener"]);
  assert_eq!(with_details.sections[0].slides.len(), 2);

  let lyrics_only = create_new_song(
    &paths,
    &CreateSongInput {
      lyrics_text: Some(
        "Title: Holy Forever\nAuthor: Chris Tomlin\nKey: G\n\n[Verse 1]\nLine 1\nLine 2\nLine 3\nLine 4"
          .to_string(),
      ),
      key: Some("A".to_string()),
      tags: Some(vec!["praise".to_string()]),
      ..CreateSongInput::default()
    },
    2,
  )
  .unwrap();
  assert_eq!(lyrics_only.slug, "holy-forever");
  assert_eq!(lyrics_only.title, "Holy Forever");
  assert_eq!(lyrics_only.author.as_deref(), Some("Chris Tomlin"));
  assert_eq!(lyrics_only.key.as_deref(), Some("A"));
  assert_eq!(lyrics_only.tags, vec!["praise"]);
  assert_eq!(lyrics_only.sections[0].slides.len(), 2);

  let err = create_new_song(
    &paths,
    &CreateSongInput {
      title: Some("   ".to_string()),
      max_lines_per_slide: Some(2),
      ..CreateSongInput::default()
    },
    2,
  )
  .unwrap_err();
  assert_eq!(err.code, AppErrorCode::InvalidInput);
  assert_eq!(err.message, "Song title or lyrics cannot be empty.");
}

#[test]
fn storage_create_writes_index_row() {
  let dir = tempdir().unwrap();
  let paths = resolve_data_paths(dir.path(), None).unwrap();

  let _ = create_new_song(
    &paths,
    &CreateSongInput {
      title: Some("Great Are You Lord".to_string()),
      max_lines_per_slide: Some(3),
      ..CreateSongInput::default()
    },
    2,
  )
  .unwrap();

  let conn = Connection::open(&paths.library_db).unwrap();
  let count: i64 = conn
    .query_row(
      "SELECT COUNT(*) FROM library_hashes WHERE item_key = 'song:great-are-you-lord'",
      [],
      |row| row.get(0),
    )
    .unwrap();
  assert_eq!(count, 1);
}

#[test]
fn storage_create_meta_json_shape() {
  let dir = tempdir().unwrap();
  let paths = resolve_data_paths(dir.path(), None).unwrap();

  let _ = create_new_song(
    &paths,
    &CreateSongInput {
      title: Some("Amazing Mercy".to_string()),
      max_lines_per_slide: Some(3),
      lyrics_text: Some("[Verse 1]\nLine 1\nLine 2\nLine 3\nLine 4".to_string()),
      author: Some(" Worship Team ".to_string()),
      key: Some(" A ".to_string()),
      ccli: Some(" 998877 ".to_string()),
      copyright: Some(" Public Domain ".to_string()),
      tags: Some(vec![
        " worship ".to_string(),
        "Opener".to_string(),
        "WORSHIP".to_string(),
        String::new(),
      ]),
    },
    2,
  )
  .unwrap();

  let meta_text =
    fs::read_to_string(paths.songs_dir.join("amazing-mercy").join("song.json")).unwrap();
  let actual: Value = serde_json::from_str(&meta_text).unwrap();
  let expected: Value = json!({
    "schemaVersion": 1,
    "slug": "amazing-mercy",
    "title": "Amazing Mercy",
    "author": "Worship Team",
    "ccli": "998877",
    "key": "A",
    "copyright": "Public Domain",
    "tags": ["worship", "Opener"],
    "collections": [],
    "maxLinesPerSlide": 3
  });
  assert_eq!(actual, expected);
}
