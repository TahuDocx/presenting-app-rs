//! app::backend::content -- Songs and presentations.
//! Layer: app  Rank: 4 (services::storage, services::presentations)
//! Invariant: every write asks `writable_paths` first.

use presenting_core::content::{Presentation, Song};
use presenting_core::error::AppResult;
use presenting_core::library_types::{
  CreatePresentationInput, CreateSongInput, ImportSongInput, PresentationListResult,
  SavePresentationInput, SaveSongInput, SongListResult, UpdateSongPropertiesInput,
};
use presenting_core::ports::presentations::PresentationsPort;
use presenting_core::ports::songs::SongsPort;
use presenting_core::types::BackgroundSpec;
use presenting_services::{presentations, storage};

use super::{AppBackend, now_ms};

impl AppBackend {
  fn max_lines_per_slide(&self) -> u32 {
    self.core.state().library.max_lines_per_slide
  }
}

impl SongsPort for AppBackend {
  fn list_songs(&self) -> AppResult<SongListResult> {
    storage::list_songs(&self.paths())
  }

  fn read_song(&self, slug: &str) -> AppResult<Song> {
    storage::read_song(&self.paths(), slug)
  }

  fn save_song(&self, input: &SaveSongInput) -> AppResult<Song> {
    storage::save_song(&self.writable_paths()?, input)
  }

  fn import_song(&self, input: &ImportSongInput) -> AppResult<Song> {
    storage::import_song(&self.writable_paths()?, input, self.max_lines_per_slide())
  }

  fn create_song(&self, input: &CreateSongInput) -> AppResult<Song> {
    storage::create_new_song(&self.writable_paths()?, input, self.max_lines_per_slide())
  }

  fn update_song_properties(&self, input: &UpdateSongPropertiesInput) -> AppResult<Song> {
    storage::update_song_properties(&self.writable_paths()?, input)
  }

  fn mark_song_presented(&self, slug: &str) -> AppResult<Song> {
    storage::mark_song_presented(&self.writable_paths()?, slug, now_ms())
  }

  fn set_song_collections(&self, slug: &str, collections: &[String]) -> AppResult<Song> {
    storage::set_song_collections(&self.writable_paths()?, slug, collections)
  }

  fn duplicate_song(&self, slug: &str) -> AppResult<Song> {
    storage::duplicate_song(&self.writable_paths()?, slug)
  }

  fn delete_song(&self, slug: &str) -> AppResult<()> {
    storage::delete_song(&self.writable_paths()?, slug)
  }

  fn set_song_section_type(
    &self,
    slug: &str,
    section_label: &str,
    type_id: &str,
  ) -> AppResult<Song> {
    storage::update_song_section_type(&self.writable_paths()?, slug, section_label, type_id)
  }

  fn set_song_arrangement(&self, slug: &str, arrangement: Option<&[String]>) -> AppResult<Song> {
    storage::update_song_arrangement(&self.writable_paths()?, slug, arrangement)
  }

  fn set_song_slide_background(
    &self,
    slug: &str,
    slide_key: &str,
    background: Option<&BackgroundSpec>,
  ) -> AppResult<Song> {
    storage::set_song_slide_background(&self.writable_paths()?, slug, slide_key, background)
  }

  fn reveal_song(&self, slug: &str) -> AppResult<()> {
    let path = storage::resolve_song_file_path(&self.paths(), slug)?;
    self.shell.reveal(&path);
    Ok(())
  }
}

impl PresentationsPort for AppBackend {
  fn list_presentations(&self) -> AppResult<PresentationListResult> {
    presentations::list_presentations(&self.paths())
  }

  fn read_presentation(&self, slug: &str) -> AppResult<Presentation> {
    presentations::read_presentation(&self.paths(), slug)
  }

  fn create_presentation(&self, input: &CreatePresentationInput) -> AppResult<Presentation> {
    presentations::create_presentation(&self.writable_paths()?, input)
  }

  fn save_presentation(&self, input: &SavePresentationInput) -> AppResult<Presentation> {
    presentations::save_presentation(&self.writable_paths()?, input)
  }

  fn duplicate_presentation(&self, slug: &str) -> AppResult<Presentation> {
    presentations::duplicate_presentation(&self.writable_paths()?, slug)
  }

  fn delete_presentation(&self, slug: &str) -> AppResult<()> {
    presentations::delete_presentation(&self.writable_paths()?, slug)
  }

  fn set_presentation_collections(
    &self,
    slug: &str,
    collections: &[String],
  ) -> AppResult<Presentation> {
    presentations::set_presentation_collections(&self.writable_paths()?, slug, collections)
  }

  fn convert_song_to_presentation(&self, song_slug: &str) -> AppResult<Presentation> {
    presentations::convert_song_to_presentation(&self.writable_paths()?, song_slug)
  }

  fn reveal_presentation(&self, slug: &str) -> AppResult<()> {
    let path = presentations::resolve_presentation_file_path(&self.paths(), slug)?;
    self.shell.reveal(&path);
    Ok(())
  }
}
