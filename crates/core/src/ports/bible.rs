//! presenting_core::ports::bible -- Bible translation and passage calls.
//! Layer: core  Rank: 1
//! Invariant: defaults return `not_wired("<camelName>")`.

use super::not_wired;
use crate::bible::{BibleBook, BibleLookupResult, BibleTranslationInfo, BibleVerse};
use crate::error::AppResult;

/// Bible calls (`listBibleTranslations` .. `lookupBibleReference`).
pub trait BiblePort {
  /// `listBibleTranslations`.
  fn list_bible_translations(&self) -> AppResult<Vec<BibleTranslationInfo>> {
    not_wired("listBibleTranslations")
  }
  /// `getBibleBooks`.
  fn get_bible_books(&self, _translation_id: &str) -> AppResult<Vec<BibleBook>> {
    not_wired("getBibleBooks")
  }
  /// `getBibleChapter`.
  fn get_bible_chapter(
    &self,
    _translation_id: &str,
    _book_id: u32,
    _chapter: u32,
  ) -> AppResult<Vec<BibleVerse>> {
    not_wired("getBibleChapter")
  }
  /// `lookupBibleReference`.
  fn lookup_bible_reference(
    &self,
    _translation_id: &str,
    _reference_query: &str,
  ) -> AppResult<BibleLookupResult> {
    not_wired("lookupBibleReference")
  }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
  use super::BiblePort;
  use crate::error::{AppErrorCode, AppResult};
  use crate::ports::library::LibraryPort;

  struct Fake;
  impl LibraryPort for Fake {
    fn pick_folder(&self, _t: Option<&str>, _d: Option<&str>) -> AppResult<Option<String>> {
      Ok(None)
    }
  }
  impl BiblePort for Fake {}

  #[test]
  fn ports_library_bible_defaults() {
    let err = Fake.search_library("x", None).unwrap_err();
    assert_eq!(err.message, "Port not wired: searchLibrary");

    let err = Fake.relocate_library_folder(None).unwrap_err();
    assert_eq!(err.message, "Port not wired: relocateLibraryFolder");

    let err = Fake.get_bible_chapter("kjv", 43, 3).unwrap_err();
    assert_eq!(err.message, "Port not wired: getBibleChapter");
    assert_eq!(err.code, AppErrorCode::Internal);

    assert_eq!(Fake.pick_folder(None, None).unwrap(), None);
  }
}
