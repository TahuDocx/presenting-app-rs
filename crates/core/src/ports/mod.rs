//! presenting_core::ports -- Backend traits that `ui::state` calls and `app` implements.
//! Layer: core  Rank: 1 (uses core types and core::error only)
//! Invariant: one file per domain; every method defaults to `not_wired`, like React tests that stub
//! only the bridge methods they use. `on*` listeners are not ports: `app` calls state handlers.

use crate::error::{AppError, AppErrorCode, AppResult};

pub mod app;
pub mod backup;
pub mod bible;
pub mod layouts;
pub mod library;
pub mod media;
pub mod messages;
pub mod output;
pub mod playlists;
pub mod presentations;
pub mod remote;
pub mod settings;
pub mod songs;
pub mod templates;

/// Error every unimplemented port method returns: `Internal` "Port not wired: <camelName>".
///
/// # Errors
/// Always returns `Err`.
pub fn not_wired<T>(method: &str) -> AppResult<T> {
  Err(AppError::new(
    AppErrorCode::Internal,
    format!("Port not wired: {method}"),
  ))
}

/// Every backend port in one bound (`window.presenter` in React).
pub trait Backend:
  app::AppPort
  + settings::SettingsPort
  + songs::SongsPort
  + presentations::PresentationsPort
  + library::LibraryPort
  + bible::BiblePort
  + media::MediaPort
  + playlists::PlaylistsPort
  + layouts::LayoutsPort
  + messages::MessagesPort
  + templates::TemplatesPort
  + backup::BackupPort
  + remote::RemotePort
  + output::OutputPort
{
}

impl<T> Backend for T where
  T: app::AppPort
    + settings::SettingsPort
    + songs::SongsPort
    + presentations::PresentationsPort
    + library::LibraryPort
    + bible::BiblePort
    + media::MediaPort
    + playlists::PlaylistsPort
    + layouts::LayoutsPort
    + messages::MessagesPort
    + templates::TemplatesPort
    + backup::BackupPort
    + remote::RemotePort
    + output::OutputPort
{
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
  use super::Backend;
  use super::output::OutputPort;
  use super::songs::SongsPort;
  use crate::error::AppResult;
  use crate::types::{BackgroundPriority, create_initial_output_state};

  struct Fake;
  impl super::app::AppPort for Fake {}
  impl super::settings::SettingsPort for Fake {}
  impl SongsPort for Fake {
    fn delete_song(&self, _slug: &str) -> AppResult<()> {
      Ok(())
    }
  }
  impl super::presentations::PresentationsPort for Fake {}
  impl super::library::LibraryPort for Fake {}
  impl super::bible::BiblePort for Fake {}
  impl super::media::MediaPort for Fake {}
  impl super::playlists::PlaylistsPort for Fake {}
  impl super::layouts::LayoutsPort for Fake {}
  impl super::messages::MessagesPort for Fake {}
  impl super::templates::TemplatesPort for Fake {}
  impl super::backup::BackupPort for Fake {}
  impl super::remote::RemotePort for Fake {}
  impl OutputPort for Fake {}

  fn via(be: &dyn Backend) -> String {
    be.list_songs().unwrap_err().message
  }

  #[test]
  fn ports_output_backend_dyn() {
    assert_eq!(via(&Fake), "Port not wired: listSongs");
    assert!((&Fake as &dyn Backend).delete_song("x").is_ok());
    let state = create_initial_output_state(BackgroundPriority::Slide, None, None, None, 0.0);
    let err = (&Fake as &dyn Backend)
      .broadcast_output(&state)
      .unwrap_err();
    assert_eq!(err.message, "Port not wired: broadcastOutput");
  }
}
