#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;

use presenting_core::AppErrorCode;
use presenting_core::library_types::SongListResult;
use presenting_core::types::BackgroundKind;
use presenting_infra::paths::{DataPaths, resolve_data_paths};
use presenting_services::storage::{
  list_songs, normalize_optional_string, normalize_tags, read_song, resolve_song_file_path,
};
use tempfile::tempdir;

fn write_song(paths: &DataPaths, slug: &str, meta_json: &str, lyrics: &str) {
  let song_dir = paths.songs_dir.join(slug);
  fs::create_dir_all(&song_dir).unwrap();
  fs::write(song_dir.join("song.json"), meta_json).unwrap();
  fs::write(song_dir.join("lyrics.txt"), lyrics).unwrap();
}

#[test]
fn storage_read_empty_library() {
  let dir = tempdir().unwrap();
  let paths = resolve_data_paths(dir.path(), None).unwrap();
  let result = list_songs(&paths).unwrap();
  assert_eq!(
    result,
    SongListResult {
      songs: vec![],
      corrupt_count: 0,
    }
  );
}

#[test]
fn storage_read_flags_corrupt() {
  let dir = tempdir().unwrap();
  let paths = resolve_data_paths(dir.path(), None).unwrap();
  write_song(
    &paths,
    "valid-hymn",
    r#"{"schemaVersion":1,"slug":"valid-hymn","title":"Valid Hymn","tags":[],"collections":[],"maxLinesPerSlide":2}"#,
    "Title: Valid Hymn\n\n[Verse 1]\nLine 1\nLine 2",
  );
  write_song(
    &paths,
    "broken-song",
    "{not-valid-json",
    "[Verse 1]\nOrphan",
  );

  let result = list_songs(&paths).unwrap();
  assert_eq!(result.corrupt_count, 1);
  assert_eq!(result.songs.len(), 2);

  let valid = result
    .songs
    .iter()
    .find(|s| s.slug == "valid-hymn")
    .unwrap();
  let broken = result
    .songs
    .iter()
    .find(|s| s.slug == "broken-song")
    .unwrap();
  assert_eq!(valid.title, "Valid Hymn");
  assert_eq!(valid.slide_count, 1);
  assert_eq!(valid.corrupt, Some(false));
  assert_eq!(broken.title, "broken-song");
  assert_eq!(broken.corrupt, Some(true));
  assert!(
    broken
      .error_message
      .as_deref()
      .is_some_and(|m| !m.is_empty())
  );
  assert_eq!(broken.slide_count, 0);

  assert!(read_song(&paths, "broken-song").is_err());
}

#[test]
fn storage_read_song_and_paths() {
  let dir = tempdir().unwrap();
  let paths = resolve_data_paths(dir.path(), None).unwrap();
  let lyrics = "Title: Valid Hymn\n\n[Verse 1]\nLine 1\nLine 2";
  write_song(
    &paths,
    "valid-hymn",
    r#"{"schemaVersion":1,"slug":"valid-hymn","title":"Valid Hymn","tags":[],"collections":[],"maxLinesPerSlide":2}"#,
    lyrics,
  );

  let song = read_song(&paths, "valid-hymn").unwrap();
  assert_eq!(song.sections.len(), 1);
  assert_eq!(song.sections[0].slides.len(), 1);
  assert_eq!(song.sections[0].slides[0].lines, vec!["Line 1", "Line 2"]);
  assert_eq!(song.lyrics_raw, lyrics);

  assert_eq!(
    resolve_song_file_path(&paths, "valid-hymn").unwrap(),
    paths.songs_dir.join("valid-hymn").join("song.json")
  );

  let escape_err = read_song(&paths, "../escape").unwrap_err();
  assert_eq!(escape_err.code, AppErrorCode::InvalidInput);
  assert_eq!(escape_err.message, r#"Invalid song slug: "../escape"."#);

  let no_lyrics_dir = paths.songs_dir.join("no-lyrics");
  fs::create_dir_all(&no_lyrics_dir).unwrap();
  fs::write(
    no_lyrics_dir.join("song.json"),
    r#"{"schemaVersion":1,"slug":"no-lyrics","title":"No Lyrics","tags":[],"collections":[]}"#,
  )
  .unwrap();
  let no_lyrics_err = read_song(&paths, "no-lyrics").unwrap_err();
  assert_eq!(no_lyrics_err.code, AppErrorCode::NotFound);
  assert_eq!(
    no_lyrics_err.message,
    r#"Lyrics file missing for song "no-lyrics"."#
  );

  let missing_err = read_song(&paths, "missing").unwrap_err();
  assert_eq!(missing_err.code, AppErrorCode::NotFound);
}

#[test]
fn storage_read_normalizes_meta() {
  let dir = tempdir().unwrap();
  let paths = resolve_data_paths(dir.path(), None).unwrap();
  write_song(
    &paths,
    "messy",
    r#"{"schemaVersion":0,"title":"  Messy  ","author":"  ","arrangement":[" V ","",5],"slideBackgrounds":{" A#1 ":{"kind":"image","src":" m.png ","fit":"cover"},"B#1":{"kind":"audio","src":"x"},"":{"kind":"image","src":"y"}},"sectionTypes":[1]}"#,
    "[V]\nx",
  );

  let song = read_song(&paths, "messy").unwrap();
  assert_eq!(song.title, "Messy");
  assert_eq!(song.author, None);
  assert!(song.tags.is_empty());
  assert!(song.collections.is_empty());
  assert_eq!(song.arrangement, Some(vec!["V".to_string()]));
  let backgrounds = song.slide_backgrounds.unwrap();
  assert_eq!(backgrounds.len(), 1);
  let bg = backgrounds.get("A#1").unwrap();
  assert_eq!(bg.kind, BackgroundKind::Image);
  assert_eq!(bg.src, "m.png");
  assert_eq!(bg.fit, Some(presenting_core::types::BackgroundFit::Cover));
  assert_eq!(song.section_types, None);
}

#[test]
fn storage_read_sorted_by_title() {
  let dir = tempdir().unwrap();
  let paths = resolve_data_paths(dir.path(), None).unwrap();
  write_song(
    &paths,
    "b",
    r#"{"schemaVersion":1,"slug":"b","title":"banana","tags":[],"collections":[]}"#,
    "[V]\nx",
  );
  write_song(
    &paths,
    "a",
    r#"{"schemaVersion":1,"slug":"a","title":"Apple","tags":[],"collections":[]}"#,
    "[V]\nx",
  );
  write_song(
    &paths,
    "c",
    r#"{"schemaVersion":1,"slug":"c","title":"cherry","tags":[],"collections":[]}"#,
    "[V]\nx",
  );

  let result = list_songs(&paths).unwrap();
  let slugs: Vec<&str> = result.songs.iter().map(|s| s.slug.as_str()).collect();
  assert_eq!(slugs, vec!["a", "b", "c"]);
}

#[test]
fn storage_read_helpers() {
  let raw_tags = vec![
    " worship ".to_string(),
    "Opener".to_string(),
    "WORSHIP".to_string(),
    String::new(),
    " sunday ".to_string(),
  ];
  assert_eq!(
    normalize_tags(&raw_tags),
    vec!["worship", "Opener", "sunday"]
  );
  assert_eq!(normalize_optional_string(Some("  ")), None);
  assert_eq!(
    normalize_optional_string(Some(" A ")),
    Some("A".to_string())
  );
  assert_eq!(normalize_optional_string(None), None);
}
