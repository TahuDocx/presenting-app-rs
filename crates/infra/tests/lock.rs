//! Integration tests for `presenting_infra::lock` (`library.lock` disk I/O).
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;

use presenting_core::lock::{LibraryLockInfo, LockState};
use presenting_infra::lock::*;

const T0: i64 = 1_797_156_000_000;
const T0_ISO: &str = "2026-12-13T10:00:00.000Z";
const T0_PLUS_20S_ISO: &str = "2026-12-13T10:00:20.000Z";

fn alive(_pid: i64) -> bool {
  true
}

fn make_opts<'a>(
  pid: i64,
  host: &'a str,
  user: &'a str,
  now_ms: i64,
  force_override: bool,
) -> LockOptions<'a> {
  LockOptions {
    pid,
    host,
    user,
    now_ms,
    stale_ms: 60_000,
    force_override,
    is_pid_alive: &alive,
  }
}

#[test]
fn lock_io_acquire_refresh_release_owner_only() {
  let dir = tempfile::tempdir().unwrap();
  let lock_path = dir.path().join("library.lock");

  let acquired = acquire_library_lock(
    &lock_path,
    &make_opts(1001, "booth-pc", "operator", T0, false),
  )
  .unwrap();

  assert_eq!(acquired.state, LockState::Acquired);
  assert!(!acquired.read_only);
  assert!(!acquired.stale);
  assert_eq!(
    acquired.holder,
    Some(LibraryLockInfo {
      pid: 1001,
      host: "booth-pc".to_string(),
      user: "operator".to_string(),
      started_at: T0_ISO.to_string(),
      heartbeat_at: T0_ISO.to_string(),
    })
  );

  let refreshed = refresh_library_lock(&lock_path, 1001, "booth-pc", T0 + 20_000);
  assert!(refreshed);

  let disk: LibraryLockInfo =
    serde_json::from_str(&fs::read_to_string(&lock_path).unwrap()).unwrap();
  assert_eq!(disk.heartbeat_at, T0_PLUS_20S_ISO);

  release_library_lock(&lock_path, 9999, "other-pc");
  assert!(lock_path.exists());

  release_library_lock(&lock_path, 1001, "booth-pc");
  assert!(!lock_path.exists());

  acquire_library_lock(
    &lock_path,
    &make_opts(1001, "booth-pc", "operator", T0, false),
  )
  .unwrap();
  release_library_lock(&lock_path, 9999, "other-pc");
  assert!(lock_path.exists());
  release_library_lock(&lock_path, 1001, "booth-pc");
  assert!(!lock_path.exists());
}

#[test]
fn lock_io_locked_read_only_then_stale() {
  let dir = tempfile::tempdir().unwrap();
  let lock_path = dir.path().join("library.lock");

  acquire_library_lock(&lock_path, &make_opts(2002, "other-pc", "alice", T0, false)).unwrap();

  let active = acquire_library_lock(
    &lock_path,
    &make_opts(3003, "booth-pc", "bob", T0 + 15_000, false),
  )
  .unwrap();
  assert_eq!(active.state, LockState::Locked);
  assert!(active.read_only);
  assert!(!active.stale);
  assert_eq!(
    active.holder.as_ref().map(|h| h.host.as_str()),
    Some("other-pc")
  );

  let expired = acquire_library_lock(
    &lock_path,
    &make_opts(3003, "booth-pc", "bob", T0 + 120_000, false),
  )
  .unwrap();
  assert_eq!(expired.state, LockState::Locked);
  assert!(expired.read_only);
  assert!(expired.stale);
}

#[test]
fn lock_io_corrupt_file_inspect_then_override() {
  let dir = tempfile::tempdir().unwrap();
  let lock_path = dir.path().join("library.lock");

  fs::write(&lock_path, "{broken-lock").unwrap();

  let inspected = inspect_library_lock(
    &lock_path,
    &make_opts(5005, "booth-pc", "operator", T0, false),
  )
  .unwrap();
  assert_eq!(inspected.state, LockState::Locked);
  assert!(inspected.read_only);
  assert!(inspected.stale);
  assert_eq!(inspected.holder, None);

  let overridden = acquire_library_lock(
    &lock_path,
    &make_opts(5005, "booth-pc", "operator", T0 + 5_000, true),
  )
  .unwrap();
  assert_eq!(overridden.state, LockState::Overridden);
  assert!(!overridden.read_only);
  assert_eq!(overridden.holder.as_ref().map(|h| h.pid), Some(5005));

  let disk: LibraryLockInfo =
    serde_json::from_str(&fs::read_to_string(&lock_path).unwrap()).unwrap();
  assert_eq!(disk.pid, 5005);
}

#[test]
fn lock_io_missing_file_and_own_lock() {
  let dir = tempfile::tempdir().unwrap();
  let lock_path = dir.path().join("library.lock");

  let missing =
    inspect_library_lock(&lock_path, &make_opts(7, "h", "operator", T0, false)).unwrap();
  assert_eq!(missing.state, LockState::Acquired);
  assert!(!missing.read_only);
  assert!(!missing.stale);
  assert_eq!(missing.holder, None);

  acquire_library_lock(&lock_path, &make_opts(7, "h", "operator", T0, false)).unwrap();
  let own = inspect_library_lock(&lock_path, &make_opts(7, "h", "operator", T0, false)).unwrap();
  assert_eq!(own.state, LockState::Acquired);
  assert_eq!(own.holder.as_ref().map(|h| h.pid), Some(7));

  let missing_refresh_path = dir.path().join("does-not-exist.lock");
  assert!(!refresh_library_lock(&missing_refresh_path, 7, "h", T0));
}

#[test]
fn lock_io_file_is_pretty_json() {
  let dir = tempfile::tempdir().unwrap();
  let lock_path = dir.path().join("library.lock");

  acquire_library_lock(
    &lock_path,
    &make_opts(1001, "booth-pc", "operator", T0, false),
  )
  .unwrap();

  let raw = fs::read_to_string(&lock_path).unwrap();
  assert_eq!(
    raw,
    "{\n  \"pid\": 1001,\n  \"host\": \"booth-pc\",\n  \"user\": \"operator\",\n  \"startedAt\": \"2026-12-13T10:00:00.000Z\",\n  \"heartbeatAt\": \"2026-12-13T10:00:00.000Z\"\n}\n"
  );
}
