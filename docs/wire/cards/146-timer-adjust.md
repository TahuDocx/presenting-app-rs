# Card 146: nudge a timer, set its duration, set its target time
Milestone: M10 (`core::timers`: timer adjustments)
Tier: small
Size: large
Crate: presenting-core
Filter: timers::tests::adjust_
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\core\src\timers.rs

Needs card 016 done (same file; the test helpers `Op`, `run_cases`, and earlier code). Do not change
anything earlier cards wrote. Split out of card 016 so both stay a normal size (QUEUE row 016 lists
nudge, set duration and set target time; this card takes those three, deps 016).

## Goal
`nudge_timer`, `set_timer_duration_ms`, `set_timer_target_time` return the same new timer state as React.

## Read (React, read only, only these lines)
- C:\Users\yahuariel\Documents\Code\presenting-app\src\renderer\render\timers.ts lines 180-202: `normalizeTimeText24`
- C:\Users\yahuariel\Documents\Code\presenting-app\src\renderer\render\timers.ts lines 453-545: `nudgeTimer`, `setTimerDurationMs`, `setTimerTargetTime`
- C:\Users\yahuariel\Documents\Code\presenting-app\tests\renderer\render\timers.test.ts lines 77-123 (nudge and target-time values)
- C:\Users\yahuariel\Documents\Code\presenting-app-rs\docs\wire\cards\146-timer-adjust.tests.rs.txt: this card's tests (all of it)

## Rust shape (copy exactly; you write only the bodies)
Add after `reset_timer`, before `#[cfg(test)]`:

    /// Add `delta_ms` (may be negative) to a timer while running, paused or idle.
    #[must_use]
    pub fn nudge_timer(timer: &TimerState, delta_ms: i64, now_epoch_ms: i64, utc_offset_minutes: i32) -> TimerState

    /// Set a countdown's length (rounded, never below 0); a running timer re-anchors at `now_epoch_ms`.
    #[must_use]
    pub fn set_timer_duration_ms(timer: &TimerState, duration_ms: f64, now_epoch_ms: i64) -> TimerState

    /// Make the timer a `countdownTo` with the given wall-clock text and resolve its target.
    #[must_use]
    pub fn set_timer_target_time(timer: &TimerState, time_text: &str, now_epoch_ms: i64, utc_offset_minutes: i32) -> TimerState

Private: `normalize_time_text_24(time_text: &str) -> Option<String>` (uses card 015's `TIME_TEXT_RE`).

## Tests
Write first, inside the existing `mod tests`. Copy the code from
`C:\Users\yahuariel\Documents\Code\presenting-app-rs\docs\wire\cards\146-timer-adjust.tests.rs.txt`
exactly (it is part of this card; uses `Op`, `run_cases`, `T0`, `NINE_AM` from earlier cards). Names (all start with `adjust_`):
- `adjust_nudge_duration_and_target_match_react_json`: 17 cases (name, input JSON, call, expected JSON): nudge_running_countdown_plus_five_minutes,
  nudge_idle_countdown_below_zero_clamps, nudge_idle_countdown_plus_minute, nudge_paused_count_down_to, nudge_paused_count_down_to_clamps,
  nudge_idle_count_down_to_uses_text, nudge_running_elapsed, nudge_clock_is_unchanged, duration_paused, duration_running_reanchors,
  duration_done_becomes_idle, duration_rounds_half_up, target_time_resolves, target_time_converts_pm, target_time_garbage_keeps_trimmed_text,
  target_time_bad_seconds_keeps_old_target, target_time_pads_hours.
- `adjust_flows_match_react`: React lines 77-99 and 101-123 (`09:00` after +5 min, clamped to 0, `10:30` target and `01:30:00`).

Vectors verified: `& "$env:APPDATA\fnm\node-versions\v26.13.1\installation\node.exe" node_modules/vitest/vitest.mjs run tests/renderer/render/timers.test.ts` on 2026-12-18: `Tests  6 passed (6)`.
Case JSON: `timers.ts` bundled with esbuild (`node.exe node_modules/esbuild/bin/esbuild src/renderer/render/timers.ts --bundle --platform=node --format=cjs --outfile=<scratch>.cjs`),
each function called with `TZ=UTC` (`$env:TZ='UTC'`), `JSON.stringify` of input and result printed, 2026-12-18.
Dry run: shapes + tests compile (cargo test --no-run), 2026-12-18; a reference implementation passes both tests.

## Port notes
- Clone the input, change only the listed fields (`let mut next = timer.clone();`); JS `undefined` is `None`; `delta` as f64 is `delta_ms as f64`.
- `nudge_timer` by kind. Clock: unchanged clone. CountdownTo: `base = target_epoch_ms`, else resolved `target_time_text`, else `now`;
  `target_epoch_ms = Some(base + delta_ms)`; when status is Paused also `paused_remaining_ms = Some((paused.unwrap_or(0.0) + delta).max(0.0))`.
  Elapsed: `current = compute_raw_timer_ms(..)`; when Running set started `Some(now)`; `paused_remaining_ms = Some((current + delta).max(0.0))`.
  Countdown: `current = compute_raw_timer_ms(..)`, `next_remaining = (current + delta).max(0.0)`; Running: started `Some(now)` and
  `paused_remaining_ms = Some(next_remaining)`; otherwise `duration_ms = Some((duration.unwrap_or(300000.0) + delta).max(0.0))` and
  `paused_remaining_ms = Some(next_remaining)`.
- `set_timer_duration_ms`: `safe = duration_ms.round().max(0.0)` (`f64::round` and JS `Math.round` agree here because negatives clamp to 0;
  `2.5` gives `3.0`). Always `duration_ms = Some(safe)`, `paused_remaining_ms = Some(safe)`; Running also sets started `Some(now)`; a Done timer
  becomes Idle; other statuses stay.
- `normalize_time_text_24`: same regex and meridiem rule as `resolve_target_epoch_ms`, but only the minutes are range-checked (seconds are
  ignored, so `10:30:61` gives `10:30`); result `format!("{hours:02}:{minutes:02}")`; no match or bad hour gives `None`.
- `set_timer_target_time`: `kind = CountdownTo`; `target_time_text = Some(normalized)` where `normalized` is `normalize_time_text_24(text)` or else
  `js_trim(text)`; `target_epoch_ms = resolved` only when `resolve_target_epoch_ms` gives `Some` (else the old target stays);
  `paused_remaining_ms = None`.

## Edits outside the new code
- None.

## Out of scope
- start, pause, toggle, reset (card 016), evaluating or formatting (card 015), Cargo.toml, changing earlier cards' code.
