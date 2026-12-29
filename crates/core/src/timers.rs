//! presenting_core::timers -- Pure timer helpers ported from presenting-app `render/timers.ts`.
//! Layer: core  Rank: 0  (pure; zero fs, db, or ui deps)
//! Invariant: same output as presenting-app for every input.

use crate::js_text::js_trim;
use crate::types::{ClockFormat, TimerKind, TimerOverlayPosition, TimerState, TimerStatus};
use regex::Regex;
use std::sync::LazyLock;

/// Milliseconds for `"MM:SS"`, `"HH:MM:SS"` or whole minutes (`"5"` is 5 minutes); `None` if invalid.
/// ASCII digits only; minutes and seconds in the colon forms must be below 60; surrounding and
/// per-part spaces are trimmed; a number too big for `u64` is `None`.
#[must_use]
pub fn parse_duration_input(raw: &str) -> Option<u64> {
  let trimmed = js_trim(raw);
  if trimmed.is_empty() {
    return None;
  }
  if is_ascii_digits(trimmed) {
    return trimmed.parse::<u64>().ok()?.checked_mul(60_000);
  }
  let parts: Vec<&str> = trimmed.split(':').map(js_trim).collect();
  if parts.len() != 2 && parts.len() != 3 {
    return None;
  }
  let nums = parts
    .iter()
    .map(|part| {
      if is_ascii_digits(part) {
        part.parse::<u64>().ok()
      } else {
        None
      }
    })
    .collect::<Option<Vec<u64>>>()?;
  match nums.as_slice() {
    [mm, ss] => {
      if *ss >= 60 {
        return None;
      }
      mm.checked_mul(60)?.checked_add(*ss)?.checked_mul(1000)
    }
    [hh, mm, ss] => {
      if *mm >= 60 || *ss >= 60 {
        return None;
      }
      hh.checked_mul(3600)?
        .checked_add(mm.checked_mul(60)?)?
        .checked_add(*ss)?
        .checked_mul(1000)
    }
    _ => None,
  }
}

/// True when `s` is non-empty and every char is an ASCII digit (JS `\d` semantics).
fn is_ascii_digits(s: &str) -> bool {
  !s.is_empty() && s.chars().all(|c| c.is_ascii_digit())
}

/// `MM:SS`, or `HH:MM:SS` from one hour up; sign ignored, milliseconds dropped, 2-digit padding
/// (hours may exceed 2 digits).
#[must_use]
pub fn format_duration_ms(ms: i64) -> String {
  let total = ms.unsigned_abs() / 1000;
  let hours = total / 3600;
  let minutes = (total % 3600) / 60;
  let seconds = total % 60;
  if hours > 0 {
    format!("{hours:02}:{minutes:02}:{seconds:02}")
  } else {
    format!("{minutes:02}:{seconds:02}")
  }
}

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

/// Time-of-day text: `H:MM`, `HH:MM`, optional `:SS`, optional `am`/`pm` (case-insensitive).
static TIME_TEXT_RE: LazyLock<Option<Regex>> = LazyLock::new(|| {
  Regex::new(r"(?i)^([0-9]{1,2}):([0-9]{2})(?::([0-9]{2}))?[\s\x{feff}&&[^\x{85}]]*(am|pm)?$").ok()
});

/// Build a timer with the shared defaults: stage on, output off, top-right, no optional fields.
fn blank_timer(id: &str, label: &str, kind: TimerKind, status: TimerStatus) -> TimerState {
  TimerState {
    id: id.to_string(),
    label: Some(label.to_string()),
    kind,
    status,
    started_at_epoch_ms: None,
    target_epoch_ms: None,
    target_time_text: None,
    duration_ms: None,
    paused_remaining_ms: None,
    show_on_output: false,
    show_on_stage: true,
    allow_overrun: None,
    elapsed_threshold_ms: None,
    clock_format: None,
    position: Some(TimerOverlayPosition::TopRight),
    end_message: None,
  }
}

/// Raw milliseconds before zero-hold or overrun rules (React `computeRawTimerMs`).
fn compute_raw_timer_ms(timer: &TimerState, now_epoch_ms: i64, utc_offset_minutes: i32) -> f64 {
  match timer.kind {
    TimerKind::Elapsed => {
      if let (TimerStatus::Running, Some(started)) = (timer.status, timer.started_at_epoch_ms) {
        let paused = timer.paused_remaining_ms.unwrap_or(0.0);
        return (paused + (now_epoch_ms - started).max(0) as f64).max(0.0);
      }
      timer.paused_remaining_ms.unwrap_or(0.0).max(0.0)
    }
    TimerKind::CountdownTo => {
      if let Some(target) = timer.target_epoch_ms
        && matches!(timer.status, TimerStatus::Running | TimerStatus::Idle)
      {
        return (target - now_epoch_ms) as f64;
      }
      if let Some(paused) = timer.paused_remaining_ms {
        return paused;
      }
      let text = timer.target_time_text.as_deref().map(js_trim).unwrap_or("");
      if text.is_empty() {
        return 0.0;
      }
      match resolve_target_epoch_ms(text, now_epoch_ms, utc_offset_minutes) {
        Some(resolved) => (resolved - now_epoch_ms) as f64,
        None => 0.0,
      }
    }
    TimerKind::Clock => now_epoch_ms as f64,
    TimerKind::Countdown => {
      let base = timer
        .paused_remaining_ms
        .or(timer.duration_ms)
        .unwrap_or(0.0);
      if let (TimerStatus::Running, Some(started)) = (timer.status, timer.started_at_epoch_ms) {
        return base - (now_epoch_ms - started) as f64;
      }
      base
    }
  }
}

/// The four built-in timers: Countdown, Countdown-to-Time, Elapsed, System Clock.
#[must_use]
pub fn create_default_timers() -> Vec<TimerState> {
  vec![
    TimerState {
      duration_ms: Some(DEFAULT_COUNTDOWN_MS),
      paused_remaining_ms: Some(DEFAULT_COUNTDOWN_MS),
      allow_overrun: Some(false),
      ..blank_timer(
        "timer-countdown",
        "Pre-Service",
        TimerKind::Countdown,
        TimerStatus::Idle,
      )
    },
    TimerState {
      target_time_text: Some("10:00".to_string()),
      allow_overrun: Some(false),
      ..blank_timer(
        "timer-countdown-to",
        "Start 10:00",
        TimerKind::CountdownTo,
        TimerStatus::Idle,
      )
    },
    TimerState {
      paused_remaining_ms: Some(0.0),
      ..blank_timer(
        "timer-elapsed",
        "Sermon",
        TimerKind::Elapsed,
        TimerStatus::Idle,
      )
    },
    TimerState {
      clock_format: Some(ClockFormat::Auto),
      ..blank_timer(
        "timer-clock",
        "System Clock",
        TimerKind::Clock,
        TimerStatus::Running,
      )
    },
  ]
}

/// Next epoch ms at which the local clock reads `time_text`; tomorrow if that time has passed.
/// `utc_offset_minutes` is east-positive (UTC+7 is `420`).
#[must_use]
pub fn resolve_target_epoch_ms(
  time_text: &str,
  now_epoch_ms: i64,
  utc_offset_minutes: i32,
) -> Option<i64> {
  let re = TIME_TEXT_RE.as_ref()?;
  let caps = re.captures(js_trim(time_text))?;
  let mut hours: i64 = caps.get(1)?.as_str().parse().ok()?;
  let minutes: i64 = caps.get(2)?.as_str().parse().ok()?;
  let seconds: i64 = match caps.get(3) {
    Some(m) => m.as_str().parse().ok()?,
    None => 0,
  };
  if minutes > 59 || seconds > 59 {
    return None;
  }
  match caps.get(4).map(|m| m.as_str().to_ascii_lowercase()) {
    Some(meridiem) => {
      if !(1..=12).contains(&hours) {
        return None;
      }
      hours = if meridiem == "am" {
        if hours == 12 { 0 } else { hours }
      } else if hours == 12 {
        12
      } else {
        hours + 12
      };
    }
    None => {
      if hours > 23 {
        return None;
      }
    }
  }
  let offset_ms = i64::from(utc_offset_minutes) * 60_000;
  let local_midnight = (now_epoch_ms + offset_ms).div_euclid(86_400_000) * 86_400_000;
  let mut target = local_midnight + (hours * 3600 + minutes * 60 + seconds) * 1000 - offset_ms;
  if target < now_epoch_ms {
    target += 86_400_000;
  }
  Some(target)
}

/// Evaluate a timer at `now_epoch_ms` with zero-hold versus overrun rules.
#[must_use]
pub fn evaluate_timer_at(
  timer: &TimerState,
  now_epoch_ms: i64,
  utc_offset_minutes: i32,
) -> EvaluatedTimer {
  if timer.kind == TimerKind::Clock {
    return EvaluatedTimer {
      display_ms: now_epoch_ms as f64,
      is_done: false,
      is_overrun: false,
      should_blink_zero: false,
    };
  }
  let raw = compute_raw_timer_ms(timer, now_epoch_ms, utc_offset_minutes);
  if timer.kind == TimerKind::Elapsed {
    let is_over = matches!(timer.elapsed_threshold_ms, Some(t) if t > 0.0 && raw >= t);
    return EvaluatedTimer {
      display_ms: raw,
      is_done: false,
      is_overrun: is_over,
      should_blink_zero: is_over && timer.status == TimerStatus::Running,
    };
  }
  let reached_zero =
    timer.status == TimerStatus::Done || (timer.status == TimerStatus::Running && raw <= 0.0);
  if raw < 0.0 && timer.allow_overrun == Some(true) {
    return EvaluatedTimer {
      display_ms: raw,
      is_done: false,
      is_overrun: true,
      should_blink_zero: false,
    };
  }
  if reached_zero {
    return EvaluatedTimer {
      display_ms: 0.0,
      is_done: true,
      is_overrun: false,
      should_blink_zero: true,
    };
  }
  EvaluatedTimer {
    display_ms: raw.max(0.0),
    is_done: false,
    is_overrun: false,
    should_blink_zero: false,
  }
}

/// How the system writes the time of day.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClockStyle {
  /// Clocks set to "Auto" show 12 hours.
  pub uses_12h: bool,
  /// Between hours, minutes and seconds: `:`, or `.` as in Indonesian.
  pub separator: char,
}

impl ClockStyle {
  /// `03:05:09 PM`
  pub const H12: Self = Self {
    uses_12h: true,
    separator: ':',
  };
  /// `15:05:09`
  pub const H24: Self = Self {
    uses_12h: false,
    separator: ':',
  };
}

impl Default for ClockStyle {
  /// 12 hours: what React shows without a known locale (`en-US`).
  fn default() -> Self {
    Self::H12
  }
}

/// `HH:MM:SS` (24h) or `hh:MM:SS AM/PM` (12h) for the local time at `now_epoch_ms`; `Auto` follows `style`.
#[must_use]
pub fn format_local_clock(
  now_epoch_ms: i64,
  utc_offset_minutes: i32,
  clock_format: ClockFormat,
  style: ClockStyle,
) -> String {
  let offset_ms = i64::from(utc_offset_minutes) * 60_000;
  let local_secs = (now_epoch_ms + offset_ms)
    .div_euclid(1000)
    .rem_euclid(86_400);
  let hours = local_secs / 3600;
  let minutes = (local_secs % 3600) / 60;
  let seconds = local_secs % 60;
  let use_12h = match clock_format {
    ClockFormat::H12 => true,
    ClockFormat::H24 => false,
    ClockFormat::Auto => style.uses_12h,
  };
  let sep = style.separator;
  if use_12h {
    let h12 = if hours % 12 == 0 { 12 } else { hours % 12 };
    let suffix = if hours >= 12 { "PM" } else { "AM" };
    format!("{h12:02}{sep}{minutes:02}{sep}{seconds:02} {suffix}")
  } else {
    format!("{hours:02}{sep}{minutes:02}{sep}{seconds:02}")
  }
}

/// Display text and flags for any timer at `now_epoch_ms`.
#[must_use]
pub fn format_timer_clock(
  timer: &TimerState,
  now_epoch_ms: i64,
  utc_offset_minutes: i32,
  style: ClockStyle,
) -> FormattedTimerDisplay {
  if timer.kind == TimerKind::Clock {
    let fmt = timer.clock_format.unwrap_or(ClockFormat::Auto);
    return FormattedTimerDisplay {
      text: format_local_clock(now_epoch_ms, utc_offset_minutes, fmt, style),
      is_overrun: false,
      is_done: false,
      is_running: true,
      is_blinking: false,
    };
  }
  let evaluated = evaluate_timer_at(timer, now_epoch_ms, utc_offset_minutes);
  if evaluated.is_done
    && let Some(end) = timer.end_message.as_deref().map(js_trim)
    && !end.is_empty()
  {
    return FormattedTimerDisplay {
      text: end.to_string(),
      is_overrun: false,
      is_done: true,
      is_running: false,
      is_blinking: false,
    };
  }
  let base = format_duration_ms(evaluated.display_ms as i64);
  let show_minus = evaluated.is_overrun && timer.kind != TimerKind::Elapsed;
  let is_running = timer.status == TimerStatus::Running && !evaluated.is_done;
  FormattedTimerDisplay {
    text: if show_minus { format!("-{base}") } else { base },
    is_overrun: evaluated.is_overrun,
    is_done: evaluated.is_done,
    is_running,
    // A finished countdown blinks too (D38); React only blinks a late elapsed timer.
    is_blinking: evaluated.should_blink_zero,
  }
}

/// Start or resume a timer anchored at `now_epoch_ms`.
#[must_use]
pub fn start_timer(timer: &TimerState, now_epoch_ms: i64, utc_offset_minutes: i32) -> TimerState {
  let mut next = timer.clone();
  match timer.kind {
    TimerKind::Clock => {
      next.status = TimerStatus::Running;
    }
    TimerKind::CountdownTo => {
      let resolved = timer
        .target_time_text
        .as_deref()
        .filter(|text| !text.is_empty())
        .and_then(|text| resolve_target_epoch_ms(text, now_epoch_ms, utc_offset_minutes));
      let target = timer
        .target_epoch_ms
        .or(resolved)
        .unwrap_or(now_epoch_ms + DEFAULT_COUNTDOWN_MS as i64);
      next.status = TimerStatus::Running;
      next.started_at_epoch_ms = Some(now_epoch_ms);
      next.target_epoch_ms = Some(target);
      next.paused_remaining_ms = None;
    }
    TimerKind::Elapsed => {
      next.status = TimerStatus::Running;
      next.started_at_epoch_ms = Some(now_epoch_ms);
      next.paused_remaining_ms = Some(timer.paused_remaining_ms.unwrap_or(0.0));
    }
    TimerKind::Countdown => {
      // A finished countdown (remaining <= 0) restarts from its full duration.
      let current = timer
        .paused_remaining_ms
        .or(timer.duration_ms)
        .unwrap_or(DEFAULT_COUNTDOWN_MS);
      let starting = if current <= 0.0 {
        timer.duration_ms.unwrap_or(DEFAULT_COUNTDOWN_MS)
      } else {
        current
      };
      next.status = TimerStatus::Running;
      next.started_at_epoch_ms = Some(now_epoch_ms);
      next.paused_remaining_ms = Some(starting);
    }
  }
  next
}

/// Pause a running timer, saving remaining (or elapsed) milliseconds.
#[must_use]
pub fn pause_timer(timer: &TimerState, now_epoch_ms: i64, utc_offset_minutes: i32) -> TimerState {
  if timer.kind == TimerKind::Clock || timer.status != TimerStatus::Running {
    return timer.clone();
  }
  let raw = compute_raw_timer_ms(timer, now_epoch_ms, utc_offset_minutes);
  let saved = if timer.allow_overrun == Some(true) {
    raw
  } else {
    raw.max(0.0)
  };
  let mut next = timer.clone();
  next.status = TimerStatus::Paused;
  next.started_at_epoch_ms = None;
  next.paused_remaining_ms = Some(saved);
  next
}

/// Pause when running, otherwise start.
#[must_use]
pub fn toggle_timer_start_pause(
  timer: &TimerState,
  now_epoch_ms: i64,
  utc_offset_minutes: i32,
) -> TimerState {
  if timer.status == TimerStatus::Running {
    pause_timer(timer, now_epoch_ms, utc_offset_minutes)
  } else {
    start_timer(timer, now_epoch_ms, utc_offset_minutes)
  }
}

/// Reset to the idle starting state (countdown: its duration; elapsed: 0; clock keeps running).
#[must_use]
pub fn reset_timer(timer: &TimerState) -> TimerState {
  let mut next = timer.clone();
  match timer.kind {
    TimerKind::Clock => {
      next.status = TimerStatus::Running;
    }
    TimerKind::Elapsed => {
      next.status = TimerStatus::Idle;
      next.started_at_epoch_ms = None;
      next.paused_remaining_ms = Some(0.0);
    }
    TimerKind::CountdownTo => {
      next.status = TimerStatus::Idle;
      next.started_at_epoch_ms = None;
      next.paused_remaining_ms = None;
    }
    TimerKind::Countdown => {
      next.status = TimerStatus::Idle;
      next.started_at_epoch_ms = None;
      next.paused_remaining_ms = Some(timer.duration_ms.unwrap_or(DEFAULT_COUNTDOWN_MS));
    }
  }
  next
}

/// Add `delta_ms` (may be negative) to a timer while running, paused or idle.
#[must_use]
pub fn nudge_timer(
  timer: &TimerState,
  delta_ms: i64,
  now_epoch_ms: i64,
  utc_offset_minutes: i32,
) -> TimerState {
  match timer.kind {
    TimerKind::Clock => timer.clone(),
    TimerKind::CountdownTo => {
      let base_target = timer
        .target_epoch_ms
        .or_else(|| {
          timer
            .target_time_text
            .as_deref()
            .filter(|text| !text.is_empty())
            .and_then(|text| resolve_target_epoch_ms(text, now_epoch_ms, utc_offset_minutes))
        })
        .unwrap_or(now_epoch_ms);
      let mut next = timer.clone();
      next.target_epoch_ms = Some(base_target + delta_ms);
      if timer.status == TimerStatus::Paused {
        let paused = timer.paused_remaining_ms.unwrap_or(0.0);
        next.paused_remaining_ms = Some((paused + delta_ms as f64).max(0.0));
      }
      next
    }
    TimerKind::Elapsed => {
      let current = compute_raw_timer_ms(timer, now_epoch_ms, utc_offset_minutes);
      let mut next = timer.clone();
      if timer.status == TimerStatus::Running {
        next.started_at_epoch_ms = Some(now_epoch_ms);
      }
      next.paused_remaining_ms = Some((current + delta_ms as f64).max(0.0));
      next
    }
    TimerKind::Countdown => {
      let current = compute_raw_timer_ms(timer, now_epoch_ms, utc_offset_minutes);
      let next_remaining = (current + delta_ms as f64).max(0.0);
      let mut next = timer.clone();
      if timer.status == TimerStatus::Running {
        next.started_at_epoch_ms = Some(now_epoch_ms);
      } else {
        let duration = timer.duration_ms.unwrap_or(DEFAULT_COUNTDOWN_MS);
        next.duration_ms = Some((duration + delta_ms as f64).max(0.0));
      }
      next.paused_remaining_ms = Some(next_remaining);
      next
    }
  }
}

/// Set a countdown's length (rounded, never below 0); a running timer re-anchors at `now_epoch_ms`.
#[must_use]
pub fn set_timer_duration_ms(
  timer: &TimerState,
  duration_ms: f64,
  now_epoch_ms: i64,
) -> TimerState {
  let safe = duration_ms.round().max(0.0);
  let mut next = timer.clone();
  next.duration_ms = Some(safe);
  next.paused_remaining_ms = Some(safe);
  if timer.status == TimerStatus::Running {
    next.started_at_epoch_ms = Some(now_epoch_ms);
  }
  if timer.status == TimerStatus::Done {
    next.status = TimerStatus::Idle;
  }
  next
}

/// Normalize a clock text to `HH:MM` (24 h); seconds are ignored; `None` if it does not parse.
fn normalize_time_text_24(time_text: &str) -> Option<String> {
  let re = TIME_TEXT_RE.as_ref()?;
  let caps = re.captures(js_trim(time_text))?;
  let mut hours: i64 = caps.get(1)?.as_str().parse().ok()?;
  let minutes: i64 = caps.get(2)?.as_str().parse().ok()?;
  if minutes > 59 {
    return None;
  }
  match caps.get(4).map(|m| m.as_str().to_ascii_lowercase()) {
    Some(meridiem) => {
      if !(1..=12).contains(&hours) {
        return None;
      }
      hours = if meridiem == "am" {
        if hours == 12 { 0 } else { hours }
      } else if hours == 12 {
        12
      } else {
        hours + 12
      };
    }
    None => {
      if hours > 23 {
        return None;
      }
    }
  }
  Some(format!("{hours:02}:{minutes:02}"))
}

/// Make the timer a `countdownTo` with the given wall-clock text and resolve its target.
#[must_use]
pub fn set_timer_target_time(
  timer: &TimerState,
  time_text: &str,
  now_epoch_ms: i64,
  utc_offset_minutes: i32,
) -> TimerState {
  let resolved = resolve_target_epoch_ms(time_text, now_epoch_ms, utc_offset_minutes);
  let normalized =
    normalize_time_text_24(time_text).unwrap_or_else(|| js_trim(time_text).to_string());
  let mut next = timer.clone();
  next.kind = TimerKind::CountdownTo;
  next.target_time_text = Some(normalized);
  if let Some(target) = resolved {
    next.target_epoch_ms = Some(target);
  }
  next.paused_remaining_ms = None;
  next
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
  use super::*;

  #[test]
  fn jsws_timers_target() {
    let now = 1_767_258_000_000;
    assert_eq!(resolve_target_epoch_ms("10:30\u{85}am", now, 0), None);
    assert_eq!(
      resolve_target_epoch_ms("10:30\u{feff}am", now, 0),
      Some(1_767_263_400_000)
    );
    assert_eq!(
      resolve_target_epoch_ms("10:30\u{feff}pm", now, 0),
      Some(1_767_306_600_000)
    );
    assert_eq!(
      resolve_target_epoch_ms("10:30 pm", now, 0),
      Some(1_767_306_600_000)
    );
  }

  #[test]
  fn parse_accepts_valid_forms() {
    assert_eq!(parse_duration_input("05:00"), Some(300000));
    assert_eq!(parse_duration_input("1:02:30"), Some(3750000));
    assert_eq!(parse_duration_input("10"), Some(600000));
    assert_eq!(parse_duration_input("0"), Some(0));
    assert_eq!(parse_duration_input("00:00"), Some(0));
    assert_eq!(parse_duration_input("5:59"), Some(359000));
    assert_eq!(parse_duration_input("1:59:59"), Some(7199000));
    assert_eq!(parse_duration_input("0:0:0"), Some(0));
    assert_eq!(parse_duration_input("100"), Some(6000000));
    assert_eq!(parse_duration_input("12:5"), Some(725000));
    assert_eq!(parse_duration_input(" 2 : 05 "), Some(125000));
  }

  #[test]
  fn parse_rejects_invalid_forms() {
    let cases = [
      "bad", "", "  ", "5:60", "1:60:00", "1:2:3:4", "7:", ":30", "-5", "1.5", "99:99", "\u{663}",
    ];
    for case in cases {
      assert_eq!(parse_duration_input(case), None, "input {case:?}");
    }
  }

  #[test]
  fn format_shows_minutes_and_seconds() {
    assert_eq!(format_duration_ms(0), "00:00");
    assert_eq!(format_duration_ms(999), "00:00");
    assert_eq!(format_duration_ms(1000), "00:01");
    assert_eq!(format_duration_ms(59000), "00:59");
    assert_eq!(format_duration_ms(60000), "01:00");
    assert_eq!(format_duration_ms(61500), "01:01");
    assert_eq!(format_duration_ms(3599999), "59:59");
  }

  #[test]
  fn format_shows_hours_and_ignores_sign() {
    assert_eq!(format_duration_ms(3600000), "01:00:00");
    assert_eq!(format_duration_ms(3661000), "01:01:01");
    assert_eq!(format_duration_ms(36000000), "10:00:00");
    assert_eq!(format_duration_ms(359999000), "99:59:59");
    assert_eq!(format_duration_ms(-5000), "00:05");
    assert_eq!(format_duration_ms(-3661000), "01:01:01");
    assert_eq!(format_duration_ms(-999), "00:00");
    assert_eq!(format_duration_ms(1000000000000), "277777:46:40");
  }

  /// Any fixed instant (React tests use the same value).
  const T0: i64 = 1_700_000_000_000;
  /// 2026-12-14 09:00:00 UTC.
  const NINE_AM: i64 = 1_797_238_800_000;

  fn running_countdown(started_at: i64) -> TimerState {
    TimerState {
      status: TimerStatus::Running,
      started_at_epoch_ms: Some(started_at),
      ..create_default_timers()[0].clone()
    }
  }

  fn text_at(timer: &TimerState, now: i64) -> String {
    format_timer_clock(timer, now, 0, ClockStyle::H24).text
  }

  #[test]
  fn eval_default_timers_match_react() {
    let timers = create_default_timers();
    let kinds: Vec<TimerKind> = timers.iter().map(|t| t.kind).collect();
    assert_eq!(
      kinds,
      [
        TimerKind::Countdown,
        TimerKind::CountdownTo,
        TimerKind::Elapsed,
        TimerKind::Clock
      ]
    );
    assert_eq!(timers[0].duration_ms, Some(300_000.0));
    assert!(timers[0].show_on_stage);
    assert!(!timers[0].show_on_output);
    let expected: Vec<TimerState> = serde_json::from_str(
      r#"[{"id":"timer-countdown","label":"Pre-Service","kind":"countdown","status":"idle","durationMs":300000,"pausedRemainingMs":300000,"showOnOutput":false,"showOnStage":true,"allowOverrun":false,"position":"top-right"},{"id":"timer-countdown-to","label":"Start 10:00","kind":"countdownTo","status":"idle","targetTimeText":"10:00","showOnOutput":false,"showOnStage":true,"allowOverrun":false,"position":"top-right"},{"id":"timer-elapsed","label":"Sermon","kind":"elapsed","status":"idle","pausedRemainingMs":0,"showOnOutput":false,"showOnStage":true,"position":"top-right"},{"id":"timer-clock","label":"System Clock","kind":"clock","status":"running","showOnOutput":false,"showOnStage":true,"clockFormat":"auto","position":"top-right"}]"#,
    )
    .unwrap();
    assert_eq!(timers, expected);
  }

  #[test]
  fn eval_countdown_holds_zero_or_overruns() {
    let running = running_countdown(T0);
    let mid = evaluate_timer_at(&running, T0 + 90_000, 0);
    assert_eq!(mid.display_ms, 210_000.0);
    assert!(!mid.is_done && !mid.is_overrun);
    assert_eq!(text_at(&running, T0 + 90_000), "03:30");

    let paused = TimerState {
      status: TimerStatus::Paused,
      started_at_epoch_ms: None,
      paused_remaining_ms: Some(210_000.0),
      ..running.clone()
    };
    assert_eq!(text_at(&paused, T0 + 500_000), "03:30");

    let resumed = TimerState {
      status: TimerStatus::Running,
      started_at_epoch_ms: Some(T0 + 200_000),
      paused_remaining_ms: Some(210_000.0),
      ..paused.clone()
    };
    let at_zero = evaluate_timer_at(&resumed, T0 + 420_000, 0);
    assert_eq!(at_zero.display_ms, 0.0);
    assert!(at_zero.is_done && at_zero.should_blink_zero && !at_zero.is_overrun);
    assert_eq!(text_at(&resumed, T0 + 420_000), "00:00");
    let blinks = |timer: &TimerState, now: i64| {
      let shown = format_timer_clock(timer, now, 0, ClockStyle::H24);
      (shown.text, shown.is_blinking)
    };
    assert_eq!(blinks(&resumed, T0 + 409_000), ("00:01".to_string(), false));
    assert_eq!(blinks(&resumed, T0 + 420_000), ("00:00".to_string(), true));
    let paused_at_zero = pause_timer(&resumed, T0 + 420_000, 0);
    assert_eq!(
      blinks(&paused_at_zero, T0 + 430_000),
      ("00:00".to_string(), false)
    );

    let overrun = TimerState {
      allow_overrun: Some(true),
      ..resumed
    };
    let over = evaluate_timer_at(&overrun, T0 + 420_000, 0);
    assert!(over.is_overrun && !over.is_done);
    assert_eq!(over.display_ms, -10_000.0);
    assert_eq!(text_at(&overrun, T0 + 420_000), "-00:10");

    let finished = TimerState {
      status: TimerStatus::Done,
      end_message: Some("  Go!  ".to_string()),
      ..running
    };
    let shown = format_timer_clock(&finished, T0, 0, ClockStyle::H24);
    assert_eq!(shown.text, "Go!");
    assert!(shown.is_done && !shown.is_running && !shown.is_blinking);
  }

  #[test]
  fn eval_elapsed_threshold_flags_overrun_and_blink() {
    let base = TimerState {
      elapsed_threshold_ms: Some(1_800_000.0),
      ..create_default_timers()[2].clone()
    };
    let running = TimerState {
      status: TimerStatus::Running,
      started_at_epoch_ms: Some(T0),
      ..base
    };
    let before = format_timer_clock(&running, T0 + 29 * 60_000 + 59_000, 0, ClockStyle::H24);
    assert_eq!(before.text, "29:59");
    assert!(!before.is_overrun && !before.is_blinking);

    let over = format_timer_clock(&running, T0 + 30 * 60_000 + 5_000, 0, ClockStyle::H24);
    assert_eq!(over.text, "30:05");
    assert!(over.is_overrun && over.is_blinking && over.is_running);

    let paused = TimerState {
      status: TimerStatus::Paused,
      started_at_epoch_ms: None,
      paused_remaining_ms: Some(1_805_000.0),
      ..running.clone()
    };
    let shown = format_timer_clock(&paused, T0 + 40 * 60_000, 0, ClockStyle::H24);
    assert_eq!(shown.text, "30:05");
    assert!(shown.is_overrun && !shown.is_blinking);

    let no_limit = TimerState {
      status: TimerStatus::Running,
      started_at_epoch_ms: Some(T0),
      ..create_default_timers()[2].clone()
    };
    assert!(!format_timer_clock(&no_limit, T0 + 90 * 60_000, 0, ClockStyle::H24).is_overrun);
  }

  #[test]
  fn eval_count_down_to_uses_target_then_text() {
    let idle = TimerState {
      target_epoch_ms: Some(NINE_AM + 5_400_000),
      target_time_text: Some("10:30".to_string()),
      ..create_default_timers()[1].clone()
    };
    assert_eq!(text_at(&idle, NINE_AM), "01:30:00");
    let from_text = create_default_timers()[1].clone();
    assert_eq!(text_at(&from_text, NINE_AM), "01:00:00");
    let paused = TimerState {
      status: TimerStatus::Paused,
      paused_remaining_ms: Some(65_000.0),
      ..idle
    };
    assert_eq!(text_at(&paused, NINE_AM), "01:05");
    let blank = TimerState {
      target_time_text: Some(String::new()),
      ..from_text
    };
    assert_eq!(text_at(&blank, NINE_AM), "00:00");
  }

  #[test]
  fn eval_resolve_target_matches_react() {
    // (text, expected target minus now) for now = 09:00 local; same in UTC and UTC+7
    let rows: [(&str, Option<i64>); 20] = [
      ("10:30", Some(5_400_000)),
      ("08:00", Some(82_800_000)),
      ("10:30 AM", Some(5_400_000)),
      ("09:00", Some(0)),
      ("9:00:30", Some(30_000)),
      ("12:00 AM", Some(54_000_000)),
      ("12:00 PM", Some(10_800_000)),
      ("12:30pm", Some(12_600_000)),
      ("1:05 PM", Some(14_700_000)),
      ("0:30 AM", None),
      ("13:00 PM", None),
      ("25:00", None),
      ("10:60", None),
      ("10:30:61", None),
      ("abc", None),
      ("", None),
      ("23:59:59", Some(53_999_000)),
      ("00:00", Some(54_000_000)),
      (" 7:15 ", Some(80_100_000)),
      ("10:30:15 pm", Some(48_615_000)),
    ];
    let jakarta_now = NINE_AM - 7 * 3_600_000;
    for (text, expected) in rows {
      assert_eq!(
        resolve_target_epoch_ms(text, NINE_AM, 0).map(|t| t - NINE_AM),
        expected,
        "utc {text:?}"
      );
      assert_eq!(
        resolve_target_epoch_ms(text, jakarta_now, 420).map(|t| t - jakarta_now),
        expected,
        "jakarta {text:?}"
      );
    }
    // local date differs from the UTC date: Jakarta 03:00 on the next day
    let late = 1_797_278_400_000;
    for (text, expected) in [
      ("02:00", 82_800_000),
      ("03:00", 0),
      ("03:00:01", 1_000),
      ("10:00", 25_200_000),
    ] {
      assert_eq!(
        resolve_target_epoch_ms(text, late, 420).map(|t| t - late),
        Some(expected),
        "late {text:?}"
      );
    }
    // negative offset: New York 22:00 the evening before
    let new_york_now = 1_797_217_200_000;
    for (text, expected) in [
      ("22:00", 0),
      ("21:59", 86_340_000),
      ("23:30", 5_400_000),
      ("00:15", 8_100_000),
    ] {
      assert_eq!(
        resolve_target_epoch_ms(text, new_york_now, -300).map(|t| t - new_york_now),
        Some(expected),
        "new york {text:?}"
      );
    }
  }

  #[test]
  fn eval_system_clock_formats_match_react() {
    let clock = create_default_timers()[3].clone();
    let at = |h: i64, m: i64, s: i64| NINE_AM + ((h - 9) * 3600 + m * 60 + s) * 1000;
    let with = |format: ClockFormat| TimerState {
      clock_format: Some(format),
      ..clock.clone()
    };
    // (hour, minute, second, 24h text, 12h text)
    let rows = [
      (15, 5, 9, "15:05:09", "03:05:09 PM"),
      (0, 5, 9, "00:05:09", "12:05:09 AM"),
      (12, 0, 0, "12:00:00", "12:00:00 PM"),
      (9, 0, 0, "09:00:00", "09:00:00 AM"),
      (23, 59, 59, "23:59:59", "11:59:59 PM"),
    ];
    for (h, m, s, text_24, text_12) in rows {
      let now = at(h, m, s);
      assert_eq!(
        format_timer_clock(&with(ClockFormat::H24), now, 0, ClockStyle::H12).text,
        text_24
      );
      assert_eq!(
        format_timer_clock(&with(ClockFormat::H12), now, 0, ClockStyle::H24).text,
        text_12
      );
      assert_eq!(
        format_timer_clock(&with(ClockFormat::Auto), now, 0, ClockStyle::H12).text,
        text_12
      );
      assert_eq!(
        format_timer_clock(&with(ClockFormat::Auto), now, 0, ClockStyle::H24).text,
        text_24
      );
    }
    let shown = format_timer_clock(&with(ClockFormat::H24), at(15, 5, 9), 0, ClockStyle::H24);
    assert!(shown.is_running && !shown.is_done && !shown.is_overrun && !shown.is_blinking);
    assert_eq!(evaluate_timer_at(&clock, T0, 0).display_ms, T0 as f64);
    // UTC+7: 08:05:09 UTC is 15:05:09 local
    assert_eq!(
      format_local_clock(at(8, 5, 9), 420, ClockFormat::H24, ClockStyle::H24),
      "15:05:09"
    );
    assert_eq!(
      format_local_clock(at(8, 5, 9), 420, ClockFormat::H12, ClockStyle::H24),
      "03:05:09 PM"
    );
  }

  /// Texts from React `formatLocaleClock` in node for `en-US`, `id-ID` and `de-DE` at UTC+7.
  #[test]
  fn clock_follows_the_style_of_the_system() {
    let dots = ClockStyle {
      uses_12h: false,
      separator: '.',
    };
    let rows = [
      (ClockStyle::H12, ["01:30:05 PM", "01:30:05 PM", "13:30:05"]),
      (dots, ["13.30.05", "01.30.05 PM", "13.30.05"]),
      (ClockStyle::H24, ["13:30:05", "01:30:05 PM", "13:30:05"]),
    ];
    for (style, texts) in rows {
      let formats = [ClockFormat::Auto, ClockFormat::H12, ClockFormat::H24];
      let got = formats.map(|format| format_local_clock(1_766_730_605_000, 420, format, style));
      assert_eq!(got, texts, "{style:?}");
    }
  }

  /// A timer operation under test.
  type Op = fn(&TimerState) -> TimerState;

  /// Run each (name, input timer JSON, operation, expected timer JSON) case.
  fn run_cases(cases: Vec<(&str, &str, Op, &str)>) {
    for (name, input, op, expected) in cases {
      let timer: TimerState = serde_json::from_str(input).unwrap();
      let want: TimerState = serde_json::from_str(expected).unwrap();
      assert_eq!(op(&timer), want, "case {name}");
    }
  }

  #[test]
  fn action_start_pause_toggle_reset_match_react_json() {
    // JSON in and out is what React's functions give for the same call (TZ=UTC, offset 0).
    run_cases(vec![
      (
        "start_countdown",
        r#"{"id":"timer-countdown","label":"Pre-Service","kind":"countdown","status":"idle","durationMs":300000,"pausedRemainingMs":300000,"showOnOutput":false,"showOnStage":true,"allowOverrun":false,"position":"top-right"}"#,
        |t| start_timer(t, 1700000000000, 0),
        r#"{"id":"timer-countdown","label":"Pre-Service","kind":"countdown","status":"running","durationMs":300000,"pausedRemainingMs":300000,"showOnOutput":false,"showOnStage":true,"allowOverrun":false,"position":"top-right","startedAtEpochMs":1700000000000}"#,
      ),
      (
        "start_countdown_finished_restarts_full",
        r#"{"id":"timer-countdown","label":"Pre-Service","kind":"countdown","status":"idle","durationMs":300000,"pausedRemainingMs":0,"showOnOutput":false,"showOnStage":true,"allowOverrun":false,"position":"top-right"}"#,
        |t| start_timer(t, 1700000000000, 0),
        r#"{"id":"timer-countdown","label":"Pre-Service","kind":"countdown","status":"running","durationMs":300000,"pausedRemainingMs":300000,"showOnOutput":false,"showOnStage":true,"allowOverrun":false,"position":"top-right","startedAtEpochMs":1700000000000}"#,
      ),
      (
        "start_countdown_no_duration_uses_default",
        r#"{"id":"timer-countdown","label":"Pre-Service","kind":"countdown","status":"idle","showOnOutput":false,"showOnStage":true,"allowOverrun":false,"position":"top-right"}"#,
        |t| start_timer(t, 1700000000000, 0),
        r#"{"id":"timer-countdown","label":"Pre-Service","kind":"countdown","status":"running","pausedRemainingMs":300000,"showOnOutput":false,"showOnStage":true,"allowOverrun":false,"position":"top-right","startedAtEpochMs":1700000000000}"#,
      ),
      (
        "start_elapsed",
        r#"{"id":"timer-elapsed","label":"Sermon","kind":"elapsed","status":"idle","pausedRemainingMs":0,"showOnOutput":false,"showOnStage":true,"position":"top-right"}"#,
        |t| start_timer(t, 1700000000000, 0),
        r#"{"id":"timer-elapsed","label":"Sermon","kind":"elapsed","status":"running","pausedRemainingMs":0,"showOnOutput":false,"showOnStage":true,"position":"top-right","startedAtEpochMs":1700000000000}"#,
      ),
      (
        "start_elapsed_keeps_paused_ms",
        r#"{"id":"timer-elapsed","label":"Sermon","kind":"elapsed","status":"paused","pausedRemainingMs":5000,"showOnOutput":false,"showOnStage":true,"position":"top-right"}"#,
        |t| start_timer(t, 1700000000000, 0),
        r#"{"id":"timer-elapsed","label":"Sermon","kind":"elapsed","status":"running","pausedRemainingMs":5000,"showOnOutput":false,"showOnStage":true,"position":"top-right","startedAtEpochMs":1700000000000}"#,
      ),
      (
        "start_count_down_to_resolves_text",
        r#"{"id":"timer-countdown-to","label":"Start 10:00","kind":"countdownTo","status":"idle","targetTimeText":"10:00","showOnOutput":false,"showOnStage":true,"allowOverrun":false,"position":"top-right"}"#,
        |t| start_timer(t, 1797238800000, 0),
        r#"{"id":"timer-countdown-to","label":"Start 10:00","kind":"countdownTo","status":"running","targetTimeText":"10:00","showOnOutput":false,"showOnStage":true,"allowOverrun":false,"position":"top-right","startedAtEpochMs":1797238800000,"targetEpochMs":1797242400000}"#,
      ),
      (
        "start_count_down_to_keeps_target",
        r#"{"id":"timer-countdown-to","label":"Start 10:00","kind":"countdownTo","status":"idle","targetTimeText":"10:00","showOnOutput":false,"showOnStage":true,"allowOverrun":false,"position":"top-right","targetEpochMs":1797238801234}"#,
        |t| start_timer(t, 1797238800000, 0),
        r#"{"id":"timer-countdown-to","label":"Start 10:00","kind":"countdownTo","status":"running","targetTimeText":"10:00","showOnOutput":false,"showOnStage":true,"allowOverrun":false,"position":"top-right","targetEpochMs":1797238801234,"startedAtEpochMs":1797238800000}"#,
      ),
      (
        "start_count_down_to_without_text_adds_five_minutes",
        r#"{"id":"timer-countdown-to","label":"Start 10:00","kind":"countdownTo","status":"idle","targetTimeText":"","showOnOutput":false,"showOnStage":true,"allowOverrun":false,"position":"top-right"}"#,
        |t| start_timer(t, 1797238800000, 0),
        r#"{"id":"timer-countdown-to","label":"Start 10:00","kind":"countdownTo","status":"running","targetTimeText":"","showOnOutput":false,"showOnStage":true,"allowOverrun":false,"position":"top-right","startedAtEpochMs":1797238800000,"targetEpochMs":1797239100000}"#,
      ),
      (
        "start_clock",
        r#"{"id":"timer-clock","label":"System Clock","kind":"clock","status":"idle","showOnOutput":false,"showOnStage":true,"clockFormat":"auto","position":"top-right"}"#,
        |t| start_timer(t, 1700000000000, 0),
        r#"{"id":"timer-clock","label":"System Clock","kind":"clock","status":"running","showOnOutput":false,"showOnStage":true,"clockFormat":"auto","position":"top-right"}"#,
      ),
      (
        "pause_countdown",
        r#"{"id":"timer-countdown","label":"Pre-Service","kind":"countdown","status":"running","durationMs":300000,"pausedRemainingMs":300000,"showOnOutput":false,"showOnStage":true,"allowOverrun":false,"position":"top-right","startedAtEpochMs":1700000000000}"#,
        |t| pause_timer(t, 1700000090000, 0),
        r#"{"id":"timer-countdown","label":"Pre-Service","kind":"countdown","status":"paused","durationMs":300000,"pausedRemainingMs":210000,"showOnOutput":false,"showOnStage":true,"allowOverrun":false,"position":"top-right"}"#,
      ),
      (
        "pause_overrun_allowed_goes_negative",
        r#"{"id":"timer-countdown","label":"Pre-Service","kind":"countdown","status":"running","durationMs":300000,"pausedRemainingMs":300000,"showOnOutput":false,"showOnStage":true,"allowOverrun":true,"position":"top-right","startedAtEpochMs":1700000000000}"#,
        |t| pause_timer(t, 1700000310000, 0),
        r#"{"id":"timer-countdown","label":"Pre-Service","kind":"countdown","status":"paused","durationMs":300000,"pausedRemainingMs":-10000,"showOnOutput":false,"showOnStage":true,"allowOverrun":true,"position":"top-right"}"#,
      ),
      (
        "pause_overrun_not_allowed_clamps_zero",
        r#"{"id":"timer-countdown","label":"Pre-Service","kind":"countdown","status":"running","durationMs":300000,"pausedRemainingMs":300000,"showOnOutput":false,"showOnStage":true,"allowOverrun":false,"position":"top-right","startedAtEpochMs":1700000000000}"#,
        |t| pause_timer(t, 1700000310000, 0),
        r#"{"id":"timer-countdown","label":"Pre-Service","kind":"countdown","status":"paused","durationMs":300000,"pausedRemainingMs":0,"showOnOutput":false,"showOnStage":true,"allowOverrun":false,"position":"top-right"}"#,
      ),
      (
        "pause_idle_is_unchanged",
        r#"{"id":"timer-countdown","label":"Pre-Service","kind":"countdown","status":"idle","durationMs":300000,"pausedRemainingMs":300000,"showOnOutput":false,"showOnStage":true,"allowOverrun":false,"position":"top-right"}"#,
        |t| pause_timer(t, 1700000000000, 0),
        r#"{"id":"timer-countdown","label":"Pre-Service","kind":"countdown","status":"idle","durationMs":300000,"pausedRemainingMs":300000,"showOnOutput":false,"showOnStage":true,"allowOverrun":false,"position":"top-right"}"#,
      ),
      (
        "pause_clock_is_unchanged",
        r#"{"id":"timer-clock","label":"System Clock","kind":"clock","status":"running","showOnOutput":false,"showOnStage":true,"clockFormat":"auto","position":"top-right"}"#,
        |t| pause_timer(t, 1700000000000, 0),
        r#"{"id":"timer-clock","label":"System Clock","kind":"clock","status":"running","showOnOutput":false,"showOnStage":true,"clockFormat":"auto","position":"top-right"}"#,
      ),
      (
        "pause_elapsed",
        r#"{"id":"timer-elapsed","label":"Sermon","kind":"elapsed","status":"running","pausedRemainingMs":0,"showOnOutput":false,"showOnStage":true,"position":"top-right","startedAtEpochMs":1700000000000}"#,
        |t| pause_timer(t, 1700000078000, 0),
        r#"{"id":"timer-elapsed","label":"Sermon","kind":"elapsed","status":"paused","pausedRemainingMs":78000,"showOnOutput":false,"showOnStage":true,"position":"top-right"}"#,
      ),
      (
        "pause_count_down_to",
        r#"{"id":"timer-countdown-to","label":"Start 10:00","kind":"countdownTo","status":"running","targetTimeText":"10:00","showOnOutput":false,"showOnStage":true,"allowOverrun":false,"position":"top-right","startedAtEpochMs":1797238800000,"targetEpochMs":1797244200000}"#,
        |t| pause_timer(t, 1797238801000, 0),
        r#"{"id":"timer-countdown-to","label":"Start 10:00","kind":"countdownTo","status":"paused","targetTimeText":"10:00","showOnOutput":false,"showOnStage":true,"allowOverrun":false,"position":"top-right","targetEpochMs":1797244200000,"pausedRemainingMs":5399000}"#,
      ),
      (
        "toggle_running_pauses",
        r#"{"id":"timer-countdown","label":"Pre-Service","kind":"countdown","status":"running","durationMs":300000,"pausedRemainingMs":300000,"showOnOutput":false,"showOnStage":true,"allowOverrun":false,"position":"top-right","startedAtEpochMs":1700000000000}"#,
        |t| toggle_timer_start_pause(t, 1700000090000, 0),
        r#"{"id":"timer-countdown","label":"Pre-Service","kind":"countdown","status":"paused","durationMs":300000,"pausedRemainingMs":210000,"showOnOutput":false,"showOnStage":true,"allowOverrun":false,"position":"top-right"}"#,
      ),
      (
        "toggle_paused_resumes",
        r#"{"id":"timer-countdown","label":"Pre-Service","kind":"countdown","status":"paused","durationMs":300000,"pausedRemainingMs":210000,"showOnOutput":false,"showOnStage":true,"allowOverrun":false,"position":"top-right"}"#,
        |t| toggle_timer_start_pause(t, 1700000200000, 0),
        r#"{"id":"timer-countdown","label":"Pre-Service","kind":"countdown","status":"running","durationMs":300000,"pausedRemainingMs":210000,"showOnOutput":false,"showOnStage":true,"allowOverrun":false,"position":"top-right","startedAtEpochMs":1700000200000}"#,
      ),
      (
        "reset_countdown",
        r#"{"id":"timer-countdown","label":"Pre-Service","kind":"countdown","status":"running","durationMs":120000,"pausedRemainingMs":300000,"showOnOutput":false,"showOnStage":true,"allowOverrun":false,"position":"top-right","startedAtEpochMs":1700000000000}"#,
        |t| reset_timer(t),
        r#"{"id":"timer-countdown","label":"Pre-Service","kind":"countdown","status":"idle","durationMs":120000,"pausedRemainingMs":120000,"showOnOutput":false,"showOnStage":true,"allowOverrun":false,"position":"top-right"}"#,
      ),
      (
        "reset_countdown_without_duration",
        r#"{"id":"timer-countdown","label":"Pre-Service","kind":"countdown","status":"paused","pausedRemainingMs":5,"showOnOutput":false,"showOnStage":true,"allowOverrun":false,"position":"top-right"}"#,
        |t| reset_timer(t),
        r#"{"id":"timer-countdown","label":"Pre-Service","kind":"countdown","status":"idle","pausedRemainingMs":300000,"showOnOutput":false,"showOnStage":true,"allowOverrun":false,"position":"top-right"}"#,
      ),
      (
        "reset_elapsed",
        r#"{"id":"timer-elapsed","label":"Sermon","kind":"elapsed","status":"running","pausedRemainingMs":9000,"showOnOutput":false,"showOnStage":true,"position":"top-right","startedAtEpochMs":1700000000000}"#,
        |t| reset_timer(t),
        r#"{"id":"timer-elapsed","label":"Sermon","kind":"elapsed","status":"idle","pausedRemainingMs":0,"showOnOutput":false,"showOnStage":true,"position":"top-right"}"#,
      ),
      (
        "reset_count_down_to_keeps_target",
        r#"{"id":"timer-countdown-to","label":"Start 10:00","kind":"countdownTo","status":"running","targetTimeText":"10:00","showOnOutput":false,"showOnStage":true,"allowOverrun":false,"position":"top-right","startedAtEpochMs":1797238800000,"targetEpochMs":1797238805000,"pausedRemainingMs":7}"#,
        |t| reset_timer(t),
        r#"{"id":"timer-countdown-to","label":"Start 10:00","kind":"countdownTo","status":"idle","targetTimeText":"10:00","showOnOutput":false,"showOnStage":true,"allowOverrun":false,"position":"top-right","targetEpochMs":1797238805000}"#,
      ),
      (
        "reset_clock",
        r#"{"id":"timer-clock","label":"System Clock","kind":"clock","status":"idle","showOnOutput":false,"showOnStage":true,"clockFormat":"auto","position":"top-right"}"#,
        |t| reset_timer(t),
        r#"{"id":"timer-clock","label":"System Clock","kind":"clock","status":"running","showOnOutput":false,"showOnStage":true,"clockFormat":"auto","position":"top-right"}"#,
      ),
    ]);
  }

  #[test]
  fn action_countdown_flow_matches_react() {
    let base = create_default_timers()[0].clone();
    let running = start_timer(&base, T0, 0);
    assert_eq!(running.status, TimerStatus::Running);
    assert_eq!(running.started_at_epoch_ms, Some(T0));
    assert_eq!(
      evaluate_timer_at(&running, T0 + 90_000, 0).display_ms,
      210_000.0
    );

    let paused = pause_timer(&running, T0 + 90_000, 0);
    assert_eq!(paused.status, TimerStatus::Paused);
    assert_eq!(paused.paused_remaining_ms, Some(210_000.0));
    assert_eq!(
      format_timer_clock(&paused, T0 + 500_000, 0, ClockStyle::H24).text,
      "03:30"
    );

    let resumed = toggle_timer_start_pause(&paused, T0 + 200_000, 0);
    assert_eq!(resumed.status, TimerStatus::Running);
    let at_zero = evaluate_timer_at(&resumed, T0 + 420_000, 0);
    assert!(at_zero.is_done && at_zero.should_blink_zero);

    let reset = reset_timer(&resumed);
    assert_eq!(reset.status, TimerStatus::Idle);
    assert_eq!(reset.paused_remaining_ms, Some(300_000.0));
    assert_eq!(reset.started_at_epoch_ms, None);
  }

  #[test]
  fn action_stopwatch_flow_matches_react() {
    let elapsed = create_default_timers()[2].clone();
    let running = start_timer(&elapsed, T0, 0);
    assert_eq!(
      format_timer_clock(&running, T0 + 78_000, 0, ClockStyle::H24).text,
      "01:18"
    );
    let paused = pause_timer(&running, T0 + 78_000, 0);
    assert_eq!(
      format_timer_clock(&paused, T0 + 300_000, 0, ClockStyle::H24).text,
      "01:18"
    );
    let resumed = start_timer(&paused, T0 + 300_000, 0);
    assert_eq!(
      format_timer_clock(&resumed, T0 + 312_000, 0, ClockStyle::H24).text,
      "01:30"
    );
  }

  #[test]
  fn adjust_nudge_duration_and_target_match_react_json() {
    // JSON in and out is what React's functions give for the same call (TZ=UTC, offset 0).
    run_cases(vec![
      (
        "nudge_running_countdown_plus_five_minutes",
        r#"{"id":"timer-countdown","label":"Pre-Service","kind":"countdown","status":"running","durationMs":300000,"pausedRemainingMs":300000,"showOnOutput":false,"showOnStage":true,"allowOverrun":false,"position":"top-right","startedAtEpochMs":1700000000000}"#,
        |t| nudge_timer(t, 300000, 1700000060000, 0),
        r#"{"id":"timer-countdown","label":"Pre-Service","kind":"countdown","status":"running","durationMs":300000,"pausedRemainingMs":540000,"showOnOutput":false,"showOnStage":true,"allowOverrun":false,"position":"top-right","startedAtEpochMs":1700000060000}"#,
      ),
      (
        "nudge_idle_countdown_below_zero_clamps",
        r#"{"id":"timer-countdown","label":"Pre-Service","kind":"countdown","status":"idle","durationMs":30000,"pausedRemainingMs":30000,"showOnOutput":false,"showOnStage":true,"allowOverrun":false,"position":"top-right"}"#,
        |t| nudge_timer(t, -60000, 1700000000000, 0),
        r#"{"id":"timer-countdown","label":"Pre-Service","kind":"countdown","status":"idle","durationMs":0,"pausedRemainingMs":0,"showOnOutput":false,"showOnStage":true,"allowOverrun":false,"position":"top-right"}"#,
      ),
      (
        "nudge_idle_countdown_plus_minute",
        r#"{"id":"timer-countdown","label":"Pre-Service","kind":"countdown","status":"idle","durationMs":300000,"pausedRemainingMs":300000,"showOnOutput":false,"showOnStage":true,"allowOverrun":false,"position":"top-right"}"#,
        |t| nudge_timer(t, 60000, 1700000000000, 0),
        r#"{"id":"timer-countdown","label":"Pre-Service","kind":"countdown","status":"idle","durationMs":360000,"pausedRemainingMs":360000,"showOnOutput":false,"showOnStage":true,"allowOverrun":false,"position":"top-right"}"#,
      ),
      (
        "nudge_paused_count_down_to",
        r#"{"id":"timer-countdown-to","label":"Start 10:00","kind":"countdownTo","status":"paused","targetTimeText":"10:00","showOnOutput":false,"showOnStage":true,"allowOverrun":false,"position":"top-right","targetEpochMs":1797238805000,"pausedRemainingMs":5000}"#,
        |t| nudge_timer(t, 60000, 1797238800000, 0),
        r#"{"id":"timer-countdown-to","label":"Start 10:00","kind":"countdownTo","status":"paused","targetTimeText":"10:00","showOnOutput":false,"showOnStage":true,"allowOverrun":false,"position":"top-right","targetEpochMs":1797238865000,"pausedRemainingMs":65000}"#,
      ),
      (
        "nudge_paused_count_down_to_clamps",
        r#"{"id":"timer-countdown-to","label":"Start 10:00","kind":"countdownTo","status":"paused","targetTimeText":"10:00","showOnOutput":false,"showOnStage":true,"allowOverrun":false,"position":"top-right","targetEpochMs":1797238805000,"pausedRemainingMs":5000}"#,
        |t| nudge_timer(t, -60000, 1797238800000, 0),
        r#"{"id":"timer-countdown-to","label":"Start 10:00","kind":"countdownTo","status":"paused","targetTimeText":"10:00","showOnOutput":false,"showOnStage":true,"allowOverrun":false,"position":"top-right","targetEpochMs":1797238745000,"pausedRemainingMs":0}"#,
      ),
      (
        "nudge_idle_count_down_to_uses_text",
        r#"{"id":"timer-countdown-to","label":"Start 10:00","kind":"countdownTo","status":"idle","targetTimeText":"10:00","showOnOutput":false,"showOnStage":true,"allowOverrun":false,"position":"top-right"}"#,
        |t| nudge_timer(t, 60000, 1797238800000, 0),
        r#"{"id":"timer-countdown-to","label":"Start 10:00","kind":"countdownTo","status":"idle","targetTimeText":"10:00","showOnOutput":false,"showOnStage":true,"allowOverrun":false,"position":"top-right","targetEpochMs":1797242460000}"#,
      ),
      (
        "nudge_running_elapsed",
        r#"{"id":"timer-elapsed","label":"Sermon","kind":"elapsed","status":"running","pausedRemainingMs":0,"showOnOutput":false,"showOnStage":true,"position":"top-right","startedAtEpochMs":1700000000000}"#,
        |t| nudge_timer(t, 60000, 1700000010000, 0),
        r#"{"id":"timer-elapsed","label":"Sermon","kind":"elapsed","status":"running","pausedRemainingMs":70000,"showOnOutput":false,"showOnStage":true,"position":"top-right","startedAtEpochMs":1700000010000}"#,
      ),
      (
        "nudge_clock_is_unchanged",
        r#"{"id":"timer-clock","label":"System Clock","kind":"clock","status":"running","showOnOutput":false,"showOnStage":true,"clockFormat":"auto","position":"top-right"}"#,
        |t| nudge_timer(t, 60000, 1700000000000, 0),
        r#"{"id":"timer-clock","label":"System Clock","kind":"clock","status":"running","showOnOutput":false,"showOnStage":true,"clockFormat":"auto","position":"top-right"}"#,
      ),
      (
        "duration_paused",
        r#"{"id":"timer-countdown","label":"Pre-Service","kind":"countdown","status":"idle","durationMs":300000,"pausedRemainingMs":300000,"showOnOutput":false,"showOnStage":true,"allowOverrun":false,"position":"top-right"}"#,
        |t| set_timer_duration_ms(t, 30000.0, 1700000000000),
        r#"{"id":"timer-countdown","label":"Pre-Service","kind":"countdown","status":"idle","durationMs":30000,"pausedRemainingMs":30000,"showOnOutput":false,"showOnStage":true,"allowOverrun":false,"position":"top-right"}"#,
      ),
      (
        "duration_running_reanchors",
        r#"{"id":"timer-countdown","label":"Pre-Service","kind":"countdown","status":"running","durationMs":300000,"pausedRemainingMs":300000,"showOnOutput":false,"showOnStage":true,"allowOverrun":false,"position":"top-right","startedAtEpochMs":1700000000000}"#,
        |t| set_timer_duration_ms(t, 90000.4, 1700000005000),
        r#"{"id":"timer-countdown","label":"Pre-Service","kind":"countdown","status":"running","durationMs":90000,"pausedRemainingMs":90000,"showOnOutput":false,"showOnStage":true,"allowOverrun":false,"position":"top-right","startedAtEpochMs":1700000005000}"#,
      ),
      (
        "duration_done_becomes_idle",
        r#"{"id":"timer-countdown","label":"Pre-Service","kind":"countdown","status":"done","durationMs":300000,"pausedRemainingMs":300000,"showOnOutput":false,"showOnStage":true,"allowOverrun":false,"position":"top-right"}"#,
        |t| set_timer_duration_ms(t, -5.0, 1700000000000),
        r#"{"id":"timer-countdown","label":"Pre-Service","kind":"countdown","status":"idle","durationMs":0,"pausedRemainingMs":0,"showOnOutput":false,"showOnStage":true,"allowOverrun":false,"position":"top-right"}"#,
      ),
      (
        "duration_rounds_half_up",
        r#"{"id":"timer-countdown","label":"Pre-Service","kind":"countdown","status":"idle","durationMs":300000,"pausedRemainingMs":300000,"showOnOutput":false,"showOnStage":true,"allowOverrun":false,"position":"top-right"}"#,
        |t| set_timer_duration_ms(t, 2.5, 1700000000000),
        r#"{"id":"timer-countdown","label":"Pre-Service","kind":"countdown","status":"idle","durationMs":3,"pausedRemainingMs":3,"showOnOutput":false,"showOnStage":true,"allowOverrun":false,"position":"top-right"}"#,
      ),
      (
        "target_time_resolves",
        r#"{"id":"timer-countdown-to","label":"Start 10:00","kind":"countdownTo","status":"idle","targetTimeText":"10:00","showOnOutput":false,"showOnStage":true,"allowOverrun":false,"position":"top-right"}"#,
        |t| set_timer_target_time(t, "10:30", 1797238800000, 0),
        r#"{"id":"timer-countdown-to","label":"Start 10:00","kind":"countdownTo","status":"idle","targetTimeText":"10:30","showOnOutput":false,"showOnStage":true,"allowOverrun":false,"position":"top-right","targetEpochMs":1797244200000}"#,
      ),
      (
        "target_time_converts_pm",
        r#"{"id":"timer-countdown-to","label":"Start 10:00","kind":"countdownTo","status":"idle","targetTimeText":"10:00","showOnOutput":false,"showOnStage":true,"allowOverrun":false,"position":"top-right"}"#,
        |t| set_timer_target_time(t, "10:30 PM", 1797238800000, 0),
        r#"{"id":"timer-countdown-to","label":"Start 10:00","kind":"countdownTo","status":"idle","targetTimeText":"22:30","showOnOutput":false,"showOnStage":true,"allowOverrun":false,"position":"top-right","targetEpochMs":1797287400000}"#,
      ),
      (
        "target_time_garbage_keeps_trimmed_text",
        r#"{"id":"timer-countdown","label":"Pre-Service","kind":"countdown","status":"idle","durationMs":300000,"pausedRemainingMs":300000,"showOnOutput":false,"showOnStage":true,"allowOverrun":false,"position":"top-right"}"#,
        |t| set_timer_target_time(t, "  garbage ", 1797238800000, 0),
        r#"{"id":"timer-countdown","label":"Pre-Service","kind":"countdownTo","status":"idle","durationMs":300000,"showOnOutput":false,"showOnStage":true,"allowOverrun":false,"position":"top-right","targetTimeText":"garbage"}"#,
      ),
      (
        "target_time_bad_seconds_keeps_old_target",
        r#"{"id":"timer-countdown-to","label":"Start 10:00","kind":"countdownTo","status":"idle","targetTimeText":"10:00","showOnOutput":false,"showOnStage":true,"allowOverrun":false,"position":"top-right","targetEpochMs":1797238800077}"#,
        |t| set_timer_target_time(t, "10:30:61", 1797238800000, 0),
        r#"{"id":"timer-countdown-to","label":"Start 10:00","kind":"countdownTo","status":"idle","targetTimeText":"10:30","showOnOutput":false,"showOnStage":true,"allowOverrun":false,"position":"top-right","targetEpochMs":1797238800077}"#,
      ),
      (
        "target_time_pads_hours",
        r#"{"id":"timer-countdown-to","label":"Start 10:00","kind":"countdownTo","status":"idle","targetTimeText":"10:00","showOnOutput":false,"showOnStage":true,"allowOverrun":false,"position":"top-right"}"#,
        |t| set_timer_target_time(t, "  7:05 ", 1797238800000, 0),
        r#"{"id":"timer-countdown-to","label":"Start 10:00","kind":"countdownTo","status":"idle","targetTimeText":"07:05","showOnOutput":false,"showOnStage":true,"allowOverrun":false,"position":"top-right","targetEpochMs":1797318300000}"#,
      ),
    ]);
  }

  #[test]
  fn adjust_flows_match_react() {
    let base = create_default_timers()[0].clone();
    let running = start_timer(&base, T0, 0);
    let plus_5m = nudge_timer(&running, 300_000, T0 + 60_000, 0);
    assert_eq!(
      format_timer_clock(&plus_5m, T0 + 60_000, 0, ClockStyle::H24).text,
      "09:00"
    );

    let short_paused = set_timer_duration_ms(&base, 30_000.0, T0);
    let nudged_down = nudge_timer(&short_paused, -60_000, T0, 0);
    assert_eq!(evaluate_timer_at(&nudged_down, T0, 0).display_ms, 0.0);

    let target = set_timer_target_time(&create_default_timers()[1], "10:30", NINE_AM, 0);
    assert_eq!(target.target_time_text.as_deref(), Some("10:30"));
    assert_eq!(target.target_epoch_ms, Some(NINE_AM + 5_400_000));
    assert_eq!(
      format_timer_clock(&target, NINE_AM, 0, ClockStyle::H24).text,
      "01:30:00"
    );
  }

  #[test]
  fn trimc_timers_duration() {
    assert_eq!(parse_duration_input("\u{feff}5"), Some(300000));
    assert_eq!(parse_duration_input("\u{85}5"), None);
    assert_eq!(parse_duration_input("5\u{85}"), None);
    assert_eq!(parse_duration_input("1:\u{feff}05"), Some(65000));
    assert_eq!(parse_duration_input("1:\u{85}05"), None);
    assert_eq!(parse_duration_input("\u{feff}05:00\u{feff}"), Some(300000));
  }

  #[test]
  fn trimc_timers_target() {
    let now = 1_767_258_000_000_i64;
    assert_eq!(
      resolve_target_epoch_ms("\u{feff}10:30", now, 0),
      Some(1_767_263_400_000)
    );
    assert_eq!(resolve_target_epoch_ms("\u{85}10:30", now, 0), None);
    let timer: TimerState = serde_json::from_str(
      r#"{"id":"x","status":"idle","showOnOutput":false,"showOnStage":true,"kind":"countdown","durationMs":1000}"#,
    )
    .unwrap();
    let nel = set_timer_target_time(&timer, "\u{85}10:30", now, 0);
    assert_eq!(nel.target_time_text.as_deref(), Some("\u{85}10:30"));
    assert_eq!(nel.target_epoch_ms, None);
    let bom = set_timer_target_time(&timer, "\u{feff}10:30", now, 0);
    assert_eq!(bom.target_time_text.as_deref(), Some("10:30"));
    assert_eq!(bom.target_epoch_ms, Some(1_767_263_400_000));
  }

  #[test]
  fn trimc_timers_end_message() {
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
      let shown = format_timer_clock(&t, now, 0, ClockStyle::H24);
      assert_eq!(shown.text, expected, "msg {msg:?}");
      assert!(shown.is_done, "msg {msg:?}");
    }
  }
}
