#![allow(clippy::unwrap_used, clippy::expect_used)]

use presenting_core::AppErrorCode;
use presenting_core::library_types::{CreatePresentationInput, CreateSongInput};
use presenting_infra::paths::resolve_data_paths;
use presenting_services::presentations::{
  convert_song_to_presentation, create_presentation, set_presentation_collections,
};
use presenting_services::storage::create_new_song;
use tempfile::TempDir;

#[test]
fn pres_convert_collections() {
  let dir = TempDir::new().unwrap();
  let paths = resolve_data_paths(dir.path(), None).unwrap();

  let deck = create_presentation(
    &paths,
    &CreatePresentationInput {
      title: "Deck".to_string(),
      ..CreatePresentationInput::default()
    },
  )
  .unwrap();

  let updated = set_presentation_collections(
    &paths,
    &deck.slug,
    &["  Liturgy  ".to_string(), "Liturgy".to_string()],
  )
  .unwrap();

  assert_eq!(updated.collections, vec!["Liturgy".to_string()]);
  assert_eq!(updated.title, deck.title);
  assert_eq!(updated.sections, deck.sections);
}

#[test]
fn pres_convert_song() {
  let dir = TempDir::new().unwrap();
  let paths = resolve_data_paths(dir.path(), None).unwrap();

  let song = create_new_song(
    &paths,
    &CreateSongInput {
      title: Some("Amazing Grace".to_string()),
      tags: Some(vec!["Hymn".to_string()]),
      lyrics_text: Some(
        "Title: Amazing Grace\nKey: G\n\n[Verse 1]\nAmazing grace how sweet\nThat saved a wretch\n\n[Chorus]\nMy chains are gone\n"
          .to_string(),
      ),
      ..CreateSongInput::default()
    },
    2,
  )
  .unwrap();

  let converted = convert_song_to_presentation(&paths, &song.slug).unwrap();
  assert_eq!(converted.title, "Amazing Grace");
  assert!(converted.tags.contains(&"Hymn".to_string()));
  assert!(converted.sections.len() >= 2);
  assert_eq!(
    converted.sections[0].slides[0].lines,
    vec![
      "Amazing grace how sweet".to_string(),
      "That saved a wretch".to_string(),
    ]
  );

  let second = convert_song_to_presentation(&paths, &song.slug).unwrap();
  assert_eq!(second.slug, "amazing-grace-2");

  let err = convert_song_to_presentation(&paths, "missing-song").unwrap_err();
  assert_eq!(err.code, AppErrorCode::NotFound);
}
