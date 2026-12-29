//! app::backend::library -- Search, fonts, library lock, folder choice, relocation and file watching.
//! Layer: app  Rank: 4 (services::search, infra::{fonts, lock, watcher})
//! Invariant: moving the library releases the old lock before taking the new one.

use std::path::Path;
use std::sync::{Arc, PoisonError};

use presenting_core::error::AppResult;
use presenting_core::fonts::FontCatalog;
use presenting_core::js_text::js_trim;
use presenting_core::library_change::DEFAULT_DEBOUNCE_MS;
use presenting_core::lock::LibraryLockStatus;
use presenting_core::ports::library::LibraryPort;
use presenting_core::search::{RebuildSearchIndexResult, SearchItemKind, SearchLibraryResponse};
use presenting_core::workspace::RelocateLibraryResult;
use presenting_infra::config::load_library_settings;
use presenting_infra::fonts::list_font_catalog;
use presenting_infra::lock::{current_host, release_library_lock};
use presenting_infra::watcher::watch_library_folder;
use presenting_services::search;
use serde_json::json;

use super::{AppBackend, BackendEvent, acquire_lock, own_pid, provision_bibles};

impl AppBackend {
  /// Watch the current library folder; replaces the previous watcher.
  pub(super) fn watch_library(&self) {
    let core = Arc::clone(&self.core);
    let next = watch_library_folder(
      &self.paths().library_dir,
      DEFAULT_DEBOUNCE_MS,
      Box::new(move |change| core.emit(BackendEvent::LibraryChanged(change))),
    );
    *self.watcher.lock().unwrap_or_else(PoisonError::into_inner) = next;
  }

  /// Bring the search index up to date on a worker thread; a failure is only logged.
  pub(super) fn sync_index_in_background(&self) {
    let paths = self.paths();
    std::thread::spawn(move || {
      if let Err(err) = search::sync_search_index(&paths) {
        tracing::error!(message = %err.message, detail = ?err.detail, "Search index sync failed");
      }
    });
  }
}

impl LibraryPort for AppBackend {
  fn search_library(
    &self,
    query: &str,
    kind: Option<SearchItemKind>,
  ) -> AppResult<SearchLibraryResponse> {
    search::query_search_index(&self.paths(), query, kind)
  }

  fn rebuild_search_index(&self) -> AppResult<RebuildSearchIndexResult> {
    search::rebuild_search_index(&self.paths())
  }

  fn list_fonts(&self) -> AppResult<FontCatalog> {
    Ok(list_font_catalog(false))
  }

  fn get_library_lock_status(&self) -> AppResult<LibraryLockStatus> {
    Ok(self.core.state().lock.clone())
  }

  fn override_library_lock(&self) -> AppResult<LibraryLockStatus> {
    let status = acquire_lock(&self.paths().library_lock, true)?;
    self.core.state().lock = status.clone();
    self.core.emit(BackendEvent::LockChanged(status.clone()));
    Ok(status)
  }

  fn pick_folder(
    &self,
    title: Option<&str>,
    default_path: Option<&str>,
  ) -> AppResult<Option<String>> {
    let title = title
      .map(js_trim)
      .filter(|t| !t.is_empty())
      .unwrap_or("Select Folder");
    let start = default_path.map(js_trim).filter(|p| !p.is_empty());
    let picked = self.shell.pick_folder(title, start.map(Path::new));
    Ok(picked.map(|path| path.display().to_string()))
  }

  fn relocate_library_folder(
    &self,
    library_folder: Option<&str>,
  ) -> AppResult<RelocateLibraryResult> {
    let (previous_lock, was_read_only) = {
      let state = self.core.state();
      (state.paths.library_lock.clone(), state.lock.read_only)
    };
    let machine = self.patch_machine(&json!({ "libraryFolder": library_folder }))?;
    let paths = self.paths();
    if !was_read_only && previous_lock != paths.library_lock {
      release_library_lock(&previous_lock, own_pid(), &current_host());
    }
    let lock = acquire_lock(&paths.library_lock, false)?;
    self.core.state().lock = lock.clone();
    self.sync_index_in_background();
    if !lock.read_only {
      provision_bibles(&paths, &self.bibles_dir);
    }
    let library = presenting_services::settings::hydrate_library_settings(
      &paths,
      load_library_settings(&paths, lock.read_only)?,
    );
    self.core.state().library = library.clone();
    self.watch_library();
    self.core.emit(BackendEvent::LockChanged(lock.clone()));
    Ok(RelocateLibraryResult {
      machine,
      library,
      lock_status: lock,
      library_dir: paths.library_dir.display().to_string(),
    })
  }
}
