//! Integration tests for `presenting_services::storage::{patch_song_meta, update_song_section_type, update_song_arrangement, set_song_slide_background}`.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::BTreeMap;

use presenting_core::AppErrorCode;
use presenting_core::library_types::{ImportSongInput, UpdateSongPropertiesInput};
use presenting_core::types::{BackgroundFit, BackgroundKind, BackgroundSpec};
use presenting_infra::paths::resolve_data_paths;
use presenting_services::storage::{
  duplicate_song, import_song, read_song, set_song_slide_background, update_song_arrangement,
  update_song_properties, update_song_section_type,
};
use tempfile::tempdir;

#[test]
fn storage_patch_section_type() {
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
  let initial_types: Vec<&str> = imported
    .sections
    .iter()
    .map(|s| s.section_type.as_str())
    .collect();
  assert_eq!(initial_types, vec!["verse", "chorus"]);

  let mut expected_map = BTreeMap::new();
  expected_map.insert("Bait 1".to_string(), "bridge".to_string());

  let recolored = update_song_section_type(&paths, "alpha-praise", "Bait 1", "bridge").unwrap();
  assert_eq!(recolored.section_types.as_ref(), Some(&expected_map));
  assert_eq!(recolored.sections[0].section_type, "bridge");
  assert_eq!(recolored.sections[1].section_type, "chorus");

  let copy = duplicate_song(&paths, "alpha-praise").unwrap();
  assert_eq!(copy.slug, "alpha-praise-2");
  assert_eq!(copy.title, "Alpha Praise");
  assert_eq!(copy.section_types.as_ref(), Some(&expected_map));

  let err = update_song_section_type(&paths, "alpha-praise", "  ", "bridge").unwrap_err();
  assert_eq!(err.code, AppErrorCode::InvalidInput);
  assert_eq!(
    err.message,
    "Section label and section type must be non-empty."
  );
}

#[test]
fn storage_patch_arrangement_and_backgrounds() {
  let dir = tempdir().unwrap();
  let paths = resolve_data_paths(dir.path(), None).unwrap();

  import_song(
    &paths,
    &ImportSongInput {
      lyrics_text: "Title: Grace\n\n[Verse 1]\nLine 1\n\n[Chorus]\nChorus line".to_string(),
      max_lines_per_slide: Some(2),
      ..ImportSongInput::default()
    },
    2,
  )
  .unwrap();

  let seq = vec![
    "Verse 1".to_string(),
    "Chorus".to_string(),
    "Verse 1".to_string(),
    "Chorus".to_string(),
  ];
  let arranged = update_song_arrangement(&paths, "grace", Some(&seq)).unwrap();
  assert_eq!(arranged.arrangement.as_ref(), Some(&seq));

  let bg = BackgroundSpec {
    kind: BackgroundKind::Image,
    src: "media://bg-chorus.png".to_string(),
    fit: Some(BackgroundFit::Cover),
    muted: None,
    loop_playback: None,
  };
  let mut expected_bgs = BTreeMap::new();
  expected_bgs.insert("Chorus#1".to_string(), bg.clone());

  let with_bg = set_song_slide_background(&paths, "grace", "Chorus#1", Some(&bg)).unwrap();
  assert_eq!(with_bg.slide_backgrounds.as_ref(), Some(&expected_bgs));

  // Property updates and section type updates preserve both arrangement and slideBackgrounds.
  update_song_properties(
    &paths,
    &UpdateSongPropertiesInput {
      slug: "grace".to_string(),
      title: "Grace Updated".to_string(),
      tags: vec!["hymn".to_string()],
      ..UpdateSongPropertiesInput::default()
    },
  )
  .unwrap();
  update_song_section_type(&paths, "grace", "Chorus", "chorus").unwrap();
  let reread = read_song(&paths, "grace").unwrap();
  assert_eq!(reread.arrangement.as_ref(), Some(&seq));
  assert_eq!(reread.slide_backgrounds.as_ref(), Some(&expected_bgs));

  // Duplicate copies slideBackgrounds cleanly.
  let dup = duplicate_song(&paths, "grace").unwrap();
  assert_eq!(dup.slide_backgrounds.as_ref(), Some(&expected_bgs));

  // Clearing slide background removes the entry; clearing arrangement resets to None.
  let cleared_bg = set_song_slide_background(&paths, "grace", "Chorus#1", None).unwrap();
  assert!(cleared_bg.slide_backgrounds.is_none());
  let cleared_arr = update_song_arrangement(&paths, "grace", None).unwrap();
  assert!(cleared_arr.arrangement.is_none());
}

#[test]
fn storage_patch_rejects() {
  let dir = tempdir().unwrap();
  let paths = resolve_data_paths(dir.path(), None).unwrap();

  import_song(
    &paths,
    &ImportSongInput {
      lyrics_text: "Title: Grace\n\n[Verse 1]\nLine 1\n\n[Chorus]\nChorus line".to_string(),
      max_lines_per_slide: Some(2),
      ..ImportSongInput::default()
    },
    2,
  )
  .unwrap();

  let bg = BackgroundSpec {
    kind: BackgroundKind::Image,
    src: "media://bg-chorus.png".to_string(),
    fit: Some(BackgroundFit::Cover),
    muted: None,
    loop_playback: None,
  };
  let key_err = set_song_slide_background(&paths, "grace", "  ", Some(&bg)).unwrap_err();
  assert_eq!(key_err.code, AppErrorCode::InvalidInput);
  assert_eq!(key_err.message, "Slide background key cannot be empty.");

  let bad_bg = BackgroundSpec {
    kind: BackgroundKind::Image,
    src: "  ".to_string(),
    fit: None,
    muted: None,
    loop_playback: None,
  };
  let src_err = set_song_slide_background(&paths, "grace", "Chorus#1", Some(&bad_bg)).unwrap_err();
  assert_eq!(src_err.code, AppErrorCode::InvalidInput);
  assert_eq!(src_err.message, "Invalid slide background media spec.");

  let raw_arr = vec![" A ".to_string(), String::new()];
  let updated = update_song_arrangement(&paths, "grace", Some(&raw_arr)).unwrap();
  assert_eq!(updated.arrangement, Some(vec!["A".to_string()]));
}
