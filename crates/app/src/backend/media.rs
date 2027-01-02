//! app::backend::media -- Media library, transcoding, Bible lookups and Bible import.
//! Layer: app  Rank: 4 (services::{media, bible, bible_import})
//! Invariant: `transcode_media` and `import_bible_xml` block until they end; call them from a worker thread.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use presenting_core::bible::{
  BibleBook, BibleLookupResult, BibleSearchResult, BibleTranslationInfo, BibleVerse,
};
use presenting_core::error::AppResult;
use presenting_core::media::{ImportMediaResult, MediaLibrarySnapshot};
use presenting_core::ports::bible::BiblePort;
use presenting_core::ports::media::MediaPort;
use presenting_infra::media_still::read_media_still;
use presenting_services::media::TranscodeMediaOptions;
use presenting_services::{bible, bible_import, media};
use presenting_stage::media::PictureSource;

use super::{AppBackend, BackendEvent, FileFilter};

/// Type list of the media import dialog.
const MEDIA_FILTERS: [FileFilter<'static>; 2] = [
  (
    "Media Files",
    &[
      "png", "jpg", "jpeg", "webp", "gif", "svg", "bmp", "mp4", "webm", "mov", "mkv", "avi", "wmv",
      "m4v", "mp3", "wav", "ogg", "aac", "m4a", "flac",
    ],
  ),
  ("All Files", &["*"]),
];

/// Type list of the Bible import dialog.
const BIBLE_FILTERS: [FileFilter<'static>; 2] = [
  ("Bible XML Files", &["xml", "osis", "usfx"]),
  ("All Files", &["*"]),
];

impl AppBackend {
  fn media_folder(&self) -> Option<String> {
    self.core.state().library.media_folder.clone()
  }

  /// File behind a media address. `None` when it is not a part of the library. Reads `media.json`; call
  /// it from a worker thread.
  pub fn media_path(&self, url: &str) -> Option<PathBuf> {
    media::resolve_media_url(&self.paths(), self.media_folder().as_deref(), url)
  }

  /// Bytes of a stage picture: the file itself, or a still picture of it as PNG. `None` when the
  /// file is missing, unreadable or not a part of the library. Blocks; call it from a worker thread.
  pub fn read_stage_picture(&self, url: &str, source: PictureSource) -> Option<Vec<u8>> {
    let path = self.media_path(url)?;
    let bytes = match source {
      PictureSource::File => std::fs::read(&path).map_err(|error| error.to_string()),
      PictureSource::Still => read_media_still(&path).map_err(|error| error.message),
    };
    bytes
      .inspect_err(|error| tracing::warn!(%url, %error, "Could not read a stage picture"))
      .ok()
  }
}

impl MediaPort for AppBackend {
  fn list_media(&self) -> AppResult<MediaLibrarySnapshot> {
    media::list_media(&self.paths(), self.media_folder().as_deref())
  }

  fn import_media_files(
    &self,
    file_paths: &[String],
    collection: Option<&str>,
  ) -> AppResult<ImportMediaResult> {
    let paths = self.writable_paths()?;
    media::import_media_files(
      &paths,
      file_paths,
      self.media_folder().as_deref(),
      collection,
    )
  }

  fn pick_media_files(&self) -> AppResult<Vec<String>> {
    let picked = self
      .shell
      .pick_files("Import Media Files", None, &MEDIA_FILTERS, true);
    Ok(
      picked
        .iter()
        .map(|path| path.display().to_string())
        .collect(),
    )
  }

  fn copy_media_to_folder(&self, media_id: &str) -> AppResult<MediaLibrarySnapshot> {
    let paths = self.writable_paths()?;
    media::copy_media_into_folder(&paths, media_id, self.media_folder().as_deref())
  }

  fn transcode_media(
    &self,
    media_id: &str,
    keep_original: Option<bool>,
  ) -> AppResult<MediaLibrarySnapshot> {
    let paths = self.writable_paths()?;
    let cancel = Arc::new(AtomicBool::new(false));
    self
      .core
      .state()
      .transcodes
      .insert(media_id.to_string(), Arc::clone(&cancel));
    let result = media::transcode_media_item(
      &paths,
      media_id,
      self.media_folder().as_deref(),
      TranscodeMediaOptions {
        keep_original: keep_original.unwrap_or(false),
        cancel: Some(&cancel),
      },
      &mut |progress| self.core.emit(BackendEvent::TranscodeProgress(progress)),
    );
    let mut state = self.core.state();
    if state
      .transcodes
      .get(media_id)
      .is_some_and(|current| Arc::ptr_eq(current, &cancel))
    {
      state.transcodes.remove(media_id);
    }
    drop(state);
    result
  }

  fn cancel_media_transcode(&self, media_id: &str) -> AppResult<()> {
    if let Some(cancel) = self.core.state().transcodes.remove(media_id) {
      cancel.store(true, Ordering::Release);
    }
    Ok(())
  }

  fn create_media_collection(&self, name: &str) -> AppResult<MediaLibrarySnapshot> {
    let paths = self.writable_paths()?;
    media::create_media_collection(&paths, name, self.media_folder().as_deref())
  }

  fn set_media_collections(
    &self,
    media_id: &str,
    collections: &[String],
  ) -> AppResult<MediaLibrarySnapshot> {
    let paths = self.writable_paths()?;
    media::set_media_item_collections(
      &paths,
      media_id,
      collections,
      self.media_folder().as_deref(),
    )
  }

  fn set_media_loop(&self, media_id: &str, loop_playback: bool) -> AppResult<MediaLibrarySnapshot> {
    let paths = self.writable_paths()?;
    media::set_media_item_loop(
      &paths,
      media_id,
      loop_playback,
      self.media_folder().as_deref(),
    )
  }

  fn reveal_media(&self, media_id: &str) -> AppResult<()> {
    let path = media::get_media_item_file_path(&self.paths(), media_id)?;
    self.shell.reveal(&path);
    Ok(())
  }

  fn remove_media(&self, media_id: &str) -> AppResult<MediaLibrarySnapshot> {
    let paths = self.writable_paths()?;
    media::remove_media_item(&paths, media_id, self.media_folder().as_deref())
  }
}

impl BiblePort for AppBackend {
  fn list_bible_translations(&self) -> AppResult<Vec<BibleTranslationInfo>> {
    bible::list_bible_translations(&self.paths())
  }

  fn get_bible_books(&self, translation_id: &str) -> AppResult<Vec<BibleBook>> {
    bible::get_bible_books(&self.paths(), translation_id)
  }

  fn get_bible_chapter(
    &self,
    translation_id: &str,
    book_id: u32,
    chapter: u32,
  ) -> AppResult<Vec<BibleVerse>> {
    bible::get_bible_chapter(&self.paths(), translation_id, book_id, chapter)
  }

  fn lookup_bible_reference(
    &self,
    translation_id: &str,
    reference_query: &str,
  ) -> AppResult<BibleLookupResult> {
    bible::lookup_bible_reference(&self.paths(), translation_id, reference_query)
  }

  fn search_bible(&self, translation_id: &str, query: &str) -> AppResult<BibleSearchResult> {
    bible::search_bible(&self.paths(), translation_id, query)
  }

  fn pick_bible_file(&self) -> AppResult<Option<String>> {
    let picked = self.shell.pick_files(
      "Import Bible (Zefania, OSIS or USFX)",
      None,
      &BIBLE_FILTERS,
      false,
    );
    Ok(picked.first().map(|path| path.display().to_string()))
  }

  fn import_bible_xml(&self, file_path: &str) -> AppResult<BibleTranslationInfo> {
    let paths = self.writable_paths()?;
    bible_import::import_bible_xml(&paths, Path::new(file_path), &mut |percent| {
      self.core.emit(BackendEvent::BibleImportProgress(percent));
    })
  }
}
