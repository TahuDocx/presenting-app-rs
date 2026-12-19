# Card 015: default timers, target-time resolve, evaluate and format a timer
Milestone: M10 (`core::timers`: timer display state)
Tier: small
Size: large
Crate: presenting-core
Filter: timers::tests::eval_
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\core\src\timers.rs

Needs card 007 done (`parse_duration_input`, `format_duration_ms`; same file). Do not change anything
it wrote except the `use` lines. This card is over the usual size (about 450 lines with tests): run it
only with a large-context executor.

## Goal
`create_default_timers`, `resolve_target_epoch_ms`, `evaluate_timer_at`, `format_timer_clock` give the same
display values as React for every timer kind, including zero-hold, overrun, elapsed threshold and the
system clock. The clock and the local-time target take the UTC offset as an argument (core has no time zone).

## Read (React, read only, only these lines)
- C:\Users\yahuariel\Documents\Code\presenting-app\src\renderer\render\timers.ts lines 8-74: types, `createDefaultTimers`
- C:\Users\yahuariel\Documents\Code\presenting-app\src\renderer\render\timers.ts lines 128-178: `resolveTargetEpochMs`
- C:\Users\yahuariel\Documents\Code\presenting-app\src\renderer\render\timers.ts lines 204-349: `computeRawTimerMs`, `evaluateTimerAt`, `formatTimerClock`
- C:\Users\yahuariel\Documents\Code\presenting-app\tests\renderer\render\timers.test.ts lines 23-75, 101-123 and 125-170
- Existing Rust types (do not redefine): `presenting_core::types::{TimerState, TimerKind, TimerStatus, ClockFormat, TimerOverlayPosition}`
  in C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\core\src\types.rs (`duration_ms`, `paused_remaining_ms`,
  `elapsed_threshold_ms` are `Option<f64>`; epoch fields are `Option<i64>`)
- C:\Users\yahuariel\Documents\Code\presenting-app-rs\docs\wire\cards\015-timer-evaluate.tests.rs.txt: this card's tests (all of it)

## Rust shape (copy exactly; you write only the bodies)
Add to the top `use` lines of timers.rs:

    use crate::types::{ClockFormat, TimerKind, TimerOverlayPosition, TimerState, TimerStatus};
    use regex::Regex;
    use std::sync::LazyLock;

Add after `format_duration_ms`, before `#[cfg(test)]`:

    /// Default length of a countdown, in milliseconds (React `DEFAULT_COUNTDOWN_MS`).
    pub const DEFAULT_COUNTDOWN_MS: f64 = 300_000.0;

    /// Result of `evaluate_timer_at` (React `EvaluatedTimer`).
    #[derive(Debug, Clone, Copy, PartialEq)]
    pub struct EvaluatedTimer {
      /// Milliseconds to show: remaining (negative on overrun) or elapsed; epoch ms for clocks.
      pub display_ms: f64,
      /// The countdown reached zero and holds there.
      pub is_done: bool,
      /// Past zero (countdown with overrun) or past the elapsed threshold.
      pub is_overrun: bool,
      /// The zero display should blink.
      pub should_blink_zero: bool,
    }

    /// Result of `format_timer_clock` (React `FormattedTimerDisplay`).
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct FormattedTimerDisplay {
      /// Text to draw.
      pub text: String,
      /// Past zero or past the threshold.
      pub is_overrun: bool,
      /// Finished.
      pub is_done: bool,
      /// Running and not finished.
      pub is_running: bool,
      /// Should blink.
      pub is_blinking: bool,
    }

    /// The four built-in timers: Countdown, Countdown-to-Time, Elapsed, System Clock.
    #[must_use]
    pub fn create_default_timers() -> Vec<TimerState>

    /// Next epoch ms at which the local clock reads `time_text`; tomorrow if that time has passed.
    /// `utc_offset_minutes` is east-positive (UTC+7 is `420`).
    #[must_use]
    pub fn resolve_target_epoch_ms(time_text: &str, now_epoch_ms: i64, utc_offset_minutes: i32) -> Option<i64>

    /// Evaluate a timer at `now_epoch_ms` with zero-hold versus overrun rules.
    #[must_use]
    pub fn evaluate_timer_at(timer: &TimerState, now_epoch_ms: i64, utc_offset_minutes: i32) -> EvaluatedTimer

    /// `HH:MM:SS` (24h) or `hh:MM:SS AM/PM` (12h) for the local time at `now_epoch_ms`; `Auto` follows `os_uses_12h`.
    #[must_use]
    pub fn format_local_clock(now_epoch_ms: i64, utc_offset_minutes: i32, clock_format: ClockFormat, os_uses_12h: bool) -> String

    /// Display text and flags for any timer at `now_epoch_ms`.
    #[must_use]
    pub fn format_timer_clock(timer: &TimerState, now_epoch_ms: i64, utc_offset_minutes: i32, os_uses_12h: bool) -> FormattedTimerDisplay

Private (card 016 reuses them, so keep these names): `blank_timer(id: &str, label: &str, kind: TimerKind, status: TimerStatus) -> TimerState`
(`show_on_output` false, `show_on_stage` true, `position` `Some(TimerOverlayPosition::TopRight)`, every other optional field `None`),
`compute_raw_timer_ms(&TimerState, now_epoch_ms: i64, utc_offset_minutes: i32) -> f64`, `js_trim(&str) -> &str`
(`trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}')`), and
`static TIME_TEXT_RE: LazyLock<Option<Regex>>` = `(?i)^([0-9]{1,2}):([0-9]{2})(?::([0-9]{2}))?\s*(am|pm)?$` (built with `.ok()`).

## Tests
Write first, inside the existing `mod tests` (do not touch the existing tests). Copy the code from
`C:\Users\yahuariel\Documents\Code\presenting-app-rs\docs\wire\cards\015-timer-evaluate.tests.rs.txt`
exactly (it is part of this card; it defines `T0`, `NINE_AM` that cards 016 and 146 reuse). Names (all start with `eval_`):
- `eval_default_timers_match_react`: kinds, 300000 ms, flags (React lines 23-29) and the whole default list as React's JSON.
- `eval_countdown_holds_zero_or_overruns`: React lines 31-75 values (210000 ms, `03:30`, zero hold, `-00:10`) plus an end message.
- `eval_elapsed_threshold_flags_overrun_and_blink`: React lines 125-155.
- `eval_count_down_to_uses_target_then_text`: target, saved text, paused value, blank text.
- `eval_resolve_target_matches_react`: React lines 101-123 plus 20 inputs in UTC and UTC+7, the next-day case and UTC-5.
- `eval_system_clock_formats_match_react`: React lines 157-170 plus 12h/24h/auto rows; the 12h text is `03:05:09 PM`.

Vectors verified: `& "$env:APPDATA\fnm\node-versions\v26.13.1\installation\node.exe" node_modules/vitest/vitest.mjs run tests/renderer/render/timers.test.ts` on 2026-12-18: `Tests  6 passed (6)`.
Extra values: `timers.ts` bundled with esbuild (`node.exe node_modules/esbuild/bin/esbuild src/renderer/render/timers.ts --bundle --platform=node --format=cjs --outfile=<scratch>.cjs`)
and run under `TZ=UTC`, `TZ=Asia/Jakarta`, `TZ=America/New_York` (PowerShell: `$env:TZ='Asia/Jakarta'`) for `resolveTargetEpochMs`;
`formatTimerClock` with locale `en-US` for the clock rows, 2026-12-18. Where Rust differs from React on purpose (no `Intl`): the clock text.
Dry run: shapes + tests compile (cargo test --no-run), 2026-12-18; a reference implementation passes all 6 tests.

## Port notes
- Timestamps: epoch ms are `i64`; the f64 fields are `Option<f64>`. Mix them with `as f64`; `Math.max(0, x)` is `x.max(0.0)`.
- `resolve_target_epoch_ms`: `trim` the text (use `js_trim`), match `TIME_TEXT_RE` (no match: `None`); `minutes > 59` or `seconds > 59`: `None`;
  with `am`/`pm` (any case) the hour must be 1..=12 (else `None`): am maps 12 to 0, pm maps 12 to 12 and others to hour + 12; without it the hour
  must be <= 23. Local midnight = `(now + offset_ms).div_euclid(86_400_000) * 86_400_000` with `offset_ms = utc_offset_minutes * 60_000`;
  `target = midnight + (h*3600 + m*60 + s) * 1000 - offset_ms`; if `target < now` add 86_400_000 (equal is not past). Daylight-saving changes are ignored.
- `compute_raw_timer_ms` (React `computeRawTimerMs`): Elapsed = `max(0, paused.unwrap_or(0) + max(0, now - started))` when running with a start, else
  `max(0, paused.unwrap_or(0))`. CountdownTo = `target - now` when a target exists and status is Running or Idle; else `paused_remaining_ms` if set;
  else resolve the non-empty `target_time_text` and give `resolved - now`, or `0.0`. Clock = `now`. Countdown = `base = paused.or(duration).unwrap_or(0)`;
  running with a start: `base - (now - started)`; else `base`.
- `evaluate_timer_at`: Clock gives `display_ms = now`, all flags false. Elapsed uses the raw value: `is_over = threshold > 0 && raw >= threshold`;
  blink only when `is_over` and Running. Others: `reached_zero = Done || (Running && raw <= 0)`; `raw < 0` with `allow_overrun == Some(true)` gives
  `{raw, false, true, false}`; `reached_zero` gives `{0.0, true, false, true}`; else `{max(0, raw), false, false, false}`.
- `format_timer_clock`: Clock gives `format_local_clock(.., timer.clock_format.unwrap_or(Auto), ..)` with `is_running` true and every other flag false.
  Otherwise evaluate; when done and `js_trim(end_message)` is non-empty return that text with only `is_done` true. Text is
  `format_duration_ms(display_ms as i64)`, prefixed `-` when overrun and kind is not Elapsed; `is_running = status == Running && !done`;
  `is_blinking = overrun && Elapsed && is_running`.
- `format_local_clock`: local seconds of day = `(now + offset_ms).div_euclid(1000).rem_euclid(86_400)`; `Auto` is 12h when `os_uses_12h`.
  24h `{h:02}:{m:02}:{s:02}`; 12h `{h12:02}:{m:02}:{s:02} AM|PM` with `h12 = h % 12`, `12` when that is 0.
- `create_default_timers` values are the JSON in `eval_default_timers_match_react`; `clock_format` of the clock is `Some(ClockFormat::Auto)`.

## Edits outside the new code
- None.

## Out of scope
- start/pause/toggle/reset/nudge/set duration/set target time (cards 016, 146), `normalize_time_text_24`, time-zone lookup, `Intl` locale
  detection, `parse_duration_input` and `format_duration_ms` (card 007), `applyTimerNames` (card 017), Cargo.toml.
