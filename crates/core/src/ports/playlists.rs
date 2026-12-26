//! presenting_core::ports::playlists -- Service playlist calls.
//! Layer: core  Rank: 1
//! Invariant: defaults return `not_wired("<camelName>")`.

use super::not_wired;
use crate::error::AppResult;
use crate::service::{PlaylistListResult, ServiceItem, ServicePlaylist};

/// Playlist calls (`listPlaylists` .. `deletePlaylist`).
pub trait PlaylistsPort {
  /// `listPlaylists`.
  fn list_playlists(&self) -> AppResult<PlaylistListResult> {
    not_wired("listPlaylists")
  }
  /// `readPlaylist`.
  fn read_playlist(&self, _id: &str) -> AppResult<ServicePlaylist> {
    not_wired("readPlaylist")
  }
  /// `createPlaylist`.
  fn create_playlist(
    &self,
    _name: &str,
    _items: Option<&[ServiceItem]>,
  ) -> AppResult<ServicePlaylist> {
    not_wired("createPlaylist")
  }
  /// `savePlaylist`.
  fn save_playlist(&self, _playlist: &ServicePlaylist) -> AppResult<ServicePlaylist> {
    not_wired("savePlaylist")
  }
  /// `deletePlaylist`.
  fn delete_playlist(&self, _id: &str) -> AppResult<()> {
    not_wired("deletePlaylist")
  }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
  use super::PlaylistsPort;
  use crate::error::{AppErrorCode, AppResult};
  use crate::ports::media::MediaPort;

  struct Fake;
  impl MediaPort for Fake {
    fn pick_media_files(&self) -> AppResult<Vec<String>> {
      Ok(vec![])
    }
  }
  impl PlaylistsPort for Fake {}

  #[test]
  fn ports_media_playlists_defaults() {
    let err = Fake.transcode_media("m1", None).unwrap_err();
    assert_eq!(err.message, "Port not wired: transcodeMedia");

    let err = Fake.set_media_loop("m1", true).unwrap_err();
    assert_eq!(err.message, "Port not wired: setMediaLoop");

    let err = Fake.create_playlist("Sunday", None).unwrap_err();
    assert_eq!(err.code, AppErrorCode::Internal);
    assert_eq!(err.message, "Port not wired: createPlaylist");

    assert_eq!(Fake.pick_media_files().unwrap(), Vec::<String>::new());
  }
}
