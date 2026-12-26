//! presenting_core::ports::songs -- Song library calls.
//! Layer: core  Rank: 1
//! Invariant: defaults return `not_wired("<camelName>")`.

use super::not_wired;
use crate::content::Song;
use crate::error::AppResult;
use crate::library_types::{
  CreateSongInput, ImportSongInput, SaveSongInput, SongListResult, UpdateSongPropertiesInput,
};
use crate::types::BackgroundSpec;

/// Song calls (`listSongs` .. `revealSong`).
pub trait SongsPort {
  /// `listSongs`.
  fn list_songs(&self) -> AppResult<SongListResult> {
    not_wired("listSongs")
  }
  /// `readSong`.
  fn read_song(&self, _slug: &str) -> AppResult<Song> {
    not_wired("readSong")
  }
  /// `saveSong`.
  fn save_song(&self, _input: &SaveSongInput) -> AppResult<Song> {
    not_wired("saveSong")
  }
  /// `importSong`.
  fn import_song(&self, _input: &ImportSongInput) -> AppResult<Song> {
    not_wired("importSong")
  }
  /// `createSong`.
  fn create_song(&self, _input: &CreateSongInput) -> AppResult<Song> {
    not_wired("createSong")
  }
  /// `updateSongProperties`.
  fn update_song_properties(&self, _input: &UpdateSongPropertiesInput) -> AppResult<Song> {
    not_wired("updateSongProperties")
  }
  /// `markSongPresented`.
  fn mark_song_presented(&self, _slug: &str) -> AppResult<Song> {
    not_wired("markSongPresented")
  }
  /// `setSongCollections`.
  fn set_song_collections(&self, _slug: &str, _collections: &[String]) -> AppResult<Song> {
    not_wired("setSongCollections")
  }
  /// `duplicateSong`.
  fn duplicate_song(&self, _slug: &str) -> AppResult<Song> {
    not_wired("duplicateSong")
  }
  /// `deleteSong`.
  fn delete_song(&self, _slug: &str) -> AppResult<()> {
    not_wired("deleteSong")
  }
  /// `setSongSectionType`.
  fn set_song_section_type(
    &self,
    _slug: &str,
    _section_label: &str,
    _type_id: &str,
  ) -> AppResult<Song> {
    not_wired("setSongSectionType")
  }
  /// `setSongArrangement` (`None` clears it).
  fn set_song_arrangement(&self, _slug: &str, _arrangement: Option<&[String]>) -> AppResult<Song> {
    not_wired("setSongArrangement")
  }
  /// `setSongSlideBackground` (`None` clears it).
  fn set_song_slide_background(
    &self,
    _slug: &str,
    _slide_key: &str,
    _background: Option<&BackgroundSpec>,
  ) -> AppResult<Song> {
    not_wired("setSongSlideBackground")
  }
  /// `revealSong`.
  fn reveal_song(&self, _slug: &str) -> AppResult<()> {
    not_wired("revealSong")
  }
}
