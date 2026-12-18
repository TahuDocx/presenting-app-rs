//! presenting_app -- Binary composition root.
//! Layer: app  Rank: 4
//! Invariant: exit 0 for a secondary launch that handed off focus; exit 1 after logging any startup error.

use std::process::ExitCode;
use std::sync::{Arc, Mutex};

use presenting_app::single_instance::{self, InstanceRole};
use presenting_app::startup::{StartupContext, start};
use presenting_app::{
  E2E_ENV, FocusSlot, USER_DATA_ENV, build_control, e2e_enabled, fill_focus_slot, focus_callback,
  write_e2e_status,
};
use presenting_core::AppResult;

fn main() -> ExitCode {
  match run() {
    Ok(code) => code,
    Err(err) => {
      tracing::error!(code = ?err.code, detail = ?err.detail, "{}", err.message);
      eprintln!("presenting-app: {}", err.message);
      ExitCode::from(1)
    }
  }
}

/// Starts the app, hands off to a running instance if there is one, otherwise runs the Control window.
///
/// # Errors
/// Returns any startup, single-instance, window, or event-loop error.
///
/// # Side Effects
/// Writes logs, takes the instance lock, and runs the Slint event loop until the window closes.
fn run() -> AppResult<ExitCode> {
  let env_override = std::env::var(USER_DATA_ENV).ok();
  let e2e = e2e_enabled(std::env::var(E2E_ENV).ok().as_deref());
  let ctx = start(env_override)?;

  let slot: FocusSlot = Arc::new(Mutex::new(None));
  let focus = focus_callback(Arc::clone(&slot));
  let status_dir = ctx.app_data_dir.clone();
  let status_token = ctx.session_token.clone();
  let role = single_instance::acquire(&ctx.app_data_dir, move |count| {
    focus(count);
    if e2e {
      let _ = write_e2e_status(&status_dir, &status_token, count);
    }
  })?;

  match role {
    InstanceRole::Secondary => {
      single_instance::send_focus(&ctx.app_data_dir)?;
      Ok(ExitCode::SUCCESS)
    }
    InstanceRole::Primary(instance) => run_primary(&ctx, &slot, e2e, &instance),
  }
}

/// Builds the Control window for the primary instance, publishes E2E status, and runs it.
///
/// # Errors
/// Returns `Internal` when the window cannot be created or the event loop fails.
///
/// # Side Effects
/// Writes `e2e-status.json` when the E2E hook is on, then blocks until the window closes.
fn run_primary(
  ctx: &StartupContext,
  slot: &FocusSlot,
  e2e: bool,
  instance: &single_instance::PrimaryInstance,
) -> AppResult<ExitCode> {
  let handle = build_control(ctx)?;
  if std::env::args().any(|arg| arg == "--ui-gallery") {
    handle.window().set_gallery_open(true);
  }
  fill_focus_slot(slot, &handle);
  if e2e {
    write_e2e_status(
      &ctx.app_data_dir,
      &ctx.session_token,
      instance.focus_requests(),
    )?;
  }
  handle.run()?;
  Ok(ExitCode::SUCCESS)
}
