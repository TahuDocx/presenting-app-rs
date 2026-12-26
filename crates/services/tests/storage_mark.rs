#![allow(clippy::unwrap_used, clippy::expect_used)]

use presenting_core::AppErrorCode;
use presenting_core::library_types::{ImportSongInput, UpdateSongPropertiesInput};
use presenting_infra::paths::resolve_data_paths;
use presenting_services::storage::{
  duplicate_song, import_song, list_songs, mark_song_presented, read_song, set_song_collections,
  update_song_properties, update_song_section_type,
};
use tempfile::tempdir;

const T: i64 = 1_796_979_600_000;

#[test]
fn storage_mark_presented_survives_rewrites() {
  let dir = tempdir().unwrap();
  let paths = resolve_data_paths(dir.path(), None).unwrap();
  import_song(
    &paths,
    &ImportSongInput {
      lyrics_text: "Title: Grace\n\n[Verse 1]\nAmazing grace".to_string(),
      max_lines_per_slide: Some(2),
      title_fallback: None,
      section_types: None,
    },
    2,
  )
  .unwrap();

  let presented = mark_song_presented(&paths, "grace", T).unwrap();
  assert_eq!(
    presented.last_presented_at.as_deref(),
    Some("2026-12-11T09:00:00.000Z")
  );
  assert_eq!(
    list_songs(&paths).unwrap().songs[0]
      .last_presented_at
      .as_deref(),
    Some("2026-12-11T09:00:00.000Z")
  );

  update_song_properties(
    &paths,
    &UpdateSongPropertiesInput {
      slug: "grace".to_string(),
      title: "Grace (New)".to_string(),
      author: None,
      ccli: None,
      key: None,
      copyright: None,
      tags: vec!["hymn".to_string()],
      max_lines_per_slide: None,
    },
  )
  .unwrap();
  update_song_section_type(&paths, "grace", "Verse 1", "chorus").unwrap();
  assert_eq!(
    read_song(&paths, "grace")
      .unwrap()
      .last_presented_at
      .as_deref(),
    Some("2026-12-11T09:00:00.000Z")
  );

  let copy = duplicate_song(&paths, "grace").unwrap();
  assert_eq!(copy.last_presented_at, None);
}

#[test]
fn storage_mark_collections() {
  let dir = tempdir().unwrap();
  let paths = resolve_data_paths(dir.path(), None).unwrap();
  import_song(
    &paths,
    &ImportSongInput {
      lyrics_text: "Title: Grace\n\n[Verse 1]\nAmazing grace".to_string(),
      max_lines_per_slide: Some(2),
      title_fallback: None,
      section_types: None,
    },
    2,
  )
  .unwrap();
  mark_song_presented(&paths, "grace", T).unwrap();

  let updated = set_song_collections(
    &paths,
    "grace",
    &[
      " Sunday Worship ".to_string(),
      "Hymns".to_string(),
      "sunday worship".to_string(),
      String::new(),
    ],
  )
  .unwrap();
  assert_eq!(updated.collections, vec!["Sunday Worship", "Hymns"]);

  let reread = read_song(&paths, "grace").unwrap();
  assert_eq!(reread.collections, vec!["Sunday Worship", "Hymns"]);
  assert_eq!(
    reread.last_presented_at.as_deref(),
    Some("2026-12-11T09:00:00.000Z")
  );
  assert!(reread.lyrics_raw.contains("Amazing grace"));

  let err = set_song_collections(&paths, "missing", &["Hymns".to_string()]).unwrap_err();
  assert_eq!(err.code, AppErrorCode::NotFound);
}
