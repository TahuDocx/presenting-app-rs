//! presenting_core::lock -- `library.lock` record, parsing and stale detection (pure, no I/O).
//! Layer: core  Rank: 0  (serde, serde_json only)
//! Invariant: a lock is stale when its heartbeat is unreadable or older than `stale_ms`, or when it
//! names this host and its pid is not running; another host's pid is never checked.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Default stale timeout in milliseconds (React `DEFAULT_LOCK_STALE_MS`).
pub const DEFAULT_LOCK_STALE_MS: i64 = 60_000;

/// Heartbeat interval in milliseconds (React `LOCK_HEARTBEAT_INTERVAL_MS`).
pub const LOCK_HEARTBEAT_INTERVAL_MS: i64 = 20_000;

/// Metadata written into `library.lock` (React `LibraryLockInfo`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryLockInfo {
  /// Process ID of the lock holder (React `LibraryLockInfo.pid`).
  pub pid: i64,
  /// Hostname of the machine holding the lock (React `LibraryLockInfo.host`).
  pub host: String,
  /// OS username holding the lock, defaulting to `"unknown"` when absent (React `LibraryLockInfo.user`).
  pub user: String,
  /// ISO-8601 timestamp when the lock was acquired (React `LibraryLockInfo.startedAt`).
  pub started_at: String,
  /// ISO-8601 timestamp of the most recent heartbeat (React `LibraryLockInfo.heartbeatAt`).
  pub heartbeat_at: String,
}

/// Lock acquisition state (React `LibraryLockStatus['state']`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LockState {
  /// Lock was acquired for read-write access.
  Acquired,
  /// Library is locked by another instance.
  Locked,
  /// A previous lock was overridden.
  Overridden,
}

/// Status returned when opening a library with lock checking (React `LibraryLockStatus`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryLockStatus {
  /// Current lock state (React `LibraryLockStatus.state`).
  pub state: LockState,
  /// Whether the library is opened read-only (React `LibraryLockStatus.readOnly`).
  pub read_only: bool,
  /// Whether an existing holder lock is considered stale (React `LibraryLockStatus.stale`).
  pub stale: bool,
  /// Existing holder metadata when present (React `LibraryLockStatus.holder`).
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub holder: Option<LibraryLockInfo>,
}

/// Parse raw JSON text from `library.lock` (React `parseLockInfo`).
#[must_use]
pub fn parse_lock_info(raw_text: &str) -> Option<LibraryLockInfo> {
  let value = serde_json::from_str::<Value>(raw_text).ok()?;
  let obj = value.as_object()?;
  let pid = obj.get("pid")?.as_i64()?;
  let host = obj.get("host")?.as_str()?.to_string();
  let started_at = obj.get("startedAt")?.as_str()?.to_string();
  let heartbeat_at = obj.get("heartbeatAt")?.as_str()?.to_string();
  let user = obj
    .get("user")
    .and_then(Value::as_str)
    .unwrap_or("unknown")
    .to_string();
  Some(LibraryLockInfo {
    pid,
    host,
    user,
    started_at,
    heartbeat_at,
  })
}

fn parse_ascii_digits(text: &str, start: usize, end: usize) -> Option<i64> {
  let slice = text.get(start..end)?;
  if !slice.bytes().all(|b| b.is_ascii_digit()) {
    return None;
  }
  slice.parse::<i64>().ok()
}

/// Parse a UTC ISO-8601 timestamp into Unix epoch milliseconds (React `Date.parse`).
#[must_use]
pub fn parse_iso_millis(text: &str) -> Option<i64> {
  let millis = match text.len() {
    24 => {
      if text.get(19..20) != Some(".") || text.get(23..24) != Some("Z") {
        return None;
      }
      parse_ascii_digits(text, 20, 23)?
    }
    20 => {
      if text.get(19..20) != Some("Z") {
        return None;
      }
      0
    }
    _ => return None,
  };
  if text.get(4..5) != Some("-")
    || text.get(7..8) != Some("-")
    || text.get(10..11) != Some("T")
    || text.get(13..14) != Some(":")
    || text.get(16..17) != Some(":")
  {
    return None;
  }
  let year = parse_ascii_digits(text, 0, 4)?;
  let month = parse_ascii_digits(text, 5, 7)?;
  let day = parse_ascii_digits(text, 8, 10)?;
  let hour = parse_ascii_digits(text, 11, 13)?;
  let minute = parse_ascii_digits(text, 14, 16)?;
  let second = parse_ascii_digits(text, 17, 19)?;
  if !(1..=12).contains(&month)
    || !(1..=31).contains(&day)
    || !(0..=23).contains(&hour)
    || !(0..=59).contains(&minute)
    || !(0..=59).contains(&second)
  {
    return None;
  }
  let y = year - i64::from(month <= 2);
  let era = y.div_euclid(400);
  let yoe = y - era * 400;
  let mp = (month + 9) % 12;
  let doy = (153 * mp + 2) / 5 + day - 1;
  let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
  let days = era * 146_097 + doe - 719_468;
  Some((days * 86_400 + hour * 3_600 + minute * 60 + second) * 1_000 + millis)
}

/// Return true if `info` is stale due to unreadable/expired heartbeat or dead same-host PID (React `isLockStale`).
#[must_use]
pub fn is_lock_stale(
  info: &LibraryLockInfo,
  now_ms: i64,
  stale_ms: i64,
  is_pid_alive: &dyn Fn(i64) -> bool,
  current_host: &str,
) -> bool {
  let Some(heartbeat_ms) = parse_iso_millis(&info.heartbeat_at) else {
    return true;
  };
  if now_ms - heartbeat_ms > stale_ms {
    return true;
  }
  info.host == current_host && !is_pid_alive(info.pid)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
  use super::*;

  const T0: &str = "2026-12-13T10:00:00.000Z";
  const T0_MS: i64 = 1_797_156_000_000;

  fn info(host: &str, heartbeat_at: &str) -> LibraryLockInfo {
    LibraryLockInfo {
      pid: 4444,
      host: host.to_string(),
      user: "bob".to_string(),
      started_at: T0.to_string(),
      heartbeat_at: heartbeat_at.to_string(),
    }
  }

  #[test]
  fn lock_parse_info_accepts_valid_and_defaults_user() {
    let full = parse_lock_info(
      r#"{"pid":1001,"host":"booth-pc","user":"operator","startedAt":"a","heartbeatAt":"b"}"#,
    );
    assert_eq!(
      full,
      Some(LibraryLockInfo {
        pid: 1001,
        host: "booth-pc".to_string(),
        user: "operator".to_string(),
        started_at: "a".to_string(),
        heartbeat_at: "b".to_string(),
      })
    );
    let no_user =
      parse_lock_info(r#"{"pid":1001,"host":"booth-pc","startedAt":"a","heartbeatAt":"b"}"#)
        .unwrap();
    assert_eq!(no_user.user, "unknown");
    let num_user = parse_lock_info(
      r#"{"pid":1001,"host":"booth-pc","user":7,"startedAt":"a","heartbeatAt":"b"}"#,
    )
    .unwrap();
    assert_eq!(num_user.user, "unknown");
  }

  #[test]
  fn lock_parse_info_rejects_bad_text() {
    for raw in [
      r#"{"pid":1.5,"host":"booth-pc","startedAt":"a","heartbeatAt":"b"}"#,
      r#"{"pid":"1","host":"booth-pc","startedAt":"a","heartbeatAt":"b"}"#,
      r#"{"pid":1,"startedAt":"a","heartbeatAt":"b"}"#,
      "{broken-lock",
      "[]",
      "null",
    ] {
      assert_eq!(parse_lock_info(raw), None, "{raw}");
    }
  }

  #[test]
  fn lock_parse_iso_millis_matches_date_parse() {
    assert_eq!(parse_iso_millis(T0), Some(T0_MS));
    assert_eq!(parse_iso_millis("1970-01-01T00:00:00.000Z"), Some(0));
    assert_eq!(
      parse_iso_millis("2024-02-29T23:59:59.999Z"),
      Some(1_709_251_199_999)
    );
    assert_eq!(
      parse_iso_millis("2000-03-01T00:00:00.000Z"),
      Some(951_868_800_000)
    );
    assert_eq!(parse_iso_millis("1969-12-31T23:59:59.000Z"), Some(-1000));
    assert_eq!(parse_iso_millis("2026-12-13T10:00:00Z"), Some(T0_MS));
    assert_eq!(parse_iso_millis("not-a-date"), None);
    assert_eq!(parse_iso_millis(""), None);
  }

  #[test]
  fn lock_is_stale_cases() {
    let local = info("booth-pc", T0);
    assert!(is_lock_stale(
      &local,
      T0_MS + 5_000,
      60_000,
      &|_| false,
      "booth-pc"
    ));
    assert!(!is_lock_stale(
      &local,
      T0_MS + 5_000,
      60_000,
      &|_| true,
      "booth-pc"
    ));
    let remote = info("other-pc", T0);
    assert!(!is_lock_stale(
      &remote,
      T0_MS + 15_000,
      60_000,
      &|_| false,
      "booth-pc"
    ));
    assert!(is_lock_stale(
      &remote,
      T0_MS + 120_000,
      60_000,
      &|_| true,
      "booth-pc"
    ));
    assert!(!is_lock_stale(
      &remote,
      T0_MS + 60_000,
      60_000,
      &|_| true,
      "booth-pc"
    ));
    assert!(is_lock_stale(
      &remote,
      T0_MS + 60_001,
      60_000,
      &|_| true,
      "booth-pc"
    ));
    let bad = info("other-pc", "not-a-date");
    assert!(is_lock_stale(&bad, T0_MS, 60_000, &|_| true, "booth-pc"));
  }

  #[test]
  fn lock_status_serializes_camel_case() {
    let bare = LibraryLockStatus {
      state: LockState::Locked,
      read_only: true,
      stale: true,
      holder: None,
    };
    assert_eq!(
      serde_json::to_string(&bare).unwrap(),
      r#"{"state":"locked","readOnly":true,"stale":true}"#
    );
    let held = LibraryLockStatus {
      state: LockState::Acquired,
      read_only: false,
      stale: false,
      holder: Some(info("booth-pc", T0)),
    };
    assert_eq!(
      serde_json::to_string(&held).unwrap(),
      r#"{"state":"acquired","readOnly":false,"stale":false,"holder":{"pid":4444,"host":"booth-pc","user":"bob","startedAt":"2026-12-13T10:00:00.000Z","heartbeatAt":"2026-12-13T10:00:00.000Z"}}"#
    );
    assert_eq!(DEFAULT_LOCK_STALE_MS, 60_000);
    assert_eq!(LOCK_HEARTBEAT_INTERVAL_MS, 20_000);
  }
}
