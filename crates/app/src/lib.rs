//! presenting_app -- Application wiring: startup, single instance, control window, E2E status hook.
//! Layer: app  Rank: 4 (composition; depends on core, infra, ui)
//! Invariant: no `unwrap` or `expect` outside tests; the E2E status file is written only when
//!   `PRESENTING_APP_E2E=1`.

pub mod single_instance;
pub mod startup;

use std::path::Path;
use std::sync::{Arc, Mutex};

use presenting_core::timer_names::with_timer_name;
use presenting_core::{AppError, AppErrorCode, AppResult};
use presenting_infra::config::{load_library_settings, save_library_settings};
use presenting_ui::{ControlHandle, ControlWindow};
use slint::ComponentHandle;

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

/// Build the Control window for a started app and wire its titlebar buttons and window drag.
///
/// # Errors
/// Returns `Internal` when the Slint window cannot be created.
///
/// # Side Effects
/// Creates a Slint component; nothing is shown until `ControlHandle::run`.
pub fn build_control(ctx: &StartupContext) -> AppResult<ControlHandle> {
  let app_data_dir = ctx.app_data_dir.display().to_string();
  let handle = ControlHandle::new(&ctx.session_token, &app_data_dir, cfg!(target_os = "macos"))?;
  if let Ok(settings) = load_library_settings(&ctx.paths, true) {
    handle.set_timer_names(&settings.timer_names);
  }
  let window = handle.window();

  let paths = ctx.paths.clone();
  let weak = window.as_weak();
  window.on_timer_renamed(move |timer_id, new_name| {
    if let Ok(mut settings) = load_library_settings(&paths, false) {
      settings.timer_names =
        with_timer_name(&settings.timer_names, timer_id.as_str(), new_name.as_str());
      let _ = save_library_settings(&paths, &settings);
      if let Some(window) = weak.upgrade() {
        window.set_timers(presenting_ui::mock_data::build_demo_timers_with_names(
          &settings.timer_names,
        ));
      }
    }
  });

  let weak = window.as_weak();
  window.on_titlebar_drag_start(move || {
    if let Some(window) = weak.upgrade() {
      use slint::winit_030::WinitWindowAccessor;
      window.window().with_winit_window(|winit_window| {
        let _ = winit_window.drag_window();
      });
    }
  });

  let weak = window.as_weak();
  window.on_minimize_clicked(move || {
    if let Some(window) = weak.upgrade() {
      window.window().set_minimized(true);
    }
  });

  let weak = window.as_weak();
  window.on_maximize_clicked(move || {
    if let Some(window) = weak.upgrade() {
      let maximized = window.window().is_maximized();
      window.window().set_maximized(!maximized);
    }
  });

  let weak = window.as_weak();
  window.on_close_clicked(move || {
    if let Some(window) = weak.upgrade() {
      let _ = window.window().hide();
    }
    let _ = slint::quit_event_loop();
  });

  Ok(handle)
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
        use slint::winit_030::WinitWindowAccessor;
        window
          .window()
          .with_winit_window(|winit_window| winit_window.focus_window());
      }
    });
  }
}
