//! Card 175 tests: FakeBackend scripting, call log, unwired default, `&dyn Backend`.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use presenting_core::error::AppErrorCode;
use presenting_core::ports::Backend;
use presenting_core::ports::songs::SongsPort;
use serde_json::json;
use support::FakeBackend;

fn via(be: &dyn Backend) -> usize {
  be.list_songs().unwrap().songs.len()
}

#[test]
fn fake_backend_scripted_replies() {
  let fake = FakeBackend::new();
  fake.ok("listSongs", json!({"songs": [], "corruptCount": 0}));
  assert_eq!(via(&fake), 0);
  assert_eq!(fake.list_songs().unwrap().songs.len(), 0);
  assert_eq!(fake.call_names(), vec!["listSongs", "listSongs"]);
  fake.ok("deleteSong", json!(null));
  assert!(fake.delete_song("grace").is_ok());
  fake.fail("setSongCollections", "IO_ERROR", "Disk full");
  assert!(
    fake
      .set_song_collections("grace", &["A".to_string()])
      .is_err()
  );
  assert_eq!(
    fake.calls_to("setSongCollections"),
    vec![json!(["grace", ["A"]])]
  );
  let err = fake.set_song_collections("grace", &[]).unwrap_err();
  assert_eq!(err.code, AppErrorCode::IoError);
  assert_eq!(err.message, "Disk full");
  let err = fake.read_song("x").unwrap_err();
  assert_eq!(err.code, AppErrorCode::Internal);
  assert_eq!(err.message, "Port not wired: readSong");
  assert_eq!(fake.calls_to("readSong"), vec![json!(["x"])]);
  assert_eq!(
    fake.set_song_arrangement("a", None).unwrap_err().message,
    "Port not wired: setSongArrangement"
  );
  assert_eq!(
    fake.calls_to("setSongArrangement"),
    vec![json!(["a", null])]
  );
}

#[test]
fn fake_backend_is_shareable_between_threads() {
  fn shareable<T: Send + Sync>(value: T) -> T {
    value
  }
  let fake = shareable(FakeBackend::new());
  assert!(fake.calls().is_empty());
}
