//! presenting_core::ports::media -- Media library calls.
//! Layer: core  Rank: 1
//! Invariant: defaults return `not_wired("<camelName>")`; transcode progress arrives through
//! `ControlState::handle_media_transcode_progress`, not this port.

use super::not_wired;
use crate::error::AppResult;
use crate::media::{ImportMediaResult, MediaLibrarySnapshot};

/// Media calls (`listMedia` .. `removeMedia`).
pub trait MediaPort {
  /// `listMedia`.
  fn list_media(&self) -> AppResult<MediaLibrarySnapshot> {
    not_wired("listMedia")
  }
  /// `importMediaFiles`.
  fn import_media_files(
    &self,
    _file_paths: &[String],
    _collection: Option<&str>,
  ) -> AppResult<ImportMediaResult> {
    not_wired("importMediaFiles")
  }
  /// `pickMediaFiles` (empty = cancelled).
  fn pick_media_files(&self) -> AppResult<Vec<String>> {
    not_wired("pickMediaFiles")
  }
  /// `copyMediaToFolder`.
  fn copy_media_to_folder(&self, _media_id: &str) -> AppResult<MediaLibrarySnapshot> {
    not_wired("copyMediaToFolder")
  }
  /// `transcodeMedia`.
  fn transcode_media(
    &self,
    _media_id: &str,
    _keep_original: Option<bool>,
  ) -> AppResult<MediaLibrarySnapshot> {
    not_wired("transcodeMedia")
  }
  /// `cancelMediaTranscode`.
  fn cancel_media_transcode(&self, _media_id: &str) -> AppResult<()> {
    not_wired("cancelMediaTranscode")
  }
  /// `createMediaCollection`.
  fn create_media_collection(&self, _name: &str) -> AppResult<MediaLibrarySnapshot> {
    not_wired("createMediaCollection")
  }
  /// `setMediaCollections`.
  fn set_media_collections(
    &self,
    _media_id: &str,
    _collections: &[String],
  ) -> AppResult<MediaLibrarySnapshot> {
    not_wired("setMediaCollections")
  }
  /// `setMediaLoop`.
  fn set_media_loop(
    &self,
    _media_id: &str,
    _loop_playback: bool,
  ) -> AppResult<MediaLibrarySnapshot> {
    not_wired("setMediaLoop")
  }
  /// `revealMedia`.
  fn reveal_media(&self, _media_id: &str) -> AppResult<()> {
    not_wired("revealMedia")
  }
  /// `removeMedia`.
  fn remove_media(&self, _media_id: &str) -> AppResult<MediaLibrarySnapshot> {
    not_wired("removeMedia")
  }
}
