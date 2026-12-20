# Card 040: library.lock record, parsing and stale detection in core (pure)
Milestone: M11 (library lock: read-only open when another instance holds it)
Tier: small
Size: large
Crate: presenting-core
Filter: lock::tests::lock_
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\core\src\lock.rs (new)
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\core\src\lib.rs

## Goal
`parse_lock_info`, `parse_iso_millis` and `is_lock_stale` return what React's `parseLockInfo`,
`Date.parse` and `isLockStale` return; the lock types serialize byte-equal to React's JSON.
Card 041 (infra) does all file I/O on top of this.

## Read (React, read only, only these lines)
- C:\Users\yahuariel\Documents\Code\presenting-app\src\main\infra\lock.ts lines 13-14 (constants),
  56-80 (`parseLockInfo`), 104-122 (`isLockStale`)
- C:\Users\yahuariel\Documents\Code\presenting-app\src\shared\types.ts lines 139-152
  (`LibraryLockInfo`, `LibraryLockStatus`)
- C:\Users\yahuariel\Documents\Code\presenting-app-rs\docs\wire\cards\040-core-lock.tests.rs.txt:
  this card's tests (all of it)

## Rust shape (copy exactly; you write only the three function bodies)
Banner, then `use serde::{Deserialize, Serialize};`, then:

    //! presenting_core::lock -- `library.lock` record, parsing and stale detection (pure, no I/O).
    //! Layer: core  Rank: 0  (serde, serde_json only)
    //! Invariant: a lock is stale when its heartbeat is unreadable or older than `stale_ms`, or when it
    //! names this host and its pid is not running; another host's pid is never checked.

    pub const DEFAULT_LOCK_STALE_MS: i64 = 60_000;
    pub const LOCK_HEARTBEAT_INTERVAL_MS: i64 = 20_000;

    #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
    #[serde(rename_all = "camelCase")]
    pub struct LibraryLockInfo { pub pid: i64, pub host: String, pub user: String,
      pub started_at: String, pub heartbeat_at: String }      // field order matters (JSON order)

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
    #[serde(rename_all = "lowercase")]
    pub enum LockState { Acquired, Locked, Overridden }

    #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
    #[serde(rename_all = "camelCase")]
    pub struct LibraryLockStatus { pub state: LockState, pub read_only: bool, pub stale: bool,
      #[serde(default, skip_serializing_if = "Option::is_none")] pub holder: Option<LibraryLockInfo> }

    #[must_use]
    pub fn parse_lock_info(raw_text: &str) -> Option<LibraryLockInfo>
    #[must_use]
    pub fn parse_iso_millis(text: &str) -> Option<i64>
    #[must_use]
    pub fn is_lock_stale(info: &LibraryLockInfo, now_ms: i64, stale_ms: i64,
      is_pid_alive: &dyn Fn(i64) -> bool, current_host: &str) -> bool

Every `pub` item and every field gets a one-line `///` doc (name the React symbol).

## Tests
Write first: copy `040-core-lock.tests.rs.txt` exactly to the end of lock.rs (5 tests:
`lock_parse_info_accepts_valid_and_defaults_user`, `lock_parse_info_rejects_bad_text`,
`lock_parse_iso_millis_matches_date_parse`, `lock_is_stale_cases`, `lock_status_serializes_camel_case`).
Vectors verified: node 26 on 2026-12-19 (`Date.parse` of each ISO string, and a copy of
`parseLockInfo` lines 56-80 on each raw text); the stale cases repeat `tests/main/infra/lock.test.ts`
lines 115-127 plus boundaries of `now - heartbeat > stale` (React lock.test.ts: 3 passed).
Dry run: shapes + reference bodies, scratch crate, 5/5 pass, 2026-12-19.

## Port notes
- `parse_lock_info`: `serde_json::from_str::<Value>` -> `None` on error; must be an object;
  `pid` via `as_i64()` (so `1.5` and `"1"` give `None`); `host`, `startedAt`, `heartbeatAt` must be
  strings; `user` = the string or `"unknown"`.
- `parse_iso_millis`: accept only `YYYY-MM-DDTHH:MM:SS.mmmZ` and `YYYY-MM-DDTHH:MM:SSZ` (what
  `toISOString` writes); check every digit, month 1-12, day 1-31, hour <= 23, minute and second
  <= 59; else `None`. Days from the date: Howard Hinnant's `days_from_civil`
  (`y = year - (month <= 2)`, `era = y.div_euclid(400)`, `yoe = y - era*400`, `mp = (month+9)%12`,
  `doy = (153*mp+2)/5 + day-1`, `doe = yoe*365 + yoe/4 - yoe/100 + doy`,
  `days = era*146097 + doe - 719468`); result `(days*86400 + h*3600 + m*60 + s)*1000 + millis`.
  No string slicing that can panic: use `str::get(range)?`.
- `is_lock_stale`: heartbeat `None` -> true; `now_ms - heartbeat > stale_ms` -> true (strictly
  greater); then `info.host == current_host && !is_pid_alive(info.pid)`. Never call
  `is_pid_alive` for another host.

## Edits outside the new code
- C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\core\src\lib.rs: add `pub mod lock;`
  keeping the `pub mod` lines in alphabetical order (after `pub mod group_colors;`/before `pub mod lyrics;`
  wherever the order puts it).

## Out of scope
- Reading or writing files, the host name, the real pid check (card 041); Cargo.toml.
