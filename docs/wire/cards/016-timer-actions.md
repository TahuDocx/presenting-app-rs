# Card 016: start, pause, toggle and reset a timer
Milestone: M10 (`core::timers`: timer state transitions)
Tier: small
Size: large
Crate: presenting-core
Filter: timers::tests::action_
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\core\src\timers.rs

Needs card 015 done (same file: `compute_raw_timer_ms`, `resolve_target_epoch_ms`, `DEFAULT_COUNTDOWN_MS`, test
constants `T0`, `NINE_AM`). Do not change anything earlier cards wrote.

## Goal
`start_timer`, `pause_timer`, `toggle_timer_start_pause`, `reset_timer` return the same new timer state as React for
every timer kind, never changing their input.

## Read (React, read only, only these lines)
- C:\Users\yahuariel\Documents\Code\presenting-app\src\renderer\render\timers.ts lines 351-451: `startTimer`, `pauseTimer`, `toggleTimerStartPause`, `resetTimer`
- C:\Users\yahuariel\Documents\Code\presenting-app\tests\renderer\render\timers.test.ts lines 31-100 (the flow values)
- Existing Rust: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\core\src\timers.rs (card 015 code) and `TimerState` in
  C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\core\src\types.rs
- C:\Users\yahuariel\Documents\Code\presenting-app-rs\docs\wire\cards\016-timer-actions.tests.rs.txt: this card's tests (all of it)

## Rust shape (copy exactly; you write only the bodies)
Add after `format_timer_clock`, before `#[cfg(test)]`:

    /// Start or resume a timer anchored at `now_epoch_ms`.
    #[must_use]
    pub fn start_timer(timer: &TimerState, now_epoch_ms: i64, utc_offset_minutes: i32) -> TimerState

    /// Pause a running timer, saving remaining (or elapsed) milliseconds.
    #[must_use]
    pub fn pause_timer(timer: &TimerState, now_epoch_ms: i64, utc_offset_minutes: i32) -> TimerState

    /// Pause when running, otherwise start.
    #[must_use]
    pub fn toggle_timer_start_pause(timer: &TimerState, now_epoch_ms: i64, utc_offset_minutes: i32) -> TimerState

    /// Reset to the idle starting state (countdown: its duration; elapsed: 0; clock keeps running).
    #[must_use]
    pub fn reset_timer(timer: &TimerState) -> TimerState

## Tests
Write first, inside the existing `mod tests`. Copy the code from
`C:\Users\yahuariel\Documents\Code\presenting-app-rs\docs\wire\cards\016-timer-actions.tests.rs.txt`
exactly (it is part of this card; it defines `Op` and `run_cases`, which card 146 reuses). Names (all start with `action_`):
- `action_start_pause_toggle_reset_match_react_json`: 23 cases `(name, input timer JSON, call, expected timer JSON)`; the
  expected JSON is what React returns for the same call. Case names: start_countdown, start_countdown_finished_restarts_full,
  start_countdown_no_duration_uses_default, start_elapsed, start_elapsed_keeps_paused_ms, start_count_down_to_resolves_text,
  start_count_down_to_keeps_target, start_count_down_to_without_text_adds_five_minutes, start_clock, pause_countdown,
  pause_overrun_allowed_goes_negative, pause_overrun_not_allowed_clamps_zero, pause_idle_is_unchanged, pause_clock_is_unchanged,
  pause_elapsed, pause_count_down_to, toggle_running_pauses, toggle_paused_resumes, reset_countdown, reset_countdown_without_duration,
  reset_elapsed, reset_count_down_to_keeps_target, reset_clock.
- `action_countdown_flow_matches_react`: React lines 31-75 (start, pause at 210000, resume, zero hold, reset to 300000).
- `action_stopwatch_flow_matches_react`: React lines 77-99 stopwatch part (`01:18`, paused `01:18`, resumed `01:30`).

Vectors verified: `& "$env:APPDATA\fnm\node-versions\v26.13.1\installation\node.exe" node_modules/vitest/vitest.mjs run tests/renderer/render/timers.test.ts` on 2026-12-18: `Tests  6 passed (6)`.
Case JSON: `timers.ts` bundled with esbuild (`node.exe node_modules/esbuild/bin/esbuild src/renderer/render/timers.ts --bundle --platform=node --format=cjs --outfile=<scratch>.cjs`),
each function called with `TZ=UTC` (`$env:TZ='UTC'`), `JSON.stringify` of input and result printed, 2026-12-18.
Dry run: shapes + tests compile (cargo test --no-run), 2026-12-18; a reference implementation passes all 3 tests.

## Port notes
- Every function clones the input and changes only the listed fields: `let mut next = timer.clone();`. JS `undefined` is `None`.
- `start_timer` by kind. Clock: `status = Running` only. CountdownTo: `target = timer.target_epoch_ms`, else the resolved
  `target_time_text` (`resolve_target_epoch_ms`, only when the text is set), else `now + 300_000`; then `status = Running`,
  `started_at_epoch_ms = Some(now)`, `target_epoch_ms = Some(target)`, `paused_remaining_ms = None`. Elapsed: `Running`, started `Some(now)`,
  `paused_remaining_ms = Some(old.unwrap_or(0.0))`. Countdown: `current = paused.or(duration).unwrap_or(DEFAULT_COUNTDOWN_MS)`; when
  `current <= 0.0` use `duration.unwrap_or(DEFAULT_COUNTDOWN_MS)`; `Running`, started `Some(now)`, `paused_remaining_ms = Some(that)`.
- `pause_timer`: return a clone unchanged for a Clock or any status other than Running. Else `raw = compute_raw_timer_ms(..)`; saved value is
  `raw` when `allow_overrun == Some(true)`, else `raw.max(0.0)`; `status = Paused`, `started_at_epoch_ms = None`, `paused_remaining_ms = Some(saved)`.
- `toggle_timer_start_pause`: Running -> `pause_timer`, anything else -> `start_timer`.
- `reset_timer` by kind. Clock: `status = Running`. Elapsed: `Idle`, started `None`, `paused_remaining_ms = Some(0.0)`. CountdownTo: `Idle`,
  started `None`, paused `None` (the target stays). Countdown: `Idle`, started `None`, `paused_remaining_ms = Some(duration.unwrap_or(300000.0))`.

## Edits outside the new code
- None.

## Out of scope
- nudge, set duration, set target time (card 146), evaluating or formatting (card 015), Cargo.toml, changing earlier cards' code.
