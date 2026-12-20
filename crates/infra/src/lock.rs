//! presenting_infra::lock -- library.lock file I/O (acquire, inspect, refresh, release).
//! Layer: infra  Rank: 1  (depends on core::lock, infra::error, infra::json, infra::logging)
//! Invariant: release never removes another owner's lock.

use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::Path;
use std::time::Duration;

use presenting_core::lock::{
  LibraryLockInfo, LibraryLockStatus, LockState, is_lock_stale, parse_lock_info,
};

use crate::error::{AppResult, from_io, from_json};
use crate::json::write_json_atomic;
use crate::logging::format_iso_timestamp;

/// Who asks and when; React's `AcquireLockOptions` / `InspectLockOptions` with every default filled.
pub struct LockOptions<'a> {
  /// Process ID of the requesting instance.
  pub pid: i64,
  /// Hostname of the requesting machine.
  pub host: &'a str,
  /// OS username of the requesting operator.
  pub user: &'a str,
  /// Current Unix epoch time in milliseconds.
  pub now_ms: i64,
  /// Milliseconds after which a heartbeat is considered stale.
  pub stale_ms: i64,
  /// Whether to forcibly override an existing or corrupt lock on acquire.
  pub force_override: bool,
  /// Callback returning whether a given same-host PID is currently alive.
  pub is_pid_alive: &'a dyn Fn(i64) -> bool,
}

fn first_non_empty_env(keys: &[&str]) -> String {
  for key in keys {
    if let Ok(value) = std::env::var(key)
      && !value.is_empty()
    {
      return value;
    }
  }
  "unknown".to_string()
}

/// Inspect an existing `library.lock` without modifying disk (React `inspectLibraryLock`).
///
/// # Errors
/// Returns `IoError` when reading `lock_path` fails with an error other than `NotFound`.
pub fn inspect_library_lock(
  lock_path: &Path,
  opts: &LockOptions<'_>,
) -> AppResult<LibraryLockStatus> {
  let raw = match fs::read_to_string(lock_path) {
    Ok(text) => text,
    Err(err) if err.kind() == ErrorKind::NotFound => {
      return Ok(LibraryLockStatus {
        state: LockState::Acquired,
        read_only: false,
        stale: false,
        holder: None,
      });
    }
    Err(err) => {
      return Err(from_io(
        &err,
        format!("Failed to read library lock: {}", lock_path.display()),
      ));
    }
  };

  let Some(holder) = parse_lock_info(&raw) else {
    return Ok(LibraryLockStatus {
      state: LockState::Locked,
      read_only: true,
      stale: true,
      holder: None,
    });
  };

  if holder.pid == opts.pid && holder.host == opts.host {
    return Ok(LibraryLockStatus {
      state: LockState::Acquired,
      read_only: false,
      stale: false,
      holder: Some(holder),
    });
  }

  let stale = is_lock_stale(
    &holder,
    opts.now_ms,
    opts.stale_ms,
    opts.is_pid_alive,
    opts.host,
  );
  Ok(LibraryLockStatus {
    state: LockState::Locked,
    read_only: true,
    stale,
    holder: Some(holder),
  })
}

/// Attempt to acquire advisory ownership of `lock_path` (React `acquireLibraryLock`).
///
/// # Errors
/// Returns `IoError` when creating parent directories, creating `lock_path`, or writing it fails.
pub fn acquire_library_lock(
  lock_path: &Path,
  opts: &LockOptions<'_>,
) -> AppResult<LibraryLockStatus> {
  let now_iso = format_iso_timestamp(opts.now_ms);
  let next_info = LibraryLockInfo {
    pid: opts.pid,
    host: opts.host.to_string(),
    user: opts.user.to_string(),
    started_at: now_iso.clone(),
    heartbeat_at: now_iso.clone(),
  };

  if let Some(parent) = lock_path.parent()
    && !parent.as_os_str().is_empty()
  {
    fs::create_dir_all(parent).map_err(|err| {
      from_io(
        &err,
        format!("Failed to acquire library lock: {}", lock_path.display()),
      )
    })?;
  }

  // Fast path: exclusive create succeeds only when no lockfile exists.
  match OpenOptions::new()
    .write(true)
    .create_new(true)
    .open(lock_path)
  {
    Ok(mut file) => {
      let mut body = serde_json::to_string_pretty(&next_info).map_err(|err| {
        from_json(
          &err,
          format!("Failed to serialize library lock: {}", lock_path.display()),
        )
      })?;
      body.push('\n');
      file.write_all(body.as_bytes()).map_err(|err| {
        from_io(
          &err,
          format!("Failed to acquire library lock: {}", lock_path.display()),
        )
      })?;
      return Ok(LibraryLockStatus {
        state: LockState::Acquired,
        read_only: false,
        stale: false,
        holder: Some(next_info),
      });
    }
    Err(err) if err.kind() == ErrorKind::AlreadyExists => {}
    Err(err) => {
      return Err(from_io(
        &err,
        format!("Failed to acquire library lock: {}", lock_path.display()),
      ));
    }
  }

  let existing = match fs::read_to_string(lock_path) {
    Ok(raw) => parse_lock_info(&raw),
    Err(err) if err.kind() == ErrorKind::NotFound => {
      write_json_atomic(lock_path, &next_info, Duration::ZERO)?;
      return Ok(LibraryLockStatus {
        state: LockState::Acquired,
        read_only: false,
        stale: false,
        holder: Some(next_info),
      });
    }
    Err(_) => None,
  };

  if let Some(ref existing_info) = existing
    && existing_info.pid == opts.pid
    && existing_info.host == opts.host
  {
    let refreshed = LibraryLockInfo {
      heartbeat_at: now_iso,
      ..existing_info.clone()
    };
    write_json_atomic(lock_path, &refreshed, Duration::ZERO)?;
    return Ok(LibraryLockStatus {
      state: LockState::Acquired,
      read_only: false,
      stale: false,
      holder: Some(refreshed),
    });
  }

  let was_stale = match existing.as_ref() {
    Some(info) => is_lock_stale(
      info,
      opts.now_ms,
      opts.stale_ms,
      opts.is_pid_alive,
      opts.host,
    ),
    None => true,
  };

  if opts.force_override {
    write_json_atomic(lock_path, &next_info, Duration::ZERO)?;
    return Ok(LibraryLockStatus {
      state: LockState::Overridden,
      read_only: false,
      stale: was_stale,
      holder: Some(next_info),
    });
  }

  Ok(LibraryLockStatus {
    state: LockState::Locked,
    read_only: true,
    stale: was_stale,
    holder: existing,
  })
}

/// Update `heartbeatAt` on `lock_path` only if `(owner_pid, owner_host)` still owns the lock (React `refreshLibraryLock`).
#[must_use]
pub fn refresh_library_lock(
  lock_path: &Path,
  owner_pid: i64,
  owner_host: &str,
  now_ms: i64,
) -> bool {
  let Ok(raw) = fs::read_to_string(lock_path) else {
    return false;
  };
  let Some(existing) = parse_lock_info(&raw) else {
    return false;
  };
  if existing.pid != owner_pid || existing.host != owner_host {
    return false;
  }
  let refreshed = LibraryLockInfo {
    heartbeat_at: format_iso_timestamp(now_ms),
    ..existing
  };
  write_json_atomic(lock_path, &refreshed, Duration::ZERO).is_ok()
}

/// Release `lock_path` only when owned by `(owner_pid, owner_host)` (React `releaseLibraryLock` / `releaseLibraryLockSync`).
pub fn release_library_lock(lock_path: &Path, owner_pid: i64, owner_host: &str) {
  let Ok(raw) = fs::read_to_string(lock_path) else {
    return;
  };
  let Some(existing) = parse_lock_info(&raw) else {
    return;
  };
  if existing.pid != owner_pid || existing.host != owner_host {
    return;
  }
  let _ = fs::remove_file(lock_path);
}

/// `os.hostname()`: env `COMPUTERNAME`, else `HOSTNAME`, else `"unknown"`.
#[must_use]
pub fn current_host() -> String {
  first_non_empty_env(&["COMPUTERNAME", "HOSTNAME"])
}

/// `getDefaultUserName()`: env `USERNAME`, else `USER`, else `"unknown"` (empty counts as unset).
#[must_use]
pub fn current_user() -> String {
  first_non_empty_env(&["USERNAME", "USER"])
}
