# Card 007: read and show timer durations

Milestone: M10 (countdown timers; pure duration helpers)
Crate: presenting-core
Filter: timers::
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\core\src\timers.rs (new)
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\core\src\lib.rs

## Goal

`parse_duration_input("1:02:30")` gives milliseconds and `format_duration_ms` gives `MM:SS` or
`HH:MM:SS`, exactly like React.

## Read (React, read only, only these lines)

- C:\Users\yahuariel\Documents\Code\presenting-app\src\renderer\render\timers.ts lines 76-131:
  `parseDurationInput`, `formatDurationMs`

## Rust shape (copy exactly; you write only the function bodies)

    //! presenting_core::timers -- Pure timer helpers ported from presenting-app `render/timers.ts`.
    //! Layer: core  Rank: 0  (pure; zero fs, db, or ui deps)
    //! Invariant: same output as presenting-app for every input.

    /// Milliseconds for `"MM:SS"`, `"HH:MM:SS"` or whole minutes (`"5"` is 5 minutes); `None` if invalid.
    /// ASCII digits only; minutes and seconds in the colon forms must be below 60; surrounding and
    /// per-part spaces are trimmed; a number too big for `u64` is `None`.
    #[must_use]
    pub fn parse_duration_input(raw: &str) -> Option<u64>

    /// `MM:SS`, or `HH:MM:SS` from one hour up; sign ignored, milliseconds dropped, 2-digit padding
    /// (hours may exceed 2 digits).
    #[must_use]
    pub fn format_duration_ms(ms: i64) -> String

## Tests

Write first, at the end of timers.rs, inside `#[cfg(test)] mod tests` with
`#[allow(clippy::unwrap_used, clippy::expect_used)]` once on the module (not on each test) and
`use super::*;` inside it.

- `parse_accepts_valid_forms`: `"05:00"` -> `Some(300000)`; `"1:02:30"` -> `Some(3750000)`;
  `"10"` -> `Some(600000)`; `"0"` -> `Some(0)`; `"00:00"` -> `Some(0)`; `"5:59"` -> `Some(359000)`;
  `"1:59:59"` -> `Some(7199000)`; `"0:0:0"` -> `Some(0)`; `"100"` -> `Some(6000000)`;
  `"12:5"` -> `Some(725000)`; `" 2 : 05 "` -> `Some(125000)`
- `parse_rejects_invalid_forms`: all `None`: `"bad"`, `""`, `"  "`, `"5:60"`, `"1:60:00"`, `"1:2:3:4"`,
  `"7:"`, `":30"`, `"-5"`, `"1.5"`, `"99:99"`, and `"\u{663}"` (an Arabic digit)
- `format_shows_minutes_and_seconds`: `0` -> `"00:00"`; `999` -> `"00:00"`; `1000` -> `"00:01"`;
  `59000` -> `"00:59"`; `60000` -> `"01:00"`; `61500` -> `"01:01"`; `3599999` -> `"59:59"`
- `format_shows_hours_and_ignores_sign`: `3600000` -> `"01:00:00"`; `3661000` -> `"01:01:01"`;
  `36000000` -> `"10:00:00"`; `359999000` -> `"99:59:59"`; `-5000` -> `"00:05"`;
  `-3661000` -> `"01:01:01"`; `-999` -> `"00:00"`; `1000000000000` -> `"277777:46:40"`

Vectors verified: React functions bundled with esbuild and run on node 26, 2026-12-18 (23 parse and
15 format values); reference Rust bodies gave 0 mismatches.

## Port notes

- Digits check: `!s.is_empty() && s.chars().all(|c| c.is_ascii_digit())` (JS `\d` is ASCII only).
- Whole minutes: `s.parse::<u64>().ok()?.checked_mul(60_000)`.
- Colon forms: `split(':')`, trim each part, 2 or 3 parts, every part all digits, then
  `parse::<u64>().ok()` each; use `checked_mul` / `checked_add`; return `None` on overflow.
- Format: `ms.unsigned_abs() / 1000` for seconds; `format!("{h:02}:{m:02}:{s:02}")`.

## Edits outside the new code

- lib.rs: add `pub mod timers;` after the line `pub mod slug;`

## Out of scope

- `parseDurationInput` callers, `resolveTargetEpochMs`, `formatTimerClock`, timer state, Cargo.toml.
