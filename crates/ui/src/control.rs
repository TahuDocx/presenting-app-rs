//! ui::control -- control window handle: wires key routing, splitter clamps, and pure-UI mock fixtures.
//! Layer: ui  Rank: 5 (depends on shortcuts, resize, mock_data, generated Slint component, presenting-core)
//! Invariant: every key press is decided by shortcuts::route_key; zero backend or disk IO here.

use std::collections::BTreeMap;

use presenting_core::{AppError, AppErrorCode, AppResult};
use slint::platform::Key;
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};

use crate::mock_data;
use crate::resize::{ColumnSide, compute_bottom_bin_height, compute_horizontal_column_width};
use crate::shortcuts::{KeyChord, ShortcutOutcome, route_key};
use crate::{ControlWindow, Tokens};

/// Owns the generated `ControlWindow` and connects its key routing and UI-only preview interactions.
pub struct ControlHandle {
  window: ControlWindow,
}

impl ControlHandle {
  /// Creates the control window, loads pure-UI mock studio fixtures, and wires key routing & splitters.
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
    window.set_is_macos(is_macos);

    // Populate pure-frontend mock studio fixtures (no backend wiring).
    let demo_slides = mock_data::build_demo_slides();
    window.set_menubar_menus(mock_data::build_menubar_menus(is_macos));
    window.set_service_items(mock_data::build_service_items());
    window.set_arrangement_chips(mock_data::build_arrangement_chips());
    window.set_slides(ModelRc::from(demo_slides.clone()));
    window.set_section_rows(mock_data::build_section_rows());
    window.set_songs(mock_data::build_demo_songs());
    window.set_decks(mock_data::build_demo_decks());
    window.set_media_items(mock_data::build_demo_media());
    window.set_bible_verses(mock_data::build_demo_bible_verses());
    window.set_templates(mock_data::build_demo_templates());
    window.set_timers(mock_data::build_demo_timers());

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

    // Wire pure-UI slide selection and transport stepping against the static demo slides.
    let weak = window.as_weak();
    let slides_ref = demo_slides.clone();
    window.on_slide_selected(move |index| {
      if let Some(window) = weak.upgrade() {
        apply_mock_slide(&window, &slides_ref, index);
      }
    });

    let weak = window.as_weak();
    let slides_ref = demo_slides.clone();
    window.on_step_slide(move |delta| {
      if let Some(window) = weak.upgrade() {
        let count = slides_ref.row_count() as i32;
        if count > 0 {
          let next = (window.get_active_slide_index() + delta).clamp(0, count - 1);
          apply_mock_slide(&window, &slides_ref, next);
        }
      }
    });

    let weak = window.as_weak();
    let slides_ref = demo_slides;
    window.on_next_group_clicked(move || {
      if let Some(window) = weak.upgrade() {
        let current = window.get_active_slide_index().max(0) as usize;
        if let Some(curr_slide) = slides_ref.row_data(current) {
          for idx in (current + 1)..slides_ref.row_count() {
            if let Some(candidate) = slides_ref.row_data(idx)
              && candidate.section_id != curr_slide.section_id
            {
              apply_mock_slide(&window, &slides_ref, idx as i32);
              break;
            }
          }
        }
      }
    });

    // Wire workspace splitter clamping through pure Rank 0 ui::resize math.
    window.on_resize_left_col(|start, delta, container, other| {
      compute_horizontal_column_width(start, delta, ColumnSide::Left, container, other)
    });
    window.on_resize_right_col(|start, delta, container, other| {
      compute_horizontal_column_width(start, delta, ColumnSide::Right, container, other)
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

  /// Refreshes the 4 built-in Timers using saved `timerNames` overrides.
  pub fn set_timer_names(&self, names: &BTreeMap<String, String>) {
    self
      .window
      .set_timers(mock_data::build_demo_timers_with_names(names));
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

/// Syncs the mock live preview text and active slide index (UI-only, no OutputState broadcast).
fn apply_mock_slide(
  window: &ControlWindow,
  slides: &VecModel<crate::generated::SlideCardData>,
  index: i32,
) {
  let Ok(idx) = usize::try_from(index) else {
    return;
  };
  if let Some(slide) = slides.row_data(idx) {
    window.set_active_slide_index(index);
    window.set_live_line_1(slide.line_1);
    window.set_live_line_2(slide.line_2);
    window.set_layer_content(true);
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
