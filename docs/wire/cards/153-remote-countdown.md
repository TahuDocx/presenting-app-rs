# Card 153: phone remote countdown helpers
Milestone: M19 (phone remote: countdown list, remaining time, clock text, arrangement reorder)
Tier: small
Size: large
Crate: presenting-core
Filter: remote_model::tests::phone_
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\core\src\remote_model.rs

Split off card 034 (its `remote_model.rs` exists once 034 is done). Needs card 034 and card 030 done
(`core::service_plan::reorder_list`). Do not change anything card 034 wrote.

## Goal

`list_remote_countdowns`, `compute_countdown_remaining_ms`, `format_countdown_text`, `reorder_remote_list`
return the same values as the React helpers.

## Read (React, read only, only these lines)

- C:\Users\yahuariel\Documents\Code\presenting-app\src\remote\remote-model.ts lines 20-79: the four functions
- C:\Users\yahuariel\Documents\Code\presenting-app\tests\renderer\remote\remote-model.test.ts lines 34-105: `BASE_TIMER` use in tests 2-5

## Rust shape (copy exactly; you write only the function bodies)

Add the imports `use crate::service_plan::reorder_list;` and `use crate::types::{TimerKind, TimerState, TimerStatus};`
at the top (keep one blank line between the `use` groups), then add after `format_insert_slot_label`, before `#[cfg(test)]`:

    /// Only the duration countdown timers (`TimerKind::Countdown`) the phone can start, pause, and reset.
    #[must_use]
    pub fn list_remote_countdowns(timers: &[TimerState]) -> Vec<TimerState>

    /// Remaining milliseconds of a duration countdown at `now_epoch_ms`; held at 0 unless `allow_overrun`.
    /// Base is `paused_remaining_ms`, else `duration_ms`, else 0. A running timer with a start time subtracts
    /// `now_epoch_ms - started_at_epoch_ms`. A `Done` timer is 0. A negative result is 0 unless `allow_overrun == Some(true)`.
    #[must_use]
    pub fn compute_countdown_remaining_ms(timer: &TimerState, now_epoch_ms: i64) -> f64

    /// `MM:SS` (`H:MM:SS` from one hour), with a `-` prefix when `ms` is negative.
    #[must_use]
    pub fn format_countdown_text(ms: f64) -> String

    /// Copy of `items` with the entry at `from_index` moved to `to_index`; out-of-range moves return an unchanged copy.
    /// Calls `crate::service_plan::reorder_list`.
    #[must_use]
    pub fn reorder_remote_list<T: Clone>(items: &[T], from_index: isize, to_index: isize) -> Vec<T>

## Tests

Write first, in the existing `mod tests` (do not touch other tests); every test name starts with `phone_`.
Helper: `fn base_timer() -> TimerState` = `serde_json::from_value(json!({"id":"timer-countdown","kind":"countdown",
"status":"idle","durationMs":300000,"showOnOutput":false,"showOnStage":true})).unwrap()`. Build variants with struct update:
`TimerState { status: TimerStatus::Running, started_at_epoch_ms: Some(10_000), ..base_timer() }`.
`compute_countdown_remaining_ms` results are compared with `f64` literals (`300_000.0`).

- `phone_lists_only_duration_countdowns`: timers `[base_timer(), {id "timer-clock", kind Clock}, {id "timer-elapsed", kind Elapsed}]`
  (the last two are `base_timer()` with those two fields changed) -> ids `["timer-countdown"]`
- `phone_countdown_remaining_for_idle_running_and_paused` (timer, now -> remaining):
  idle base, 1_000 -> 300_000; running start 10_000, 70_000 -> 240_000; running start 10_000 with paused 60_000.0, 40_000 -> 30_000;
  paused with paused 12_345.0, 0 -> 12_345; running start 0, 400_000 -> 0; running start 0 with `allow_overrun: Some(true)`, 400_000 -> -100_000
- `phone_countdown_remaining_edge_cases` (all start from `base_timer()`): status Done with start 0, now 10 -> 0;
  `duration_ms: None` idle, now 10 -> 0; running with no start time, now 99_999 -> 300_000;
  paused with paused -5.0, now 0 -> 0; same with `allow_overrun: Some(true)` -> -5;
  running start 0 with paused 0.0, now 10 -> 0; running start 0, now 300_000 -> 0
- `phone_formats_countdown_text` (ms -> text): 300_000 `"05:00"`; 59_400 `"00:59"`; -61_000 `"-01:01"`; 3_725_000 `"1:02:05"`;
  -500 `"-00:00"`; 0 `"00:00"`; 3_600_000 `"1:00:00"`; 59_999 `"00:59"`; -3_725_000 `"-1:02:05"`; 36_000_000 `"10:00:00"`;
  999 `"00:00"`; 60_000 `"01:00"`; 3_599_999 `"59:59"`; -1_000 `"-00:01"`; -999 `"-00:00"`
- `phone_reorders_list_immutably_and_ignores_out_of_bounds`, on `["Verse 1","Chorus","Bridge"]` (from, to -> result):
  (0,2) `["Chorus","Bridge","Verse 1"]`; (2,0) `["Bridge","Verse 1","Chorus"]`; (1,1) unchanged; (-1,1) unchanged;
  (0,5) unchanged; the source vector is unchanged afterwards

Vectors verified: `& "$env:APPDATA\fnm\node-versions\v26.13.1\installation\node.exe" node_modules/vitest/vitest.mjs run tests/renderer/remote/remote-model.test.ts`
-> `Tests  5 passed (5)`; the edge-case values (Done, no duration, no start, negative pause, `-500`, `-999`, hour boundaries) were printed from
`src/remote/remote-model.ts` bundled with esbuild
(`node.exe node_modules/esbuild/bin/esbuild src/remote/remote-model.ts --bundle --platform=node --format=cjs --outfile=<scratch>.js`),
2026-12-18; reference Rust bodies gave 0 mismatches.
Dry run: shapes + tests compile (cargo test --no-run), 2026-12-18.

## Port notes

- `timer.pausedRemainingMs ?? timer.durationMs ?? 0`: `paused_remaining_ms.or(duration_ms).unwrap_or(0.0)`; a paused value of `0.0` is kept (`??` only skips null).
- Subtract only when the status is `Running` AND `started_at_epoch_ms` is `Some`; convert the `i64` difference with `as f64`.
- The `Done` check comes after the base math but wins over everything: return `0.0`.
- Negative result: `raw < 0.0 && allow_overrun != Some(true)` gives `0.0`; an exact `0.0` stays `0.0`.
- `Math.floor(Math.abs(ms) / 1000)`: `(ms.abs() / 1000.0).floor() as u64`; the sign is `-` whenever `ms < 0.0`, even for `-500` (text `-00:00`).
- Pad with `{:02}`; hours are not padded (`1:02:05`).

## Edits outside the new code

- None.

## Out of scope

- The snapshot code of card 034, countdown rendering, Cargo.toml.
