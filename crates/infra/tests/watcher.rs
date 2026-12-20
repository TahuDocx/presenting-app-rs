#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use presenting_core::library_change::{LibraryChange, LibraryChangeKind};
use presenting_infra::json::{SELF_WRITE_TTL, mark_self_write};
use presenting_infra::watcher::watch_library_folder;

type ChangeLog = Arc<Mutex<Vec<LibraryChange>>>;
type OnChange = Box<dyn Fn(LibraryChange) + Send>;

fn make_collector() -> (ChangeLog, OnChange) {
  let changes = Arc::new(Mutex::new(Vec::new()));
  let sink = Arc::clone(&changes);
  let on_change = Box::new(move |change| {
    sink.lock().unwrap().push(change);
  });
  (changes, on_change)
}

#[test]
fn watcher_reports_external_edit_once_and_skips_self_writes() {
  let dir = tempfile::tempdir().unwrap();
  let root = dir.path();
  let grace_dir = root.join("songs").join("grace");
  fs::create_dir_all(&grace_dir).unwrap();

  let (changes, on_change) = make_collector();
  let _watcher = watch_library_folder(root, 150, on_change).expect("watcher should start");
  thread::sleep(Duration::from_millis(200));

  let self_path = grace_dir.join("song.json");
  mark_self_write(&self_path, SELF_WRITE_TTL);
  fs::write(&self_path, "{}").unwrap();
  thread::sleep(Duration::from_millis(500));
  assert!(changes.lock().unwrap().is_empty());

  fs::write(grace_dir.join("lyrics.txt"), "Amazing grace").unwrap();
  let deadline = Instant::now() + Duration::from_millis(3000);
  while changes.lock().unwrap().is_empty() && Instant::now() < deadline {
    thread::sleep(Duration::from_millis(50));
  }
  assert!(!changes.lock().unwrap().is_empty());
  thread::sleep(Duration::from_millis(400));

  let recorded = changes.lock().unwrap();
  assert_eq!(recorded.len(), 1);
  assert_eq!(recorded[0].kinds, vec![LibraryChangeKind::Songs]);
  assert_eq!(recorded[0].paths, vec!["songs/grace/lyrics.txt"]);
}

#[test]
fn watcher_missing_root_returns_none() {
  let dir = tempfile::tempdir().unwrap();
  let (_, on_change) = make_collector();
  assert!(watch_library_folder(&dir.path().join("nope"), 150, on_change).is_none());
}

#[test]
fn watcher_drop_stops_reporting() {
  let dir = tempfile::tempdir().unwrap();
  let root = dir.path();
  let (changes, on_change) = make_collector();
  let watcher = watch_library_folder(root, 100, on_change).expect("watcher should start");
  thread::sleep(Duration::from_millis(200));
  drop(watcher);

  fs::create_dir_all(root.join("songs")).unwrap();
  fs::write(root.join("songs").join("x.txt"), "hello").unwrap();
  thread::sleep(Duration::from_millis(400));
  assert!(changes.lock().unwrap().is_empty());
}
