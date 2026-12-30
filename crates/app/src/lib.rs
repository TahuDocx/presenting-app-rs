//! presenting_app -- Application wiring: startup, single instance, control window, E2E status hook.
//! Layer: app  Rank: 4 (composition; depends on core, infra, ui)
//! Invariant: no `unwrap` or `expect` outside tests; the E2E status file is written only when
//!   `PRESENTING_APP_E2E=1`.

pub mod backend;
mod display_windows;
mod local_time;
pub mod single_instance;
pub mod startup;
mod wiring;

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::{Rc, Weak};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use presenting_core::{AppError, AppErrorCode, AppResult};
use presenting_ui::{ControlHandle, ControlWindow};
use slint::ComponentHandle;
use slint::winit_030::winit::dpi::{LogicalSize, PhysicalPosition, PhysicalSize};
use slint::winit_030::winit::event::WindowEvent;
use slint::winit_030::{EventResult, WinitWindowAccessor};

use crate::startup::StartupContext;

/// Env var naming the appData override directory.
pub const USER_DATA_ENV: &str = "PRESENTING_APP_USER_DATA";

/// Env var that turns on the E2E status file when set to `1`.
pub const E2E_ENV: &str = "PRESENTING_APP_E2E";

/// File name of the E2E status file inside the appData directory.
pub const E2E_STATUS_FILE_NAME: &str = "e2e-status.json";

/// Whether the E2E status hook is enabled for an env value (only the exact value `1` enables it).
#[must_use]
pub fn e2e_enabled(env_value: Option<&str>) -> bool {
  env_value == Some("1")
}

/// What the message box says when the app cannot start: the message, then the detail if there is one.
#[must_use]
pub fn start_failure_text(error: &AppError) -> String {
  match &error.detail {
    Some(detail) => format!("{}\n\n{detail}", error.message),
    None => error.message.clone(),
  }
}

/// Write `<app_data_dir>/e2e-status.json` with the camelCase keys `sessionToken`, `appDataDir`, `focusRequests`.
///
/// # Errors
/// Returns `IoError` when the status file cannot be written.
///
/// # Side Effects
/// Overwrites `e2e-status.json` (written to a temp file, then renamed into place).
pub fn write_e2e_status(
  app_data_dir: &Path,
  session_token: &str,
  focus_requests: u64,
) -> AppResult<()> {
  let status = serde_json::json!({
    "sessionToken": session_token,
    "appDataDir": app_data_dir.display().to_string(),
    "focusRequests": focus_requests,
  });
  let final_path = app_data_dir.join(E2E_STATUS_FILE_NAME);
  let temp_path = app_data_dir.join(format!("{E2E_STATUS_FILE_NAME}.tmp"));
  std::fs::write(&temp_path, status.to_string()).map_err(|err| {
    AppError::new(
      AppErrorCode::IoError,
      "Failed to write the E2E status file.",
    )
    .with_detail(err.to_string())
  })?;
  std::fs::rename(&temp_path, &final_path).map_err(|err| {
    AppError::new(
      AppErrorCode::IoError,
      "Failed to move the E2E status file into place.",
    )
    .with_detail(err.to_string())
  })
}

/// Shared slot holding the Control window's weak handle, filled once the window exists.
///
/// The focus listener starts before the window is built, so it reads the window through this slot.
pub type FocusSlot = Arc<Mutex<Option<slint::Weak<ControlWindow>>>>;

/// Build the Control window for a started app on the real backend, and wire the window drag.
///
/// # Errors
/// Returns the backend's error when the library cannot be opened, or `Internal` without a window.
///
/// # Side Effects
/// Takes the library lock until the handle is dropped; nothing is shown until `ControlHandle::run`.
pub fn build_control(ctx: &StartupContext) -> AppResult<ControlHandle> {
  let handle = wiring::connect(&ctx.app_data_dir, &ctx.session_token)?;
  let window = handle.window();

  let weak = window.as_weak();
  window.on_titlebar_drag_start(move || {
    if let Some(window) = weak.upgrade() {
      window.window().with_winit_window(|winit_window| {
        let _ = winit_window.drag_window();
      });
    }
  });
  watch_window_events(&handle);

  Ok(handle)
}

/// The size a window narrower than `smallest_width` (logical px) must grow to; `None` when it is wide enough.
///
/// A window without an area is minimized, and stays as it is.
fn widened_size(
  size: PhysicalSize<u32>,
  smallest_width: f32,
  scale_factor: f32,
) -> Option<PhysicalSize<u32>> {
  let smallest = LogicalSize::new(smallest_width, 0.0).to_physical::<u32>(f64::from(scale_factor));
  let too_narrow = size.width > 0 && size.width < smallest.width;
  too_narrow.then(|| PhysicalSize::new(smallest.width, size.height))
}

/// Left edge that keeps a window of this width inside the screen; the screen's own left edge when it is too wide.
fn left_edge_on_screen(left: i32, width: u32, screen_left: i32, screen_width: u32) -> i32 {
  let screen_right = screen_left.saturating_add_unsigned(screen_width);
  left
    .min(screen_right.saturating_sub_unsigned(width))
    .max(screen_left)
}

/// Keep the window's smallest width, and hand dropped files to the state.
///
/// # Side Effects
/// Registers the window's only winit event callback.
fn watch_window_events(handle: &ControlHandle) {
  let weak = handle.window().as_weak();
  let studio = Rc::downgrade(handle.studio());
  // One drop of several files comes as one event per file, all in the same turn of the event loop.
  let dropped = Rc::new(RefCell::new(Vec::new()));
  let window = handle.window().window();
  window.on_winit_window_event(move |window, event| {
    match event {
      WindowEvent::Resized(size) => {
        if let Some(control) = weak.upgrade() {
          keep_smallest_width(window, *size, control.get_smallest_width());
        }
      }
      WindowEvent::DroppedFile(path) => {
        let is_first = dropped.borrow().is_empty();
        dropped.borrow_mut().push(path.clone());
        if is_first {
          let (dropped, studio) = (Rc::clone(&dropped), Weak::clone(&studio));
          slint::Timer::single_shot(Duration::ZERO, move || {
            let paths: Vec<PathBuf> = dropped.take();
            if let Some(studio) = studio.upgrade() {
              studio.files_dropped(&paths, |path| std::fs::read(path));
            }
          });
        }
      }
      _ => {}
    }
    EventResult::Propagate
  });
}

/// Widen the window as soon as Windows snaps it narrower than its minimum width.
///
/// Windows' snap ignores the minimum, and Slint applies it only at a later layout change, so the window
/// would grow when the user clicks something else. A maximized window keeps the size of its screen.
///
/// # Side Effects
/// Resizes the window and keeps it on its screen.
fn keep_smallest_width(window: &slint::Window, size: PhysicalSize<u32>, smallest: f32) {
  let Some(grown) = widened_size(size, smallest, window.scale_factor()) else {
    return;
  };
  window.with_winit_window(|winit_window| {
    if winit_window.is_maximized() {
      return;
    }
    let _ = winit_window.request_inner_size(grown);
    let position = winit_window.outer_position();
    if let (Ok(at), Some(screen)) = (position, winit_window.current_monitor()) {
      let (screen_left, screen_width) = (screen.position().x, screen.size().width);
      let left = left_edge_on_screen(at.x, grown.width, screen_left, screen_width);
      if left != at.x {
        winit_window.set_outer_position(PhysicalPosition::new(left, at.y));
      }
    }
  });
}

/// Stores the Control window's weak handle in `slot`, so focus requests can reach it.
///
/// # Side Effects
/// Replaces any previous value in `slot`.
pub fn fill_focus_slot(slot: &FocusSlot, handle: &ControlHandle) {
  if let Ok(mut guard) = slot.lock() {
    *guard = Some(handle.window().as_weak());
  }
}

/// Returns a callback for `single_instance::acquire` that shows and un-minimizes the Control window.
///
/// The callback runs on the listener thread and hops to the Slint event loop itself; it does nothing
/// until `fill_focus_slot` has run.
///
/// # Side Effects
/// Queues work on the Slint event loop each time a focus request arrives.
pub fn focus_callback(slot: FocusSlot) -> impl Fn(u64) + Send + 'static {
  move |_count: u64| {
    let weak = slot.lock().ok().and_then(|guard| guard.clone());
    let Some(weak) = weak else {
      return;
    };
    let _ = slint::invoke_from_event_loop(move || {
      if let Some(window) = weak.upgrade() {
        window.window().set_minimized(false);
        let _ = window.window().show();
        // `show()` does not raise an already-visible window. winit's `focus_window()` does, and
        // on Windows it works around the foreground lock that blocks background processes.
        window
          .window()
          .with_winit_window(|winit_window| winit_window.focus_window());
      }
    });
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn a_failed_start_says_why() {
    let error = AppError::new(AppErrorCode::IoError, "Failed to create folder: X:/library");
    assert_eq!(
      start_failure_text(&error),
      "Failed to create folder: X:/library"
    );
    assert_eq!(
      start_failure_text(&error.with_detail("Access is denied.")),
      "Failed to create folder: X:/library\n\nAccess is denied."
    );
  }

  #[test]
  fn a_snapped_window_grows_to_the_smallest_width() {
    let grown = |width, height, scale| {
      let size = widened_size(PhysicalSize::new(width, height), 1280.0, scale);
      size.map(|size| (size.width, size.height))
    };
    assert_eq!(grown(960, 1032, 1.0), Some((1280, 1032)));
    assert_eq!(grown(1280, 1032, 1.0), None);
    assert_eq!(grown(1920, 1032, 1.0), None);
    assert_eq!(grown(1280, 700, 1.25), Some((1600, 700)));
    assert_eq!(grown(0, 0, 1.0), None);
  }

  #[test]
  fn a_grown_window_stays_on_its_screen() {
    assert_eq!(left_edge_on_screen(960, 1280, 0, 1920), 640);
    assert_eq!(left_edge_on_screen(0, 1280, 0, 1920), 0);
    assert_eq!(left_edge_on_screen(-960, 1280, -1920, 1920), -1280);
    assert_eq!(left_edge_on_screen(2880, 1280, 1920, 1920), 2560);
    assert_eq!(left_edge_on_screen(512, 1280, 0, 1024), 0);
  }
}
