//! ui::control -- control window handle: wires key routing, splitter clamps and the `Studio` state.
//! Layer: ui  Rank: 5 (depends on bind, shortcuts, resize, generated Slint component, presenting-core)
//! Invariant: every key press is decided by shortcuts::route_key; the backend is only called through `Studio`.

use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use presenting_core::ports;
use presenting_core::{AppError, AppErrorCode, AppResult};
use slint::platform::Key;
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};

use crate::bind::{SharedBackend, Studio};
use crate::resize::{
  ColumnSide, compute_bottom_bin_height, compute_horizontal_column_width,
  compute_horizontal_column_width_with_min,
};
use crate::shortcuts::{KeyChord, ShortcutOutcome, route_key};
use crate::{ControlWindow, Tokens};

/// Owns the generated `ControlWindow` and connects its key routing and UI-only preview interactions.
pub struct ControlHandle {
  window: ControlWindow,
  studio: Rc<Studio>,
}

/// Backend of a window without an app behind it: every call answers `Port not wired`.
struct NoBackend;
impl ports::app::AppPort for NoBackend {}
impl ports::backup::BackupPort for NoBackend {}
impl ports::bible::BiblePort for NoBackend {}
impl ports::layouts::LayoutsPort for NoBackend {}
impl ports::messages::MessagesPort for NoBackend {}
impl ports::library::LibraryPort for NoBackend {}
impl ports::media::MediaPort for NoBackend {}
impl ports::output::OutputPort for NoBackend {}
impl ports::playlists::PlaylistsPort for NoBackend {}
impl ports::presentations::PresentationsPort for NoBackend {}
impl ports::remote::RemotePort for NoBackend {}
impl ports::settings::SettingsPort for NoBackend {}
impl ports::songs::SongsPort for NoBackend {}
impl ports::templates::TemplatesPort for NoBackend {}

/// How often `Studio::tick` runs while the window is open.
const TICK: Duration = Duration::from_millis(250);

impl ControlHandle {
  /// Creates the control window without a backend, for the gallery and for window-only tests.
  ///
  /// # Errors
  /// Same as `with_backend`.
  pub fn new(session_token: &str, app_data_dir: &str, is_macos: bool) -> AppResult<Self> {
    Self::with_backend(session_token, app_data_dir, is_macos, Arc::new(NoBackend))
  }

  /// Creates the control window with its `Studio` state, and wires key routing & splitters.
  ///
  /// # Errors
  /// Returns `AppErrorCode::Internal` when the Slint window cannot be created.
  ///
  /// # Side Effects
  /// Creates a Slint component; no window is shown until `run` is called.
  pub fn with_backend(
    session_token: &str,
    app_data_dir: &str,
    is_macos: bool,
    backend: SharedBackend,
  ) -> AppResult<Self> {
    let window = ControlWindow::new().map_err(internal_error)?;
    window.set_session_token(SharedString::from(session_token));
    window.set_app_data_dir(SharedString::from(app_data_dir));
    window.set_is_macos(is_macos);

    // Wire M0 shortcut router.
    let weak = window.as_weak();
    window.on_key_pressed(move |text, ctrl, shift, alt, meta| {
      let chord = KeyChord {
        key: key_name(text.as_str()),
        ctrl,
        shift,
        alt,
        meta,
      };
      match route_key(&chord, is_macos) {
        ShortcutOutcome::Dispatched { label } => {
          if let Some(window) = weak.upgrade() {
            window.set_last_shortcut(SharedString::from(label));
          }
          true
        }
        ShortcutOutcome::Blocked => true,
        ShortcutOutcome::Unhandled => false,
      }
    });

    // Wire workspace splitter clamping through pure Rank 0 ui::resize math.
    window.on_resize_left_col(|start, delta, container, other| {
      compute_horizontal_column_width(start, delta, ColumnSide::Left, container, other)
    });
    window.on_resize_right_col(|start, delta, container, other, needed| {
      let side = ColumnSide::Right;
      compute_horizontal_column_width_with_min(start, delta, side, container, other, Some(needed))
    });
    window.on_resize_bottom_bin(compute_bottom_bin_height);

    // Wire UI-only toast dismissal.
    let weak = window.as_weak();
    window.on_dismiss_toast(move |id| {
      if let Some(window) = weak.upgrade() {
        let remaining: Vec<_> = window
          .get_toasts()
          .iter()
          .filter(|item| item.id != id)
          .collect();
        window.set_toasts(ModelRc::new(VecModel::from(remaining)));
      }
    });

    let studio = Studio::new(&window, backend);
    Ok(Self { window, studio })
  }

  /// The state behind the window.
  #[must_use]
  pub fn studio(&self) -> &Rc<Studio> {
    &self.studio
  }

  /// The generated Slint window, for tests and for the app layer to attach behaviour.
  #[must_use]
  pub fn window(&self) -> &ControlWindow {
    &self.window
  }

  /// The last dispatched shortcut label, or an empty string when none was dispatched.
  #[must_use]
  pub fn last_shortcut(&self) -> String {
    self.window.get_last_shortcut().to_string()
  }

  /// The session token stored on the window and used by E2E tests.
  #[must_use]
  pub fn session_token(&self) -> String {
    self.window.get_session_token().to_string()
  }

  /// True while the app-drawn context menu is shown.
  #[must_use]
  pub fn is_context_menu_open(&self) -> bool {
    self.window.get_context_menu_open()
  }

  /// True when the Light theme is active on `Tokens`.
  #[must_use]
  pub fn is_light_theme(&self) -> bool {
    self.window.global::<Tokens>().get_is_light()
  }

  /// Sets the Dark/Light theme flag on `Tokens`.
  pub fn set_light_theme(&self, is_light: bool) {
    self.window.global::<Tokens>().set_is_light(is_light);
  }

  /// Shows the control window and runs the Slint event loop until it closes.
  ///
  /// # Errors
  /// Returns `AppErrorCode::Internal` when the event loop fails.
  ///
  /// # Side Effects
  /// Blocks the calling thread until the window is closed.
  pub fn run(&self) -> AppResult<()> {
    let ticker = slint::Timer::default();
    let studio = Rc::clone(&self.studio);
    ticker.start(slint::TimerMode::Repeated, TICK, move || studio.tick());
    self.window.run().map_err(internal_error)
  }
}

/// Maps a Slint platform error to the app error type.
fn internal_error(err: impl std::fmt::Display) -> AppError {
  AppError::new(AppErrorCode::Internal, err.to_string())
}

/// Converts the key text delivered by Slint into a key name the router understands.
///
/// Slint sends special keys as private-use characters; F5 is the only one M0 routes.
fn key_name(text: &str) -> String {
  let f5: SharedString = Key::F5.into();
  if text == f5.as_str() {
    "F5".to_string()
  } else {
    text.to_string()
  }
}
