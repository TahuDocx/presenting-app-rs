//! presenting_core::ports::library -- Search, fonts, library lock and folder calls.
//! Layer: core  Rank: 1
//! Invariant: defaults return `not_wired("<camelName>")`.

use super::not_wired;
use crate::error::AppResult;
use crate::fonts::FontCatalog;
use crate::lock::LibraryLockStatus;
use crate::search::{RebuildSearchIndexResult, SearchItemKind, SearchLibraryResponse};
use crate::workspace::RelocateLibraryResult;

/// Library-wide calls (`searchLibrary` .. `relocateLibraryFolder`).
pub trait LibraryPort {
  /// `searchLibrary`.
  fn search_library(
    &self,
    _query: &str,
    _kind: Option<SearchItemKind>,
  ) -> AppResult<SearchLibraryResponse> {
    not_wired("searchLibrary")
  }
  /// `rebuildSearchIndex`.
  fn rebuild_search_index(&self) -> AppResult<RebuildSearchIndexResult> {
    not_wired("rebuildSearchIndex")
  }
  /// `listFonts`.
  fn list_fonts(&self) -> AppResult<FontCatalog> {
    not_wired("listFonts")
  }
  /// `getLibraryLockStatus`.
  fn get_library_lock_status(&self) -> AppResult<LibraryLockStatus> {
    not_wired("getLibraryLockStatus")
  }
  /// `overrideLibraryLock`.
  fn override_library_lock(&self) -> AppResult<LibraryLockStatus> {
    not_wired("overrideLibraryLock")
  }
  /// `pickFolder` (`Ok(None)` = dialog cancelled).
  fn pick_folder(
    &self,
    _title: Option<&str>,
    _default_path: Option<&str>,
  ) -> AppResult<Option<String>> {
    not_wired("pickFolder")
  }
  /// `relocateLibraryFolder` (`None` = back to the default folder).
  fn relocate_library_folder(
    &self,
    _library_folder: Option<&str>,
  ) -> AppResult<RelocateLibraryResult> {
    not_wired("relocateLibraryFolder")
  }
}
