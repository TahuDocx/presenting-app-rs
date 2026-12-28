//! presenting_app::wiring -- joins the real backend and the Control window's `Studio`.
//! Layer: app  Rank: 4 (composition; depends on backend, presenting_ui)
//! Invariant: backend events reach the state on the UI thread only, in the order they were sent.

use std::net::Ipv4Addr;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::rc::{Rc, Weak};
use std::sync::{Arc, Mutex, PoisonError, mpsc};
use std::time::Duration;

use presenting_audio::player::FfmpegPlayer;
use presenting_core::AppResult;
use presenting_core::content::DeckItem;
use presenting_core::video::{VideoOpener, VideoRequest};
use presenting_infra::video_reader::FfmpegVideo;
use presenting_stage::renderer::StageRenderer;
use presenting_stage::video::StageClip;
use presenting_ui::bind::{SharedBackend, Studio};
use presenting_ui::state::control::default_demo_deck;
use presenting_ui::{ControlHandle, ControlWindow};
use slint::ComponentHandle;
use slint::winit_030::WinitWindowAccessor;

use crate::backend::desktop::NativeShell;
use crate::backend::{AppBackend, BackendEvent, BackendOptions};
use crate::{FocusSlot, display_windows};

/// How long the live sound fades when the operator stops, pauses or replaces it (user, 2026-12-26; React
/// stops it at once).
const LIVE_FADE_SEC: f64 = 1.0;

/// Ends the backend session when the window that owns it is gone.
struct EndSession(Arc<AppBackend>);

impl Drop for EndSession {
  fn drop(&mut self) {
    self.0.shutdown();
  }
}

/// Open the library and build the Control window on it. Loading starts with the event loop.
///
/// # Errors
/// Returns the backend's error when the library cannot be opened, or `Internal` without a window.
///
/// # Side Effects
/// Writes default settings files and takes the library lock.
pub(crate) fn connect(app_data_dir: &Path, session_token: &str) -> AppResult<ControlHandle> {
  let slot: FocusSlot = Arc::new(Mutex::new(None));
  let (sender, events) = mpsc::channel();
  let wake = Arc::clone(&slot);
  let backend = Arc::new(AppBackend::open(BackendOptions {
    app_data_dir: app_data_dir.to_path_buf(),
    bibles_dir: resource_dir("bibles"),
    remote_static_dir: resource_dir("remote"),
    remote_listen_on: Ipv4Addr::UNSPECIFIED,
    shell: Arc::new(NativeShell {
      window: Arc::clone(&slot),
    }),
    on_event: Arc::new(move |event| {
      let _ = sender.send(event);
      let window = wake.lock().unwrap_or_else(PoisonError::into_inner).clone();
      if let Some(window) = window {
        let _ = window.upgrade_in_event_loop(|window| window.invoke_backend_event());
      }
    }),
  })?);

  let shared: SharedBackend = backend.clone();
  let dir = app_data_dir.display().to_string();
  let is_mac = cfg!(target_os = "macos");
  let handle = ControlHandle::with_backend(session_token, &dir, is_mac, shared)?;
  *slot.lock().unwrap_or_else(PoisonError::into_inner) = Some(handle.window().as_weak());
  // Before the window shows, so the demo deck of `ControlState::new` never flashes up.
  let deck = startup_deck(std::env::args());
  handle
    .studio()
    .dispatch(move |state, _| state.active_deck = deck);
  // Weak: a picture that is still being read must not keep the library open.
  let reader = Arc::downgrade(&backend);
  let stage = StageRenderer::with_loader(Arc::new(move |url, source| {
    reader.upgrade()?.read_stage_picture(url, source)
  }))
  .with_videos(video_opener(&backend));
  handle.studio().set_stage(Box::new(stage));
  let [live, preview] = [LIVE_FADE_SEC, 0.0].map(|fade| {
    let library = Arc::downgrade(&backend); // weak, as above
    let find = Box::new(move |url: &str| library.upgrade()?.media_path(url));
    Box::new(FfmpegPlayer::new(find).with_fade(fade))
  });
  handle.studio().set_sound(live, preview);
  let clip = StageClip::new(video_opener(&backend));
  handle.studio().set_clip(Box::new(clip));

  let studio = Rc::clone(handle.studio());
  let session = EndSession(Arc::clone(&backend));
  let windows = display_windows::install(&handle, &backend);
  handle.window().on_backend_event(move || {
    let _owned = (&windows, &session);
    while let Ok(event) = events.try_recv() {
      apply_event(&studio, event);
    }
  });

  // Weak: a timer that never fires is freed while its thread exits, and ending the phone server
  // there hangs on Windows. The window owns the session.
  let studio = Rc::downgrade(handle.studio());
  let backend = Arc::downgrade(&backend);
  let window = handle.window().as_weak();
  slint::Timer::single_shot(Duration::ZERO, move || {
    if let (Some(studio), Some(backend)) = (studio.upgrade(), backend.upgrade()) {
      start(&studio, &backend);
    }
    let _ = slint::spawn_local(read_displays_once_open(window, studio));
  });
  Ok(handle)
}

/// Opens the library's videos through `FFmpeg`. Holds the library weakly, as the readers above.
fn video_opener(backend: &Arc<AppBackend>) -> VideoOpener {
  let library = Arc::downgrade(backend);
  Arc::new(move |asked: &VideoRequest| {
    let path = library
      .upgrade()
      .and_then(|library| library.media_path(&asked.src))
      .ok_or("The file is not a part of the library.")?;
    let video = FfmpegVideo::open(&path, asked.start_sec, asked.width, asked.is_looping)?;
    Ok(Box::new(video))
  })
}

/// The system tells the displays only to an open window, which `start` does not wait for.
async fn read_displays_once_open(window: slint::Weak<ControlWindow>, studio: Weak<Studio>) {
  let opened = match window.upgrade() {
    Some(window) => window.window().winit_window().await.is_ok(),
    None => false,
  };
  if let Some(studio) = studio.upgrade().filter(|_| opened) {
    studio.dispatch(|state, be| state.load_displays(be));
  }
}

/// The deck the Slides panel starts on: none, or the demo deck for `--e2e` / `-e2e` (React `hasE2eFlag`).
fn startup_deck(args: impl IntoIterator<Item = String>) -> Option<DeckItem> {
  let demo = args.into_iter().any(|arg| arg == "--e2e" || arg == "-e2e");
  demo.then(default_demo_deck)
}

/// Load the state and start the backend's threads.
fn start(studio: &Studio, backend: &AppBackend) {
  let offset = utc_offset_minutes();
  studio.dispatch(move |state, _| state.utc_offset_minutes = offset);
  studio.start();
  backend.start();
}

/// Hand one backend event to the state (React's `on*` bridge listeners in `ControlRoot.tsx`).
fn apply_event(studio: &Studio, event: BackendEvent) {
  studio.dispatch(move |state, be| match event {
    BackendEvent::LockChanged(status) => state.handle_library_lock_changed(status),
    BackendEvent::LibraryChanged(change) => state.handle_library_changed(be, &change),
    BackendEvent::TranscodeProgress(progress) => state.handle_media_transcode_progress(progress),
    BackendEvent::RemoteCommand(command) => state.handle_remote_command(be, &command),
    BackendEvent::RemoteStatus(status) => state.handle_remote_status(status),
    BackendEvent::WindowsChanged(patch) => state.handle_windows_state(patch),
    BackendEvent::CloseRequested => state.request_app_close_prompt(),
  });
}

/// `resources/<name>` next to the program, else the one of the source tree.
fn resource_dir(name: &str) -> PathBuf {
  let beside = std::env::current_exe()
    .ok()
    .and_then(|exe| Some(exe.parent()?.join("resources").join(name)))
    .filter(|dir| dir.is_dir());
  let source = concat!(env!("CARGO_MANIFEST_DIR"), "/../../resources");
  beside.unwrap_or_else(|| PathBuf::from(source).join(name))
}

/// Local time minus UTC, in minutes; 0 when the system does not tell.
///
/// shortcut: read once at startup; read it again when a clock change while open must count.
fn utc_offset_minutes() -> i32 {
  if cfg!(windows) {
    let key = r"HKLM\SYSTEM\CurrentControlSet\Control\TimeZoneInformation";
    let text = output_of("reg", &["query", key, "/v", "ActiveTimeBias"]);
    text.and_then(|text| parse_time_bias(&text)).unwrap_or(0)
  } else {
    let text = output_of("date", &["+%z"]);
    text.and_then(|text| parse_date_offset(&text)).unwrap_or(0)
  }
}

fn output_of(program: &str, args: &[&str]) -> Option<String> {
  let mut command = Command::new(program);
  command.args(args);
  #[cfg(windows)]
  {
    use std::os::windows::process::CommandExt;
    command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW: no console flashes up
  }
  let output = command.output().ok()?;
  String::from_utf8(output.stdout).ok()
}

/// `ActiveTimeBias    REG_DWORD    0xfffffe5c` is UTC minus local time.
fn parse_time_bias(text: &str) -> Option<i32> {
  let hex = text.split_whitespace().last()?.strip_prefix("0x")?;
  let bias = u32::from_str_radix(hex, 16).ok()?.cast_signed();
  bias.checked_neg()
}

/// `+0730` or `-0330`.
fn parse_date_offset(text: &str) -> Option<i32> {
  let value: i32 = text.trim().parse().ok()?;
  Some(value / 100 * 60 + value % 100)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
  use super::*;
  use presenting_core::workspace::WindowKind;

  #[test]
  fn wiring_reads_the_utc_offset() {
    let query = "\r\nHKEY_LOCAL_MACHINE\\SYSTEM\r\n    ActiveTimeBias    REG_DWORD    ";
    let bias = |hex: &str| parse_time_bias(&format!("{query}{hex}\r\n"));
    assert_eq!(bias("0xfffffe5c"), Some(420));
    assert_eq!(bias("0x12c"), Some(-300));
    assert_eq!(parse_time_bias("ERROR"), None);
    assert_eq!(parse_date_offset("+0730\n"), Some(450));
    assert_eq!(parse_date_offset("-0330\n"), Some(-210));
    assert!(utc_offset_minutes().abs() <= 14 * 60);
  }

  #[test]
  fn wiring_shows_the_demo_deck_only_for_e2e_runs() {
    let deck = |args: &[&str]| startup_deck(args.iter().map(ToString::to_string)).map(|d| d.id);
    let demo = Some("demo-amazing-grace".to_string());
    assert_eq!(deck(&["app.exe", "--e2e"]), demo);
    assert_eq!(deck(&["app.exe", "-e2e"]), demo);
    assert_eq!(deck(&["app.exe"]), None);
    assert_eq!(deck(&["app.exe", "--e2e-extra", "e2e", "--E2E"]), None);
  }

  #[test]
  fn wiring_opens_asks_and_ends() {
    i_slint_backend_testing::init_no_event_loop();
    let dir = tempfile::tempdir().unwrap();
    let handle = connect(dir.path(), "token").unwrap();
    let studio = Rc::clone(handle.studio());
    assert_eq!(studio.state().active_deck, None);
    let info = studio.backend().get_app_info().unwrap();
    assert_eq!(info.name, "presenting-app");
    let lock = PathBuf::from(info.library_dir).join("library.lock");
    assert!(lock.exists());

    // The testing backend has no event loop, so load by hand what the timer loads.
    studio.start();
    assert!(studio.state().has_checked_recovery);
    apply_event(&studio, BackendEvent::CloseRequested);
    assert!(handle.window().get_danger_open());

    // The Output window opens, gets the picture of the preview's renderer, and closes with the toggle.
    let toggle = || studio.dispatch(|state, be| state.toggle_output_window(be, WindowKind::Output));
    toggle();
    let output = display_windows::current().unwrap().output_window().unwrap();
    assert!(studio.state().outputs_open.output);
    assert_eq!(output.get_window_title(), "Audience Output");
    let frame = output.get_frame().size();
    assert!(
      frame.width > 0 && frame.width * 9 == frame.height * 16,
      "{frame:?}"
    );
    toggle();
    assert!(!studio.state().outputs_open.output);
    assert!(
      display_windows::current()
        .unwrap()
        .output_window()
        .is_none()
    );

    let pixels = || output.get_frame().to_rgba8_premultiplied().unwrap();
    let last = pixels();
    studio.dispatch(|state, be| {
      let logo = presenting_ui::state::output::ScreenTarget::Logo;
      state.output.toggle_screen_override(be, logo);
    });
    i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(600));
    studio.tick();
    assert!(
      pixels().as_bytes() == last.as_bytes(),
      "no frames after closing"
    );

    // Closed by the system.
    toggle();
    let output = display_windows::current().unwrap().output_window().unwrap();
    output
      .window()
      .dispatch_event(slint::platform::WindowEvent::CloseRequested);
    i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(20));
    handle.window().invoke_backend_event();
    assert!(!studio.state().outputs_open.output);
    drop(output);
    toggle(); // open while the app ends

    let backend = Rc::downgrade(&studio);
    drop(studio);
    drop(handle);
    assert!(backend.upgrade().is_none(), "the window owns the session");
    assert!(
      display_windows::current().is_none(),
      "and the Output window"
    );
  }
}
