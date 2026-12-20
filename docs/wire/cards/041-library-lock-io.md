# Card 041: library.lock acquire, inspect, refresh and release on disk (infra)
Milestone: M11 (library lock: read-only open when another instance holds it)
Tier: small
Size: large
Crate: presenting-infra
Filter: lock_io_
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\infra\src\lock.rs (new)
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\infra\src\lib.rs
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\infra\tests\lock.rs (new)

## Goal
`acquire_library_lock`, `inspect_library_lock`, `refresh_library_lock` and `release_library_lock`
read and write `library.lock` exactly like React's `lock.ts`, on top of card 040's
`presenting_core::lock` (types, `parse_lock_info`, `parse_iso_millis`, `is_lock_stale`).

## Read (React, read only, only these lines)
- C:\Users\yahuariel\Documents\Code\presenting-app\src\main\infra\lock.ts lines 16-32 (options),
  82-102 (`writeLockAtomic`), 124-312 (inspect, acquire, refresh, release, releaseSync)
- C:\Users\yahuariel\Documents\Code\presenting-app\tests\main\infra\lock.test.ts lines 33-155
- C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\core\src\lock.rs (card 040's API)
- C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\infra\src\json.rs lines 125-160
  (`write_json_atomic`) and crates\infra\src\logging.rs lines 35-60 (`format_iso_timestamp`)

## Rust shape (copy signatures exactly)
Banner `//! presenting_infra::lock -- library.lock file I/O (acquire, inspect, refresh, release).`
plus Layer/Rank (infra, 1) and Invariant (release never removes another owner's lock) lines.

    use presenting_core::lock::{LibraryLockInfo, LibraryLockStatus, LockState};

    /// Who asks and when; React's `AcquireLockOptions` / `InspectLockOptions` with every default filled.
    pub struct LockOptions<'a> {
      pub pid: i64,
      pub host: &'a str,
      pub user: &'a str,
      pub now_ms: i64,
      pub stale_ms: i64,
      pub force_override: bool,
      pub is_pid_alive: &'a dyn Fn(i64) -> bool,
    }

    pub fn inspect_library_lock(lock_path: &Path, opts: &LockOptions<'_>) -> AppResult<LibraryLockStatus>
    pub fn acquire_library_lock(lock_path: &Path, opts: &LockOptions<'_>) -> AppResult<LibraryLockStatus>
    #[must_use]
    pub fn refresh_library_lock(lock_path: &Path, owner_pid: i64, owner_host: &str, now_ms: i64) -> bool
    pub fn release_library_lock(lock_path: &Path, owner_pid: i64, owner_host: &str)
    /// `os.hostname()`: env `COMPUTERNAME`, else `HOSTNAME`, else `"unknown"`.
    #[must_use]
    pub fn current_host() -> String
    /// `getDefaultUserName()`: env `USERNAME`, else `USER`, else `"unknown"` (empty counts as unset).
    #[must_use]
    pub fn current_user() -> String

## Tests
Write first, in `crates\infra\tests\lock.rs` (integration test, `use presenting_infra::lock::*;`,
`tempfile::tempdir()` like React's `mkdtemp`, `lock_path = dir.join("library.lock")`), with
`#![allow(clippy::unwrap_used, clippy::expect_used)]` as the file's first line after the banner.
Times: `T0 = 1_797_156_000_000` ms is `"2026-12-13T10:00:00.000Z"`; build `LockOptions` with
`stale_ms: 60_000`, `force_override: false`, `is_pid_alive: &|_| true` unless a step says other.
- `lock_io_acquire_refresh_release_owner_only` (React lines 33-74): acquire pid 1001 host
  `booth-pc` user `operator` at T0 -> state `Acquired`, read_only false, stale false, holder
  `{1001, booth-pc, operator, startedAt/heartbeatAt "2026-12-13T10:00:00.000Z"}`;
  `refresh_library_lock(path, 1001, "booth-pc", T0 + 20_000)` == true and the file's
  `heartbeatAt` == `"2026-12-13T10:00:20.000Z"`; release(9999, `other-pc`) leaves the file;
  release(1001, `booth-pc`) removes it; acquire again (pid 1001, booth-pc), release(9999,
  `other-pc`) keeps it, release(1001, `booth-pc`) removes it.
- `lock_io_locked_read_only_then_stale` (React lines 76-112): acquire pid 2002 host `other-pc`
  user `alice` at T0; acquire pid 3003 `booth-pc` `bob` at T0 + 15_000 -> `Locked`, read_only
  true, stale false, holder host `other-pc`; same at T0 + 120_000 -> `Locked`, read_only true,
  stale true.
- `lock_io_corrupt_file_inspect_then_override` (React lines 130-155): write `{broken-lock` to the
  file; inspect pid 5005 `booth-pc` at T0 -> `Locked`, read_only true, stale true, holder `None`;
  acquire pid 5005 `booth-pc` `operator` at T0 + 5_000 with `force_override: true` ->
  `Overridden`, read_only false, holder pid 5005; the file's `pid` == 5005.
- `lock_io_missing_file_and_own_lock` (React lines 143-145, 153-154): inspect with no file ->
  `Acquired`, read_only false, stale false, holder `None`; after acquire pid 7 host `h` at T0,
  inspect pid 7 host `h` -> `Acquired` with holder pid 7; `refresh_library_lock` on a missing
  path == false.
- `lock_io_file_is_pretty_json`: after acquire pid 1001 `booth-pc` `operator` at T0 the file text
  equals `"{\n  \"pid\": 1001,\n  \"host\": \"booth-pc\",\n  \"user\": \"operator\",\n  \"startedAt\": \"2026-12-13T10:00:00.000Z\",\n  \"heartbeatAt\": \"2026-12-13T10:00:00.000Z\"\n}\n"`
  (React `JSON.stringify(info, null, 2) + "\n"`).
Vectors verified: React `tests/main/infra/lock.test.ts` 3 passed (vitest, node 26) 2026-12-20;
T0 ms from card 040 (node `Date.parse`).

## Port notes
- ISO strings: `presenting_infra::logging::format_iso_timestamp(now_ms)`; parse a heartbeat with
  `presenting_core::lock::parse_iso_millis` only inside `is_lock_stale` (already done there).
- Exclusive create (`flag: 'wx'`): `fs::create_dir_all(parent)`, then
  `OpenOptions::new().write(true).create_new(true).open(path)` and write the pretty JSON + `\n`;
  `ErrorKind::AlreadyExists` -> go on to read; any other error -> `AppErrorCode::IoError`
  "Failed to acquire library lock: <path>" (use `crate::error::from_io`).
- `writeLockAtomic` -> `crate::json::write_json_atomic(path, &info, Duration::ZERO)`.
- Read failure in acquire: `NotFound` -> write atomically, `Acquired`; other read errors fall
  through with `existing = None` (React lines 213-222). In inspect, a non-NotFound read error ->
  `IoError` "Failed to read library lock: <path>".
- Ownership test everywhere: `existing.pid == pid && existing.host == host`.
- `refresh` and `release` swallow every error (React `catch {}`); release only `fs::remove_file`.
- React's `releaseLibraryLockSync` is the same function in Rust: no second fn.

## Edits outside the new code
- crates\infra\src\lib.rs: add `pub mod lock;` after `pub mod json;`.

## Out of scope
- The default pid check (`process.kill(pid, 0)`) and the 20 s heartbeat timer: card 121 (app).
- Cargo.toml (tempfile is already a dev-dependency of presenting-infra).
