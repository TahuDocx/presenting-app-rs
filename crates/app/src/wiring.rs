//! presenting_app::wiring -- joins the real backend and the Control window's `Studio`.
//! Layer: app  Rank: 4 (composition; depends on backend, presenting_ui)
//! Invariant: backend events reach the state on the UI thread only, in the order they were sent.

use std::net::Ipv4Addr;
use std::path::{Path, PathBuf};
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
use crate::local_time::{clock_style, utc_offset_minutes};
use crate::{FocusSlot, display_windows};

/// How long the live sound fades when the operator stops, pauses or replaces it (user, 2026-12-26; React
/// stops it at once).
const LIVE_FADE_SEC: f64 = 1.0;
/// The sound of a service video fades out as fast as its picture does by default.
const VIDEO_FADE_SEC: f64 = 0.3;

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
  let library = Arc::downgrade(&backend);
  let find = Box::new(move |url: &str| library.upgrade()?.media_path(url));
  handle.studio().set_video_sound(Box::new(
    FfmpegPlayer::for_video(find).with_fade(VIDEO_FADE_SEC),
  ));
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
  studio.dispatch(|state, _| {
    state.utc_offset_minutes = utc_offset_minutes();
    state.clock_style = clock_style();
  });
  studio.start();
  backend.start();
}

/// Hand one backend event to the state (React's `on*` bridge listeners in `ControlRoot.tsx`).
fn apply_event(studio: &Studio, event: BackendEvent) {
  studio.dispatch(move |state, be| match event {
    BackendEvent::LockChanged(status) => state.handle_library_lock_changed(status),
    BackendEvent::LibraryChanged(change) => state.handle_library_changed(be, &change),
    BackendEvent::TranscodeProgress(progress) => state.handle_media_transcode_progress(progress),
    BackendEvent::BibleImportProgress(percent) => state.handle_bible_import_progress(percent),
    BackendEvent::RemoteCommand(command) => state.handle_remote_command(be, &command),
    BackendEvent::RemoteStatus(status) => state.handle_remote_status(status),
    BackendEvent::WindowsChanged(patch) => state.handle_windows_state(patch),
    BackendEvent::CloseRequested => state.request_app_close_prompt(),
  });
}

/// The installed `resources/<name>`, else the one of the source tree.
fn resource_dir(name: &str) -> PathBuf {
  let exe = std::env::current_exe().unwrap_or_default();
  installed_resource_dir(&exe, name).unwrap_or_else(|| source_resources().join(name))
}

/// `resources/<name>` next to the program, or in the `Resources` folder of a macOS bundle.
fn installed_resource_dir(exe: &Path, name: &str) -> Option<PathBuf> {
  let folder = exe.parent()?;
  let beside = Some(folder.join("resources"));
  let bundled = folder
    .parent()
    .map(|contents| contents.join("Resources/resources"));
  let mut places = [beside, bundled].into_iter().flatten();
  places.find_map(|place| Some(place.join(name)).filter(|dir| dir.is_dir()))
}

/// The source tree's `resources`. A release build does not know where it was built.
fn source_resources() -> PathBuf {
  #[cfg(debug_assertions)]
  let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../resources");
  #[cfg(not(debug_assertions))]
  let root = "resources";
  PathBuf::from(root)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
  use super::*;
  use presenting_core::screens::SECOND_SCREEN_ID;
  use presenting_core::settings::{ScreenBackground, ScreenSettings};
  use presenting_core::workspace::WindowKind;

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
  fn wiring_finds_installed_resources() {
    let dir = tempfile::tempdir().unwrap();
    let make = |path: &str| {
      let made = dir.path().join(path);
      std::fs::create_dir_all(&made).unwrap();
      made
    };
    let beside = make("app/resources/bibles");
    let exe = dir.path().join("app/presenting-app");
    assert_eq!(installed_resource_dir(&exe, "bibles"), Some(beside));
    assert_eq!(installed_resource_dir(&exe, "remote"), None);

    let bundled = make("X.app/Contents/Resources/resources/remote");
    let exe = make("X.app/Contents/MacOS").join("presenting-app");
    assert_eq!(installed_resource_dir(&exe, "remote"), Some(bundled));
    assert_eq!(installed_resource_dir(Path::new(""), "remote"), None);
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
    let library = PathBuf::from(info.library_dir);
    let layout_file = library.join("confidencelayouts").join("default.json");
    let lock = library.join("library.lock");
    assert!(lock.exists());

    // The testing backend has no event loop, so load by hand what the timer loads.
    studio.start();
    assert!(studio.state().has_checked_recovery);
    apply_event(&studio, BackendEvent::CloseRequested);
    assert!(handle.window().get_danger_open());

    // The Output window opens, gets the picture of the preview's renderer, and closes with the toggle.
    let toggle = || studio.dispatch(|state, be| state.toggle_output_window(be, WindowKind::Output));
    toggle();
    let window_of = |kind| display_windows::current().unwrap().window(kind);
    let output = window_of(WindowKind::Output).unwrap();
    assert!(studio.state().outputs_open.output);
    assert_eq!(output.get_window_title(), "Audience Output");
    let frame = output.get_frame().size();
    assert!(
      frame.width > 0 && frame.width * 9 == frame.height * 16,
      "{frame:?}"
    );
    toggle();
    assert!(!studio.state().outputs_open.output);
    assert!(window_of(WindowKind::Output).is_none());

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
    let output = window_of(WindowKind::Output).unwrap();
    output
      .window()
      .dispatch_event(slint::platform::WindowEvent::CloseRequested);
    i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(20));
    handle.window().invoke_backend_event();
    assert!(!studio.state().outputs_open.output);
    drop(output);
    toggle(); // open while the app ends

    // Two outputs (M12): the same slide with different templates. The second one opens beside the main one as
    // soon as the settings switch it on.
    studio.dispatch(|state, be| {
      state.output.set_output(be, |next| {
        next.show_state = presenting_core::types::ShowState::Program;
        next.idle_output = Some(None);
        next.content.lines = vec!["Amazing grace".to_string()];
      });
      let screen = ScreenSettings {
        template_id: Some("lower-third".to_string()),
        background: Some(ScreenBackground::Green),
        ..ScreenSettings::new(SECOND_SCREEN_ID, "Livestream")
      };
      let patch = serde_json::json!({ "screens": [screen] });
      assert!(state.apply_settings_update(be, &patch, &serde_json::json!({})));
    });
    let second = window_of(WindowKind::Second).unwrap();
    assert!(studio.state().outputs_open.second);
    assert_eq!(second.get_window_title(), "Audience Output 2");
    // Rows of a window with white text, as shares of its height, and the color of its corner.
    let look = |window: &presenting_ui::DisplayWindow| {
      let pixels = window.get_frame().to_rgba8_premultiplied().unwrap();
      let width = pixels.width() as usize * 4;
      let rows = pixels.as_bytes().chunks(width);
      let count = rows.len() as f32;
      let is_white = |row: &[u8]| row.chunks(4).any(|pixel| pixel[..3] == [255; 3]);
      let rows = rows.enumerate().filter(|(_, row)| is_white(row));
      let places: Vec<f32> = rows.map(|(at, _)| at as f32 / count).collect();
      let corner = pixels.as_bytes()[..3].to_vec();
      (places.first().copied(), places.last().copied(), corner)
    };
    let wait = || {
      std::thread::sleep(Duration::from_millis(450)); // the fade of the slide
      studio.dispatch(|_, _| {});
      studio.dispatch(|_, _| {});
    };
    wait();
    let main = window_of(WindowKind::Output).unwrap();
    let (top, bottom, corner) = look(&main);
    assert!(
      top.unwrap() > 0.4 && bottom.unwrap() < 0.6,
      "{top:?} {bottom:?}"
    );
    assert_eq!(corner, [0, 0, 0]);
    let (top, bottom, corner) = look(&second);
    assert!(
      top.unwrap() > 0.72 && bottom.unwrap() < 0.95,
      "{top:?} {bottom:?}"
    );
    assert_eq!(corner, [0, 255, 0]);

    // The next slide goes to both.
    let before = [&main, &second].map(|window| window.get_frame().to_rgba8_premultiplied());
    studio.dispatch(|state, be| {
      state.output.set_output(be, |next| {
        next.content.lines = vec!["How sweet".to_string()]
      });
    });
    wait();
    for (window, before) in [&main, &second].into_iter().zip(before) {
      let now = window.get_frame().to_rgba8_premultiplied().unwrap();
      assert!(now.as_bytes() != before.unwrap().as_bytes());
    }
    // Closed by the system, while the main output stays open; then switched off for the rest.
    second
      .window()
      .dispatch_event(slint::platform::WindowEvent::CloseRequested);
    i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(20));
    handle.window().invoke_backend_event();
    assert!(!studio.state().outputs_open.second && studio.state().outputs_open.output);
    drop((main, second));
    studio.dispatch(|state, be| {
      let patch = serde_json::json!({ "screens": [] });
      state.apply_settings_update(be, &patch, &serde_json::json!({}));
    });
    assert_eq!(studio.state().output.output_state.screen_overrides, None);

    // The Stage window beside it: its own picture, which follows the state and the clock.
    let toggle_stage =
      || studio.dispatch(|state, be| state.toggle_output_window(be, WindowKind::Stage));
    studio.set_clock(|| 1_700_000_000_000);
    toggle_stage();
    let stage = window_of(WindowKind::Stage).unwrap();
    assert!(studio.state().outputs_open.stage && studio.state().outputs_open.output);
    assert_eq!(stage.get_window_title(), "Stage Display");
    let picture = || {
      let pixels = stage.get_frame().to_rgba8_premultiplied();
      pixels.map(|pixels| pixels.as_bytes().to_vec())
    };
    let first = picture().expect("the first picture");
    let output_picture = window_of(WindowKind::Output).unwrap().get_frame();
    let output_picture = output_picture.to_rgba8_premultiplied().unwrap();
    assert!(
      output_picture.as_bytes() != first,
      "not the picture of Output"
    );
    studio.tick();
    assert!(picture().unwrap() == first, "the same second");
    studio.set_clock(|| 1_700_000_001_000);
    studio.tick();
    let second = picture().unwrap();
    assert!(second != first, "the clock shows another second");
    studio.dispatch(|state, be| {
      state.output.set_output(be, |next| {
        next.next_item_title = Some("Offering".to_string());
      });
    });
    let third = picture().unwrap();
    assert!(third != second, "the next item");
    // Closed by the system, while Output stays open.
    stage
      .window()
      .dispatch_event(slint::platform::WindowEvent::CloseRequested);
    i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(20));
    handle.window().invoke_backend_event();
    assert!(!studio.state().outputs_open.stage && studio.state().outputs_open.output);
    assert!(window_of(WindowKind::Stage).is_none());
    studio.set_clock(|| 1_700_000_002_000);
    studio.tick();
    assert!(picture().unwrap() == third, "no pictures after closing");
    toggle_stage(); // open while the app ends

    // The Confidence window beside both, with the layout file of the library.
    let toggle_confidence =
      || studio.dispatch(|state, be| state.toggle_output_window(be, WindowKind::Confidence));
    assert!(!layout_file.exists());
    toggle_confidence();
    let open = studio.state().outputs_open;
    assert!(open.output && open.stage && open.confidence);
    let corner = || {
      let window = window_of(WindowKind::Confidence).unwrap();
      assert_eq!(window.get_window_title(), "Confidence Display");
      let pixels = window.get_frame().to_rgba8_premultiplied().unwrap();
      pixels.as_bytes()[..3].to_vec()
    };
    assert_eq!(corner(), [0, 0, 0]);
    let layout = std::fs::read_to_string(&layout_file).expect("written at the first opening");
    toggle_confidence();
    assert!(!studio.state().outputs_open.confidence);
    assert!(layout.contains("#000000"));
    std::fs::write(&layout_file, layout.replace("#000000", "#102030")).unwrap();
    toggle_confidence();
    assert_eq!(corner(), [0x10, 0x20, 0x30], "read again when it opens");

    // Alt+F4 on Control asks like the close button; without an answer Slint hides Control, and the open
    // Output window keeps the app running without it.
    handle.window().show().unwrap();
    studio.dispatch(|state, _| state.cancel_danger_confirm());
    assert!(!handle.window().get_danger_open());
    let control = handle.window().window();
    control.dispatch_event(slint::platform::WindowEvent::CloseRequested);
    handle.window().invoke_backend_event();
    assert!(control.is_visible() && handle.window().get_danger_open());
    let question = handle.window().get_danger_description();
    assert!(question.contains("Audience Output"), "{question}");
    handle.window().hide().unwrap();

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
