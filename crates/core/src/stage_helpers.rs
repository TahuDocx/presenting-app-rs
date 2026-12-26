//! presenting_core::stage_helpers -- Pure stage-display timer math ported from presenting-app
//! `render/stage-helpers.ts`.
//! Layer: core  Rank: 0  (pure; zero fs, db, or ui deps)
//! Invariant: same output as presenting-app for every input.

use crate::js_text::js_trim;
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
pub fn compute_timer_display_ms(timer: &TimerState, now_epoch_ms: i64) -> f64 {
  // Only a running timer counts from its start (React checks status and start together).
  let running_start = timer
    .started_at_epoch_ms
    .filter(|_| timer.status == TimerStatus::Running);
  let saved_or_duration = timer
    .paused_remaining_ms
    .or(timer.duration_ms)
    .unwrap_or(0.0);
  let now = now_epoch_ms as f64;

  match timer.kind {
    TimerKind::Elapsed => match running_start {
      Some(started) => {
        (timer.paused_remaining_ms.unwrap_or(0.0) + (now - started as f64).max(0.0)).max(0.0)
      }
      None => saved_or_duration.max(0.0),
    },
    TimerKind::CountdownTo => match timer.target_epoch_ms {
      Some(target) => target as f64 - now,
      None => timer.paused_remaining_ms.unwrap_or(0.0),
    },
    TimerKind::Countdown | TimerKind::Clock => match running_start {
      Some(started) => saved_or_duration - (now - started as f64),
      None => saved_or_duration,
    },
  }
}

/// Stage text for a countdown or elapsed timer; `None` shows `00:00`.
#[must_use]
pub fn format_stage_timer(timer: Option<&TimerState>, now_epoch_ms: i64) -> FormattedStageTimer {
  let Some(timer) = timer else {
    return FormattedStageTimer {
      text: "00:00".to_string(),
      is_overrun: false,
      is_running: false,
    };
  };
  let status = timer.status;
  let kind = timer.kind;
  let allow_overrun = timer.allow_overrun;
  let end_message = timer.end_message.as_deref();
  let trimmed_end = end_message.map(js_trim);
  let raw = compute_timer_display_ms(timer, now_epoch_ms);

  // Done timer whose trimmed end_message is non-empty -> that text, both flags false
  if status == TimerStatus::Done
    && let Some(text) = trimmed_end
    && !text.is_empty()
  {
    return FormattedStageTimer {
      text: text.to_string(),
      is_overrun: false,
      is_running: false,
    };
  }

  // Zero hold: kind is not Elapsed, raw <= 0, allow_overrun == Some(false) and status Running -> trimmed end message if non-empty else 00:00
  // Note: allow_overrun being None does NOT trigger zero hold, only explicit Some(false)
  let is_zero_hold = kind != TimerKind::Elapsed
    && raw <= 0.0
    && timer.status == TimerStatus::Running
    && allow_overrun == Some(false);
  if is_zero_hold
    && let Some(text) = trimmed_end
    && !text.is_empty()
  {
    return FormattedStageTimer {
      text: text.to_string(),
      is_overrun: false,
      is_running: false,
    };
  }
  if is_zero_hold {
    return FormattedStageTimer {
      text: "00:00".to_string(),
      is_overrun: false,
      is_running: false,
    };
  }

  // is_elapsed_over = Elapsed && threshold > 0 && raw >= threshold
  let is_elapsed_over = matches!(kind, TimerKind::Elapsed)
    && timer.elapsed_threshold_ms.unwrap_or(0.0) > 0.0
    && raw >= timer.elapsed_threshold_ms.unwrap_or(0.0);

  // is_countdown_over = kind != Elapsed && raw < 0
  let is_countdown_over = kind != TimerKind::Elapsed && raw < 0.0;

  // text format_duration_ms(raw as i64) (drops the fraction of a second and the sign), prefixed - when is_countdown_over
  let text = format_duration_ms(raw as i64);
  let text = if is_countdown_over {
    format!("-{}", text)
  } else {
    text
  };

  // is_overrun is either flag
  let is_overrun = is_elapsed_over || is_countdown_over;

  let is_running = status == TimerStatus::Running;

  FormattedStageTimer {
    text,
    is_overrun,
    is_running,
  }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::useless_attribute)]
mod tests {
  use super::*;

  /// (name, timer JSON, now, compute_timer_display_ms, (text, is_overrun, is_running)).
  type StageCase<'a> = (&'a str, &'a str, i64, f64, (&'a str, bool, bool));

  #[test]
  fn stage_timer_cases_match_react() {
    // The numbers and texts are what React's functions give for the same timer and instant.
    #[allow(clippy::unwrap_used)]
    let cases: Vec<StageCase<'_>> = vec![
      (
        "countdown_running",
        r#"{"id":"x","status":"running","showOnOutput":false,"showOnStage":true,"kind":"countdown","startedAtEpochMs":1700000000000,"durationMs":300000}"#,
        1700000030000,
        270000.0,
        ("04:30", false, true),
      ),
      (
        "countdown_overrun_shows_minus",
        r#"{"id":"x","status":"running","showOnOutput":false,"showOnStage":true,"kind":"countdown","startedAtEpochMs":1700000000000,"durationMs":300000}"#,
        1700000315000,
        -15000.0,
        ("-00:15", true, true),
      ),
      (
        "countdown_zero_hold",
        r#"{"id":"x","status":"running","showOnOutput":false,"showOnStage":true,"kind":"countdown","startedAtEpochMs":1700000000000,"durationMs":300000,"allowOverrun":false}"#,
        1700000315000,
        -15000.0,
        ("00:00", false, false),
      ),
      (
        "countdown_zero_hold_end_message",
        r#"{"id":"x","status":"running","showOnOutput":false,"showOnStage":true,"kind":"countdown","startedAtEpochMs":1700000000000,"durationMs":300000,"allowOverrun":false,"endMessage":"Service Starting!"}"#,
        1700000315000,
        -15000.0,
        ("Service Starting!", false, false),
      ),
      (
        "countdown_exactly_zero_is_not_overrun",
        r#"{"id":"x","status":"running","showOnOutput":false,"showOnStage":true,"kind":"countdown","startedAtEpochMs":1700000000000,"durationMs":300000}"#,
        1700000300000,
        0.0,
        ("00:00", false, true),
      ),
      (
        "countdown_paused",
        r#"{"id":"x","status":"paused","showOnOutput":false,"showOnStage":true,"kind":"countdown","pausedRemainingMs":65000,"durationMs":300000}"#,
        1700000000000,
        65000.0,
        ("01:05", false, false),
      ),
      (
        "countdown_idle_uses_duration",
        r#"{"id":"x","status":"idle","showOnOutput":false,"showOnStage":true,"kind":"countdown","durationMs":3725000}"#,
        1700000000000,
        3725000.0,
        ("01:02:05", false, false),
      ),
      (
        "countdown_done_with_message",
        r#"{"id":"x","status":"done","showOnOutput":false,"showOnStage":true,"kind":"countdown","endMessage":"  Done!  "}"#,
        1700000000000,
        0.0,
        ("Done!", false, false),
      ),
      (
        "countdown_done_blank_message",
        r#"{"id":"x","status":"done","showOnOutput":false,"showOnStage":true,"kind":"countdown","durationMs":0,"endMessage":"   "}"#,
        1700000000000,
        0.0,
        ("00:00", false, false),
      ),
      (
        "elapsed_running",
        r#"{"id":"x","status":"running","showOnOutput":false,"showOnStage":true,"kind":"elapsed","startedAtEpochMs":1700000000000}"#,
        1700000078000,
        78000.0,
        ("01:18", false, true),
      ),
      (
        "elapsed_below_threshold",
        r#"{"id":"x","status":"running","showOnOutput":false,"showOnStage":true,"kind":"elapsed","startedAtEpochMs":1700000000000,"elapsedThresholdMs":60000}"#,
        1700000059000,
        59000.0,
        ("00:59", false, true),
      ),
      (
        "elapsed_over_threshold",
        r#"{"id":"x","status":"running","showOnOutput":false,"showOnStage":true,"kind":"elapsed","startedAtEpochMs":1700000000000,"elapsedThresholdMs":60000}"#,
        1700000065000,
        65000.0,
        ("01:05", true, true),
      ),
      (
        "elapsed_zero_threshold_never_over",
        r#"{"id":"x","status":"running","showOnOutput":false,"showOnStage":true,"kind":"elapsed","startedAtEpochMs":1700000000000,"elapsedThresholdMs":0}"#,
        1700000065000,
        65000.0,
        ("01:05", false, true),
      ),
      (
        "elapsed_paused_uses_saved_ms",
        r#"{"id":"x","status":"paused","showOnOutput":false,"showOnStage":true,"kind":"elapsed","pausedRemainingMs":125000}"#,
        1700000000000,
        125000.0,
        ("02:05", false, false),
      ),
      (
        "elapsed_idle_falls_back_to_duration",
        r#"{"id":"x","status":"idle","showOnOutput":false,"showOnStage":true,"kind":"elapsed","durationMs":42000}"#,
        1700000000000,
        42000.0,
        ("00:42", false, false),
      ),
      (
        "elapsed_hours",
        r#"{"id":"x","status":"running","showOnOutput":false,"showOnStage":true,"kind":"elapsed","startedAtEpochMs":1700000000000}"#,
        1700003725000,
        3725000.0,
        ("01:02:05", false, true),
      ),
      (
        "count_down_to_running",
        r#"{"id":"x","status":"running","showOnOutput":false,"showOnStage":true,"kind":"countdownTo","targetEpochMs":1700000090000}"#,
        1700000000000,
        90000.0,
        ("01:30", false, true),
      ),
      (
        "count_down_to_past_target_is_overrun",
        r#"{"id":"x","status":"running","showOnOutput":false,"showOnStage":true,"kind":"countdownTo","targetEpochMs":1699999995000}"#,
        1700000000000,
        -5000.0,
        ("-00:05", true, true),
      ),
      (
        "count_down_to_without_target_uses_saved_ms",
        r#"{"id":"x","status":"paused","showOnOutput":false,"showOnStage":true,"kind":"countdownTo","pausedRemainingMs":61000}"#,
        1700000000000,
        61000.0,
        ("01:01", false, false),
      ),
      (
        "count_down_to_zero_hold_needs_explicit_false",
        r#"{"id":"x","status":"running","showOnOutput":false,"showOnStage":true,"kind":"countdownTo","targetEpochMs":1699999995000,"allowOverrun":false}"#,
        1700000000000,
        -5000.0,
        ("00:00", false, false),
      ),
      (
        "clock_kind_counts_like_countdown",
        r#"{"id":"x","status":"running","showOnOutput":false,"showOnStage":true,"kind":"clock","startedAtEpochMs":1700000000000,"durationMs":10000}"#,
        1700000001500,
        8500.0,
        ("00:08", false, true),
      ),
      (
        "fraction_of_a_second_is_dropped",
        r#"{"id":"x","status":"running","showOnOutput":false,"showOnStage":true,"kind":"countdown","startedAtEpochMs":1700000000000,"durationMs":300000}"#,
        1700000001999,
        298001.0,
        ("04:58", false, true),
      ),
    ];
    for (name, json, now, ms, (text, is_overrun, is_running)) in cases {
      let timer: TimerState = serde_json::from_str(json).unwrap();
      assert_eq!(compute_timer_display_ms(&timer, now), ms, "ms {name}");
      let shown = format_stage_timer(Some(&timer), now);
      assert_eq!(
        (shown.text.as_str(), shown.is_overrun, shown.is_running),
        (text, is_overrun, is_running),
        "text {name}"
      );
    }
  }

  #[test]
  fn stage_missing_timer_shows_zero() {
    let shown = format_stage_timer(None, 1_700_000_000_000);
    assert_eq!(shown.text, "00:00");
    assert!(!shown.is_overrun && !shown.is_running);
  }

  /// Lead review of card 018: values computed with node from React `render/stage-helpers.ts`
  /// (only a running timer counts from its start; elapsed clamps at 0).
  #[test]
  fn stage_review_status_and_clamp_match_react() {
    let base = r#""id":"x","showOnOutput":false,"showOnStage":true"#;
    let t0 = 1_700_000_000_000_i64;
    let cases = [
      (
        r#""kind":"elapsed","status":"paused","startedAtEpochMs":1700000000000,"pausedRemainingMs":10000"#,
        10_000.0,
        "00:10",
        false,
      ),
      (
        r#""kind":"elapsed","status":"idle","pausedRemainingMs":-5000"#,
        0.0,
        "00:00",
        false,
      ),
      (
        r#""kind":"elapsed","status":"running","startedAtEpochMs":1700000000000,"pausedRemainingMs":-20000"#,
        0.0,
        "00:00",
        true,
      ),
      (
        r#""kind":"countdown","status":"paused","startedAtEpochMs":1700000000000,"pausedRemainingMs":65000"#,
        65_000.0,
        "01:05",
        false,
      ),
    ];
    for (fields, ms, text, is_running) in cases {
      let timer: TimerState = serde_json::from_str(&format!("{{{base},{fields}}}")).unwrap();
      assert_eq!(
        compute_timer_display_ms(&timer, t0 + 5000),
        ms,
        "ms {fields}"
      );
      let shown = format_stage_timer(Some(&timer), t0 + 5000);
      assert_eq!(
        (shown.text.as_str(), shown.is_overrun, shown.is_running),
        (text, false, is_running),
        "text {fields}"
      );
    }
  }

  #[test]
  fn trimc_stage_end_message() {
    let now = 1_767_258_000_000_i64;
    for (msg, expected) in [
      ("\u{85}", "\u{85}"),
      ("\u{feff}Go\u{feff}", "Go"),
      ("\u{85}Go\u{85}", "\u{85}Go\u{85}"),
    ] {
      let t: TimerState = serde_json::from_value(serde_json::json!({
        "id": "x",
        "status": "done",
        "showOnOutput": false,
        "showOnStage": true,
        "kind": "countdown",
        "durationMs": 300000,
        "endMessage": msg
      }))
      .unwrap();
      let shown = format_stage_timer(Some(&t), now);
      assert_eq!(shown.text, expected, "msg {msg:?}");
      assert!(!shown.is_overrun && !shown.is_running, "msg {msg:?}");
    }
  }
}
