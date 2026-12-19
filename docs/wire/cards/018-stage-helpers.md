# Card 018: stage-display timer value and text
Milestone: M8 (`core::stage_helpers`: stage timer math)
Tier: small
Size: large
Crate: presenting-core
Filter: stage_helpers::tests::stage_
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\core\src\stage_helpers.rs (new)
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\core\src\lib.rs

Needs card 007 done (`format_duration_ms`). Card 015 is not needed.

## Goal
`compute_timer_display_ms` and `format_stage_timer` give the stage display's timer value and text
(`MM:SS`, `HH:MM:SS`, `-MM:SS`, end message) exactly like React.

## Read (React, read only, only these lines)
- C:\Users\yahuariel\Documents\Code\presenting-app\src\renderer\render\stage-helpers.ts lines 21-25 and 117-189: `FormattedStageTimer`, `computeTimerDisplayMs`, `formatStageTimer`
- C:\Users\yahuariel\Documents\Code\presenting-app\tests\renderer\render\stage-helpers.test.ts lines 112-199
- Existing Rust types (do not redefine): `TimerState`, `TimerKind`, `TimerStatus` in
  C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\core\src\types.rs
- C:\Users\yahuariel\Documents\Code\presenting-app-rs\docs\wire\cards\018-stage-helpers.tests.rs.txt: this card's tests (all of it)

## Rust shape (copy exactly; you write only the bodies)
New file, module banner then:

    //! presenting_core::stage_helpers -- Pure stage-display timer math ported from presenting-app
    //! `render/stage-helpers.ts`.
    //! Layer: core  Rank: 0  (pure; zero fs, db, or ui deps)
    //! Invariant: same output as presenting-app for every input.

    use crate::timers::format_duration_ms;
    use crate::types::{TimerKind, TimerState, TimerStatus};

    /// Text and flags the stage display draws for one timer (React `FormattedStageTimer`).
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct FormattedStageTimer {
      /// `MM:SS`, `HH:MM:SS`, `-MM:SS` or the end message.
      pub text: String,
      /// Past zero or past the elapsed threshold.
      pub is_overrun: bool,
      /// The timer is running.
      pub is_running: bool,
    }

    /// Remaining milliseconds (negative on overrun) for countdowns, elapsed milliseconds for stopwatches.
    #[must_use]
    pub fn compute_timer_display_ms(timer: &TimerState, now_epoch_ms: i64) -> f64

    /// Stage text for a countdown or elapsed timer; `None` shows `00:00`.
    #[must_use]
    pub fn format_stage_timer(timer: Option<&TimerState>, now_epoch_ms: i64) -> FormattedStageTimer

## Tests
Write first, at the end of stage_helpers.rs, inside `#[cfg(test)] mod tests` with
`#[allow(clippy::unwrap_used, clippy::expect_used)]` and `use super::*;`. Copy the code from
`C:\Users\yahuariel\Documents\Code\presenting-app-rs\docs\wire\cards\018-stage-helpers.tests.rs.txt`
exactly (it is part of this card). Names (both start with `stage_`):
- `stage_timer_cases_match_react`: 22 timers; for each the value of `compute_timer_display_ms` and the text and two flags of
  `format_stage_timer`. Includes the React test values (`04:30`, `-00:15`, `00:00`, `Service Starting!`, `01:18`, `00:59`, `01:05` over a limit, `01:30`).
- `stage_missing_timer_shows_zero`: `None` gives `00:00`, both flags false.

Vectors verified: `& "$env:APPDATA\fnm\node-versions\v26.13.1\installation\node.exe" node_modules/vitest/vitest.mjs run tests/renderer/render/stage-helpers.test.ts` on 2026-12-18: `Tests  3 passed (3)`.
Extra rows: `stage-helpers.ts` bundled with esbuild (`node.exe node_modules/esbuild/bin/esbuild src/renderer/render/stage-helpers.ts --bundle --platform=node --format=cjs --outfile=<scratch>.cjs`),
`computeTimerDisplayMs` and `formatStageTimer` called on 22 timers, results printed, 2026-12-18.
Dry run: shapes + tests compile (cargo test --no-run), 2026-12-18; a reference implementation passes both tests.

## Port notes
- `compute_timer_display_ms` by kind. Elapsed: Running with a start gives `max(0, paused.unwrap_or(0) + max(0, now - started))`; else
  `max(0, paused.or(duration).unwrap_or(0))`. CountdownTo: a target gives `target - now` (any status); else `paused.unwrap_or(0)`. Every
  other kind (Countdown and Clock): `base = paused.or(duration).unwrap_or(0)`; Running with a start gives `base - (now - started)`, else `base`.
  Epoch values are `i64`, the rest `f64`: use `as f64`.
- `format_stage_timer`: `None` -> `00:00`. A Done timer whose trimmed `end_message` is non-empty -> that text, both flags false. Zero hold: kind is
  not Elapsed, `raw <= 0`, `allow_overrun == Some(false)` (explicitly false, `None` does not count) and status Running -> the trimmed end message
  if non-empty else `00:00`, both flags false. Otherwise `is_elapsed_over = Elapsed && threshold > 0 && raw >= threshold`,
  `is_countdown_over = kind != Elapsed && raw < 0`; text `format_duration_ms(raw as i64)` (drops the fraction of a second and the sign),
  prefixed `-` when `is_countdown_over`; `is_overrun` is either flag; `is_running = status == Running`.
- Trim the end message with `trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}')` (JS `trim`).

## Edits outside the new code
- lib.rs: add `pub mod stage_helpers;` after the line `pub mod slug;`

## Out of scope
- `buildCrossItemNextPreview` (needs `FlatDeckSlide` from card 020 and the service-item type), `detectLocaleUses12Hour` and `formatLocaleClock`
  (OS locale; the clock text is `format_local_clock` in card 015), the Slint stage view, Cargo.toml.
