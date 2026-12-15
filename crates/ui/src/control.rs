//! ui::control -- control window handle: wires key routing and exposes test hooks.
//! Layer: ui  Rank: 5 (depends on shortcuts, the generated Slint component, and presenting-core)
//! Invariant: every key press is decided by shortcuts::route_key; Blocked chords never reach the app.

use presenting_core::{AppError, AppErrorCode, AppResult};
use slint::platform::Key;
use slint::{ComponentHandle, SharedString};

use crate::ControlWindow;
use crate::shortcuts::{KeyChord, ShortcutOutcome, route_key};

/// Owns the generated `ControlWindow` and connects its key callback to the shortcut router.
pub struct ControlHandle {
  window: ControlWindow,
}

impl ControlHandle {
  /// Creates the control window, sets its session token and data directory, and wires key routing.
  ///
  /// # Errors
  /// Returns `AppErrorCode::Internal` when the Slint window cannot be created.
  ///
  /// # Side Effects
  /// Creates a Slint component; no window is shown until `run` is called.
  pub fn new(session_token: &str, app_data_dir: &str, is_macos: bool) -> AppResult<Self> {
    let window = ControlWindow::new().map_err(internal_error)?;
    window.set_session_token(SharedString::from(session_token));
    window.set_app_data_dir(SharedString::from(app_data_dir));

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

    Ok(Self { window })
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

  /// The session token shown in the footer and used by the E2E tests.
  #[must_use]
  pub fn session_token(&self) -> String {
    self.window.get_session_token().to_string()
  }

  /// True while the app-drawn context menu is shown.
  #[must_use]
  pub fn is_context_menu_open(&self) -> bool {
    self.window.get_context_menu_open()
  }

  /// Shows the control window and runs the Slint event loop until it closes.
  ///
  /// # Errors
  /// Returns `AppErrorCode::Internal` when the event loop fails.
  ///
  /// # Side Effects
  /// Blocks the calling thread until the window is closed.
  pub fn run(&self) -> AppResult<()> {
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
