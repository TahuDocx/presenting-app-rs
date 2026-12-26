//! `AppBackend` search, lock override, folder choice and relocation.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::time::{Duration, Instant};

use presenting_app::backend::BackendEvent;
use presenting_core::library_types::CreateSongInput;
use presenting_core::lock::LockState;
use presenting_core::ports::library::LibraryPort;
use presenting_core::ports::settings::SettingsPort;
use presenting_core::ports::songs::SongsPort;
use support::{Fixture, write_foreign_lock};

fn grace() -> CreateSongInput {
  CreateSongInput {
    title: Some("Amazing Grace".to_string()),
    lyrics_text: Some("[Verse 1]\nhow sweet the sound".to_string()),
    ..CreateSongInput::default()
  }
}

#[test]
fn applibrary_search_fonts_and_folder_dialog() {
  let fx = Fixture::new();
  let be = &*fx.backend;
  be.create_song(&grace()).unwrap();
  be.rebuild_search_index().unwrap();
  assert_eq!(be.search_library("sweet", None).unwrap().hits.len(), 1);
  assert!(!be.list_fonts().unwrap().bundled.is_empty());

  assert_eq!(be.pick_folder(None, Some("  ")).unwrap(), None);
  *fx.shell.answer.lock().unwrap() = Some("D:/lib".into());
  let picked = be.pick_folder(Some(" Library "), Some("D:/")).unwrap();
  assert_eq!(picked.as_deref(), Some("D:/lib"));
  assert_eq!(
    fx.take_calls(),
    [
      "pick_folder Select Folder None",
      "pick_folder Library Some(\"D:/\")"
    ]
  );
}

#[test]
fn applibrary_override_takes_the_lock() {
  let fx = Fixture::locked();
  let be = &*fx.backend;
  assert_eq!(
    be.get_library_lock_status().unwrap().state,
    LockState::Locked
  );
  let status = be.override_library_lock().unwrap();
  assert_eq!(status.state, LockState::Overridden);
  assert_eq!(fx.take_events(), [BackendEvent::LockChanged(status)]);
  be.create_song(&grace()).unwrap();
}

#[test]
fn applibrary_relocate_moves_lock_and_watcher() {
  let fx = Fixture::new();
  let be = &*fx.backend;
  let target = tempfile::tempdir().unwrap();
  let folder = target.path().display().to_string();
  std::fs::write(
    target.path().join("settings.library.json"),
    r##"{"schemaVersion":1,"accent":"#445566"}"##,
  )
  .unwrap();

  let moved = be.relocate_library_folder(Some(&folder)).unwrap();
  assert_eq!(moved.machine.library_folder.as_deref(), Some(&*folder));
  assert_eq!(moved.library.accent, "#445566");
  assert_eq!(moved.library_dir, folder);
  assert!(!moved.lock_status.read_only);
  assert!(!fx.dir.path().join("library.lock").exists());
  assert!(target.path().join("library.lock").is_file());
  assert_eq!(be.get_settings().unwrap().library.accent, "#445566");
  assert_eq!(
    fx.take_events(),
    [BackendEvent::LockChanged(moved.lock_status)]
  );

  let song = target.path().join("songs").join("typed");
  std::fs::create_dir_all(&song).unwrap();
  std::fs::write(song.join("lyrics.txt"), "hello").unwrap();
  let deadline = Instant::now() + Duration::from_secs(10);
  while !fx
    .events
    .lock()
    .unwrap()
    .iter()
    .any(|event| matches!(event, BackendEvent::LibraryChanged(_)))
  {
    assert!(Instant::now() < deadline, "no change event");
    std::thread::sleep(Duration::from_millis(20));
  }
}

#[test]
fn applibrary_relocate_into_a_locked_folder_is_read_only() {
  let fx = Fixture::new();
  let be = &*fx.backend;
  let target = tempfile::tempdir().unwrap();
  write_foreign_lock(target.path());
  let folder = target.path().display().to_string();
  let moved = be.relocate_library_folder(Some(&folder)).unwrap();
  assert!(moved.lock_status.read_only);
  assert!(!target.path().join("settings.library.json").exists());
  let back = be.relocate_library_folder(None).unwrap();
  assert!(!back.lock_status.read_only);
  assert!(target.path().join("library.lock").is_file());
  assert!(fx.dir.path().join("library.lock").is_file());
}
