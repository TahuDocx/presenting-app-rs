//! presenting_core::ports::presentations -- Presentation library calls.
//! Layer: core  Rank: 1
//! Invariant: defaults return `not_wired("<camelName>")`.

use super::not_wired;
use crate::content::Presentation;
use crate::error::AppResult;
use crate::library_types::{
  CreatePresentationInput, PresentationListResult, SavePresentationInput,
};

/// Presentation calls (`listPresentations` .. `revealPresentation`).
pub trait PresentationsPort {
  /// `listPresentations`.
  fn list_presentations(&self) -> AppResult<PresentationListResult> {
    not_wired("listPresentations")
  }
  /// `readPresentation`.
  fn read_presentation(&self, _slug: &str) -> AppResult<Presentation> {
    not_wired("readPresentation")
  }
  /// `createPresentation`.
  fn create_presentation(&self, _input: &CreatePresentationInput) -> AppResult<Presentation> {
    not_wired("createPresentation")
  }
  /// `savePresentation`.
  fn save_presentation(&self, _input: &SavePresentationInput) -> AppResult<Presentation> {
    not_wired("savePresentation")
  }
  /// `duplicatePresentation`.
  fn duplicate_presentation(&self, _slug: &str) -> AppResult<Presentation> {
    not_wired("duplicatePresentation")
  }
  /// `deletePresentation`.
  fn delete_presentation(&self, _slug: &str) -> AppResult<()> {
    not_wired("deletePresentation")
  }
  /// `setPresentationCollections`.
  fn set_presentation_collections(
    &self,
    _slug: &str,
    _collections: &[String],
  ) -> AppResult<Presentation> {
    not_wired("setPresentationCollections")
  }
  /// `convertSongToPresentation`.
  fn convert_song_to_presentation(&self, _song_slug: &str) -> AppResult<Presentation> {
    not_wired("convertSongToPresentation")
  }
  /// `revealPresentation`.
  fn reveal_presentation(&self, _slug: &str) -> AppResult<()> {
    not_wired("revealPresentation")
  }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
  use super::PresentationsPort;
  use crate::error::{AppErrorCode, AppResult};
  use crate::ports::songs::SongsPort;

  struct Fake;

  impl SongsPort for Fake {
    fn delete_song(&self, _slug: &str) -> AppResult<()> {
      Ok(())
    }
  }

  impl PresentationsPort for Fake {}

  #[test]
  fn ports_songs_presentations_defaults() {
    let err = Fake.list_songs().unwrap_err();
    assert_eq!(err.message, "Port not wired: listSongs");

    let err = Fake.set_song_arrangement("a", None).unwrap_err();
    assert_eq!(err.message, "Port not wired: setSongArrangement");

    let err = Fake.convert_song_to_presentation("a").unwrap_err();
    assert_eq!(err.code, AppErrorCode::Internal);
    assert_eq!(err.message, "Port not wired: convertSongToPresentation");

    assert!(Fake.delete_song("a").is_ok());
  }
}
