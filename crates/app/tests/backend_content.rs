//! `AppBackend` songs and presentations.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use presenting_core::library_types::{
  CreatePresentationInput, CreateSongInput, ImportSongInput, SavePresentationInput, SaveSongInput,
  UpdateSongPropertiesInput,
};
use presenting_core::ports::presentations::PresentationsPort;
use presenting_core::ports::songs::SongsPort;
use support::{Fixture, assert_locked};

fn song(title: &str) -> CreateSongInput {
  CreateSongInput {
    title: Some(title.to_string()),
    lyrics_text: Some("[Verse 1]\none\ntwo\nthree\nfour".to_string()),
    ..CreateSongInput::default()
  }
}

#[test]
fn appcontent_songs_round_trip() {
  let fx = Fixture::new();
  let be = &*fx.backend;
  let created = be.create_song(&song("Amazing Grace")).unwrap();
  assert_eq!(created.slug, "amazing-grace");
  // `maxLinesPerSlide` of the library settings (default 2) splits four lines into two slides.
  assert_eq!(created.sections[0].slides.len(), 2);
  assert!(created.last_presented_at.is_none());
  assert!(
    be.mark_song_presented("amazing-grace")
      .unwrap()
      .last_presented_at
      .is_some()
  );
  let tagged = be
    .set_song_collections("amazing-grace", &["Hymns".to_string()])
    .unwrap();
  assert_eq!(tagged.collections, ["Hymns"]);
  let copy = be.duplicate_song("amazing-grace").unwrap();
  assert_eq!(be.list_songs().unwrap().songs.len(), 2);
  be.delete_song(&copy.slug).unwrap();
  assert_eq!(be.list_songs().unwrap().songs.len(), 1);
  be.reveal_song("amazing-grace").unwrap();
  assert_eq!(fx.take_calls().len(), 1);
}

#[test]
fn appcontent_presentations_round_trip() {
  let fx = Fixture::new();
  let be = &*fx.backend;
  let deck = be
    .create_presentation(&CreatePresentationInput {
      title: "Welcome".to_string(),
      ..CreatePresentationInput::default()
    })
    .unwrap();
  assert_eq!(deck.slug, "welcome");
  be.create_song(&song("Grace")).unwrap();
  let converted = be.convert_song_to_presentation("grace").unwrap();
  let copy = be.duplicate_presentation(&converted.slug).unwrap();
  be.delete_presentation(&copy.slug).unwrap();
  assert_eq!(be.list_presentations().unwrap().presentations.len(), 2);
  be.reveal_presentation("welcome").unwrap();
  assert_eq!(fx.take_calls().len(), 1);
}

#[test]
fn appcontent_locked_library_refuses_every_write() {
  let fx = Fixture::locked();
  let be = &*fx.backend;
  assert_locked(be.create_song(&song("A")));
  assert_locked(be.import_song(&ImportSongInput::default()));
  assert_locked(be.save_song(&SaveSongInput::default()));
  assert_locked(be.update_song_properties(&UpdateSongPropertiesInput::default()));
  assert_locked(be.mark_song_presented("a"));
  assert_locked(be.set_song_collections("a", &[]));
  assert_locked(be.duplicate_song("a"));
  assert_locked(be.delete_song("a"));
  assert_locked(be.set_song_section_type("a", "Verse 1", "verse"));
  assert_locked(be.set_song_arrangement("a", None));
  assert_locked(be.set_song_slide_background("a", "k", None));
  assert_locked(be.create_presentation(&CreatePresentationInput::default()));
  assert_locked(be.save_presentation(&SavePresentationInput::default()));
  assert_locked(be.duplicate_presentation("a"));
  assert_locked(be.delete_presentation("a"));
  assert_locked(be.set_presentation_collections("a", &[]));
  assert_locked(be.convert_song_to_presentation("a"));
  assert!(be.list_songs().unwrap().songs.is_empty());
  assert!(be.list_presentations().unwrap().presentations.is_empty());
}
