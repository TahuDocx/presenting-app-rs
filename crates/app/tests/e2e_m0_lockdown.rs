//! tests/e2e_m0_lockdown -- Rust port of tests/e2e/m0-lockdown.spec.ts for the M0 app shell.
//! Layer: tests  Rank: test (spawns the built binary, or drives the Control window headlessly)
//! Invariant: every test uses its own PRESENTING_APP_USER_DATA temp directory; spawned apps are killed on drop.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use presenting_app::startup::{StartupContext, start};
use presenting_app::{E2E_ENV, E2E_STATUS_FILE_NAME, USER_DATA_ENV, build_control};
use presenting_ui::ControlHandle;
use presenting_ui::state::control::default_demo_deck;
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, LogicalSize, SharedString};

const STATUS_TIMEOUT: Duration = Duration::from_secs(15);
const EXIT_TIMEOUT: Duration = Duration::from_secs(5);

/// A spawned app process that is killed when the guard is dropped, even if a test fails.
struct AppProcess {
  child: Child,
}

impl AppProcess {
  /// Spawns the built `presenting-app` binary with an isolated appData dir and the E2E hook on.
  fn spawn(user_data_dir: &Path) -> Self {
    let child = Command::new(env!("CARGO_BIN_EXE_presenting-app"))
      .env(USER_DATA_ENV, user_data_dir)
      .env(E2E_ENV, "1")
      .stdin(Stdio::null())
      .stdout(Stdio::null())
      .stderr(Stdio::null())
      .spawn()
      .expect("spawn presenting-app");
    Self { child }
  }
}

impl Drop for AppProcess {
  fn drop(&mut self) {
    let _ = self.child.kill();
    let _ = self.child.wait();
  }
}

/// Reads `e2e-status.json` from `app_data_dir`, polling until it parses or the timeout passes.
fn wait_for_status(app_data_dir: &Path, timeout: Duration) -> serde_json::Value {
  let path = app_data_dir.join(E2E_STATUS_FILE_NAME);
  let deadline = Instant::now() + timeout;
  loop {
    let parsed = fs::read_to_string(&path)
      .ok()
      .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok());
    if let Some(value) = parsed {
      return value;
    }
    assert!(
      Instant::now() < deadline,
      "e2e-status.json not written within {timeout:?}"
    );
    thread::sleep(Duration::from_millis(50));
  }
}

/// Returns the latest status, or panics if it cannot be read (used after `wait_for_status`).
fn current_status(app_data_dir: &Path) -> serde_json::Value {
  wait_for_status(app_data_dir, STATUS_TIMEOUT)
}

/// True when any file in `<app_data_dir>/logs` contains the startup message.
fn log_contains_startup_message(app_data_dir: &Path) -> bool {
  let logs_dir = app_data_dir.join("logs");
  let Ok(entries) = fs::read_dir(&logs_dir) else {
    return false;
  };
  entries.flatten().any(|entry| {
    fs::read_to_string(entry.path())
      .map(|text| text.contains(presenting_infra::logging::STARTUP_MESSAGE))
      .unwrap_or(false)
  })
}

/// Polls until `condition` holds or the timeout passes; returns whether it held.
fn wait_until(timeout: Duration, mut condition: impl FnMut() -> bool) -> bool {
  let deadline = Instant::now() + timeout;
  loop {
    if condition() {
      return true;
    }
    if Instant::now() >= deadline {
      return false;
    }
    thread::sleep(Duration::from_millis(50));
  }
}

/// Waits for a child to exit, up to `timeout`; returns its status or `None` when still running.
fn wait_for_exit(child: &mut Child, timeout: Duration) -> Option<ExitStatus> {
  let deadline = Instant::now() + timeout;
  loop {
    if let Some(status) = child.try_wait().unwrap() {
      return Some(status);
    }
    if Instant::now() >= deadline {
      return None;
    }
    thread::sleep(Duration::from_millis(20));
  }
}

#[test]
fn launches_and_writes_startup_log() {
  let dir = tempfile::tempdir().unwrap();
  let _app = AppProcess::spawn(dir.path());

  let status = wait_for_status(dir.path(), STATUS_TIMEOUT);
  let app_data_dir = PathBuf::from(status["appDataDir"].as_str().unwrap());
  assert_eq!(app_data_dir, dir.path());
  assert!(!status["sessionToken"].as_str().unwrap().is_empty());

  assert!(wait_until(STATUS_TIMEOUT, || log_contains_startup_message(
    dir.path()
  )));
}

#[test]
fn second_instance_exits_quickly_while_first_stays_open() {
  let dir = tempfile::tempdir().unwrap();
  let mut first = AppProcess::spawn(dir.path());
  let token_before = wait_for_status(dir.path(), STATUS_TIMEOUT)["sessionToken"]
    .as_str()
    .unwrap()
    .to_string();

  let mut second = Command::new(env!("CARGO_BIN_EXE_presenting-app"))
    .env(USER_DATA_ENV, dir.path())
    .env(E2E_ENV, "1")
    .stdin(Stdio::null())
    .stdout(Stdio::null())
    .stderr(Stdio::null())
    .spawn()
    .expect("spawn second presenting-app");
  let exit = wait_for_exit(&mut second, EXIT_TIMEOUT).expect("second instance exits within 5 s");
  assert_eq!(exit.code(), Some(0));

  assert!(
    first.child.try_wait().unwrap().is_none(),
    "first instance must stay open"
  );

  assert!(wait_until(STATUS_TIMEOUT, || {
    let status = current_status(dir.path());
    status["focusRequests"].as_u64().unwrap_or(0) >= 1
  }));
  let status = current_status(dir.path());
  assert_eq!(status["sessionToken"].as_str().unwrap(), token_before);
}

/// Builds the Control window headlessly from a started app context, the way the app does.
fn headless_control(ctx: &StartupContext) -> ControlHandle {
  let handle = build_control(ctx).expect("control window");
  handle
    .window()
    .window()
    .dispatch_event(WindowEvent::WindowActiveChanged(true));
  handle
}

/// The F5 key as Slint delivers it in key text (a private-use character).
fn f5_text() -> String {
  let text: SharedString = Key::F5.into();
  text.to_string()
}

/// Sends one key press followed by its release.
fn tap(handle: &ControlHandle, text: &str) {
  let window = handle.window().window();
  let text = SharedString::from(text);
  window.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
  window.dispatch_event(WindowEvent::KeyReleased { text });
}

/// Holds a modifier, taps a key, then releases the modifier.
fn tap_with_modifier(handle: &ControlHandle, modifier: Key, text: &str) {
  let window = handle.window().window();
  let modifier_text: SharedString = modifier.into();
  window.dispatch_event(WindowEvent::KeyPressed {
    text: modifier_text.clone(),
  });
  tap(handle, text);
  window.dispatch_event(WindowEvent::KeyReleased {
    text: modifier_text,
  });
}

/// Sends a right-button click at a logical position.
fn right_click(handle: &ControlHandle, x: f32, y: f32) {
  let window = handle.window().window();
  let position = LogicalPosition::new(x, y);
  window.dispatch_event(WindowEvent::PointerMoved { position });
  window.dispatch_event(WindowEvent::PointerPressed {
    position,
    button: PointerEventButton::Right,
  });
  window.dispatch_event(WindowEvent::PointerReleased {
    position,
    button: PointerEventButton::Right,
  });
}

/// Right-click on a slide opens the app-drawn menu; the native menu is suppressed by the app.
fn scenario_right_click_suppresses_native_context_menu(ctx: &StartupContext) {
  let handle = headless_control(ctx);
  let size = LogicalSize::new(1440.0, 900.0);
  handle.window().window().set_size(size);
  handle
    .studio()
    .dispatch(|state, _| state.active_deck = Some(default_demo_deck()));
  assert!(!handle.is_context_menu_open());
  right_click(&handle, 330.0, 190.0);
  assert!(handle.is_context_menu_open());
}

/// Ctrl+R and Ctrl+Shift+R are swallowed: no reload, so the session token and last shortcut stay.
fn scenario_ctrl_r_and_ctrl_shift_r_do_not_reload_window(ctx: &StartupContext) {
  let handle = headless_control(ctx);
  let token_before = handle.session_token();
  tap(&handle, &f5_text());
  let shortcut_before = handle.last_shortcut();

  tap_with_modifier(&handle, Key::Control, "r");
  assert_eq!(handle.session_token(), token_before);
  assert_eq!(handle.last_shortcut(), shortcut_before);

  let window = handle.window().window();
  let control: SharedString = Key::Control.into();
  let shift: SharedString = Key::Shift.into();
  window.dispatch_event(WindowEvent::KeyPressed {
    text: control.clone(),
  });
  window.dispatch_event(WindowEvent::KeyPressed {
    text: shift.clone(),
  });
  tap(&handle, "R");
  window.dispatch_event(WindowEvent::KeyReleased { text: shift });
  window.dispatch_event(WindowEvent::KeyReleased { text: control });
  assert_eq!(handle.session_token(), token_before);
  assert_eq!(handle.last_shortcut(), shortcut_before);
}

/// F5, Ctrl+F, and Ctrl+F5 reach the app as shortcuts and never reload the window.
fn scenario_f5_and_ctrl_f_reach_app_without_reloading(ctx: &StartupContext) {
  let handle = headless_control(ctx);
  let token_before = handle.session_token();

  tap(&handle, &f5_text());
  assert_eq!(handle.last_shortcut(), "F5");
  assert_eq!(handle.session_token(), token_before);

  tap_with_modifier(&handle, Key::Control, "f");
  assert_eq!(handle.last_shortcut(), "Ctrl+F");
  assert_eq!(handle.session_token(), token_before);

  tap_with_modifier(&handle, Key::Control, &f5_text());
  assert_eq!(handle.last_shortcut(), "Ctrl+F5");
  assert_eq!(handle.session_token(), token_before);
}

/// The three headless M0 checks share one test: `startup::start` installs a process-global
/// tracing subscriber, which can be set only once per process, so they run in sequence here.
#[test]
fn headless_m0_control_checks() {
  let dir = tempfile::tempdir().unwrap();
  let ctx = start(Some(dir.path().to_string_lossy().into_owned())).unwrap();
  // The testing backend may be installed only once per process; this is the only test that uses it.
  i_slint_backend_testing::init_no_event_loop();
  scenario_right_click_suppresses_native_context_menu(&ctx);
  scenario_ctrl_r_and_ctrl_shift_r_do_not_reload_window(&ctx);
  scenario_f5_and_ctrl_f_reach_app_without_reloading(&ctx);
}
