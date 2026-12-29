//! presenting_ui::state::control::timers -- Timer selection and run actions.
//! Layer: ui  Rank: 3 (pure state; `core` types and `core::ports` only; no Slint, services, or std::fs)
//! Invariant: matches React `control-store.ts` lines 3191-3257; mutating actions broadcast via `OutputStore::set_timers`.

use presenting_core::ports::Backend;
use presenting_core::timer_names::{apply_timer_names, with_timer_name};
use presenting_core::timers::{
  DEFAULT_COUNTDOWN_MS, create_default_timers, nudge_timer, reset_timer, set_timer_duration_ms,
  set_timer_target_time, toggle_timer_start_pause,
};
use presenting_core::types::{
  ClockFormat, TimerKind, TimerOverlayPosition, TimerState, TimerStatus,
};
use serde_json::json;

use super::ControlState;

/// React `Partial<Pick<TimerState, ...>>`. `None` = key absent; `Some(None)` = key present with `undefined`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TimerConfigPatch {
  /// Operator label.
  pub label: Option<Option<String>>,
  /// Timer kind.
  pub kind: Option<TimerKind>,
  /// Shown on the output window.
  pub show_on_output: Option<bool>,
  /// Shown on the stage display.
  pub show_on_stage: Option<bool>,
  /// Allow the countdown to go past zero.
  pub allow_overrun: Option<Option<bool>>,
  /// Elapsed threshold in milliseconds.
  pub elapsed_threshold_ms: Option<Option<f64>>,
  /// Clock format override.
  pub clock_format: Option<Option<ClockFormat>>,
  /// Overlay corner.
  pub position: Option<Option<TimerOverlayPosition>>,
  /// Message shown when the timer finishes.
  pub end_message: Option<Option<String>>,
}

/// Pure core of `update_timer_config` for one timer.
pub(crate) fn apply_timer_config(
  timer: &TimerState,
  patch: &TimerConfigPatch,
  now_ms: i64,
  utc_offset_minutes: i32,
) -> TimerState {
  let mut next = timer.clone();
  if let Some(v) = &patch.label {
    next.label = v.clone();
  }
  if let Some(k) = patch.kind {
    next.kind = k;
  }
  if let Some(v) = patch.show_on_output {
    next.show_on_output = v;
  }
  if let Some(v) = patch.show_on_stage {
    next.show_on_stage = v;
  }
  if let Some(v) = patch.allow_overrun {
    next.allow_overrun = v;
  }
  if let Some(v) = patch.elapsed_threshold_ms {
    next.elapsed_threshold_ms = v;
  }
  if let Some(v) = patch.clock_format {
    next.clock_format = v;
  }
  if let Some(v) = patch.position {
    next.position = v;
  }
  if let Some(v) = &patch.end_message {
    next.end_message = v.clone();
  }
  if let Some(kind) = patch.kind
    && kind != timer.kind
  {
    match kind {
      TimerKind::Countdown => {
        next.duration_ms = Some(next.duration_ms.unwrap_or(DEFAULT_COUNTDOWN_MS));
        next.paused_remaining_ms = next.duration_ms;
        next.status = TimerStatus::Idle;
        next.started_at_epoch_ms = None;
      }
      TimerKind::CountdownTo => {
        let text = next
          .target_time_text
          .clone()
          .unwrap_or_else(|| "10:00".to_string());
        return TimerState {
          status: TimerStatus::Idle,
          ..set_timer_target_time(&next, &text, now_ms, utc_offset_minutes)
        };
      }
      TimerKind::Elapsed => {
        next.paused_remaining_ms = Some(0.0);
        next.status = TimerStatus::Idle;
        next.started_at_epoch_ms = None;
      }
      TimerKind::Clock => {
        next.status = TimerStatus::Running;
      }
    }
  }
  next
}

impl ControlState {
  /// Selects `timer_id` in the Timers bin without broadcasting.
  pub fn select_timer(&mut self, timer_id: &str) {
    self.selected_timer_id = timer_id.to_string();
  }

  /// Toggles start/pause on `timer_id` (or the resolved countdown timer) at `now_ms`.
  pub fn toggle_timer_start_pause(
    &mut self,
    be: &dyn Backend,
    timer_id: Option<&str>,
    now_ms: i64,
  ) {
    let target_id = self.resolve_timer_target_id(timer_id);
    let utc_offset = self.utc_offset_minutes;
    self.timers = self
      .timers
      .iter()
      .map(|timer| {
        if timer.id == target_id {
          toggle_timer_start_pause(timer, now_ms, utc_offset)
        } else {
          timer.clone()
        }
      })
      .collect();
    if let Some(updated) = self.timers.iter().find(|t| t.id == target_id) {
      let label = updated.label.as_deref().unwrap_or("Timer");
      let state_text = if updated.status == TimerStatus::Running {
        "Running"
      } else {
        "Paused"
      };
      self.status_message = format!("{label}: {state_text}");
    }
    self.output.set_timers(be, self.timers.clone());
  }

  /// Resets `timer_id` (or the resolved countdown timer) to its idle starting state.
  pub fn reset_timer_by_id(&mut self, be: &dyn Backend, timer_id: Option<&str>) {
    let target_id = self.resolve_timer_target_id(timer_id);
    self.status_message = "Timer reset".to_string();
    self.map_timer_and_broadcast(be, &target_id, reset_timer);
  }

  /// Nudges `timer_id` by `delta_ms` at `now_ms` and broadcasts updated timers.
  pub fn nudge_timer_by_id(
    &mut self,
    be: &dyn Backend,
    timer_id: &str,
    delta_ms: i64,
    now_ms: i64,
  ) {
    let utc_offset = self.utc_offset_minutes;
    self.map_timer_and_broadcast(be, timer_id, |timer| {
      nudge_timer(timer, delta_ms, now_ms, utc_offset)
    });
  }

  /// Sets the duration of `timer_id` in milliseconds at `now_ms` and broadcasts updated timers.
  pub fn set_timer_duration(
    &mut self,
    be: &dyn Backend,
    timer_id: &str,
    duration_ms: f64,
    now_ms: i64,
  ) {
    self.map_timer_and_broadcast(be, timer_id, |timer| {
      set_timer_duration_ms(timer, duration_ms, now_ms)
    });
  }

  /// Sets the wall-clock target time text of `timer_id` at `now_ms` and broadcasts updated timers.
  pub fn set_timer_target(
    &mut self,
    be: &dyn Backend,
    timer_id: &str,
    time_text: &str,
    now_ms: i64,
  ) {
    let utc_offset = self.utc_offset_minutes;
    self.map_timer_and_broadcast(be, timer_id, |timer| {
      set_timer_target_time(timer, time_text, now_ms, utc_offset)
    });
  }

  /// Private helper used by toggle and reset (React repeats the same chain twice).
  fn resolve_timer_target_id(&self, timer_id: Option<&str>) -> String {
    if let Some(id) = timer_id {
      return id.to_string();
    }
    let is_countdown =
      |kind: TimerKind| matches!(kind, TimerKind::Countdown | TimerKind::CountdownTo);
    if let Some(found) = self
      .timers
      .iter()
      .find(|t| t.id == self.selected_timer_id && is_countdown(t.kind))
    {
      return found.id.clone();
    }
    if let Some(found) = self.timers.iter().find(|t| is_countdown(t.kind)) {
      return found.id.clone();
    }
    self.selected_timer_id.clone()
  }

  /// Replaces the timer matching `target_id` with `f(timer)` and broadcasts via `OutputStore::set_timers`.
  fn map_timer_and_broadcast(
    &mut self,
    be: &dyn Backend,
    target_id: &str,
    mut f: impl FnMut(&TimerState) -> TimerState,
  ) {
    self.timers = self
      .timers
      .iter()
      .map(|timer| {
        if timer.id == target_id {
          f(timer)
        } else {
          timer.clone()
        }
      })
      .collect();
    self.output.set_timers(be, self.timers.clone());
  }

  /// Merges `patch` into the timer `timer_id` and broadcasts updated timers (React `updateTimerConfig`).
  pub fn update_timer_config(
    &mut self,
    be: &dyn Backend,
    timer_id: &str,
    patch: &TimerConfigPatch,
    now_ms: i64,
  ) {
    let utc_offset = self.utc_offset_minutes;
    self.map_timer_and_broadcast(be, timer_id, |timer| {
      apply_timer_config(timer, patch, now_ms, utc_offset)
    });
  }

  /// True when `timer` can be seen on the output: switched on and not cleared.
  #[must_use]
  pub fn is_timer_on_output(&self, timer: &TimerState) -> bool {
    timer.show_on_output && !self.output.output_state.cleared.overlay
  }

  /// Shows `timer_id` on the output, or hides it when it can be seen there (D38).
  ///
  /// After a clear it comes back alone: the other timers that the clear took away are switched off.
  pub fn toggle_timer_output(&mut self, be: &dyn Backend, timer_id: &str) {
    let Some(timer) = self.timers.iter().find(|t| t.id == timer_id) else {
      return;
    };
    let shows = !self.is_timer_on_output(timer);
    let was_cleared = self.output.output_state.cleared.overlay;
    for timer in &mut self.timers {
      if timer.id == timer_id {
        timer.show_on_output = shows;
      } else if was_cleared {
        timer.show_on_output = false;
      }
    }
    self.output.show_timers(be, self.timers.clone());
  }

  /// Renames timer `timer_id`, persists `timerNames` and broadcasts updated timers (React `renameTimer`).
  pub fn rename_timer(&mut self, be: &dyn Backend, timer_id: &str, name: &str) {
    let names = with_timer_name(&self.settings.library.timer_names, timer_id, name);
    self.timers = apply_timer_names(&self.timers, &create_default_timers(), &names);
    self.output.set_timers(be, self.timers.clone());
    let patch = json!({ "timerNames": names });
    if let Err(err) = self.settings.update_library_settings(be, &patch) {
      let _ =
        self
          .toasts
          .report_app_error(be, &err, Some("Failed to save the timer name"), self.now_ms);
    }
  }

  /// Hides timer `timer_id` from output and stage and sets the status text (React `hideTimerById`).
  pub fn hide_timer_by_id(&mut self, be: &dyn Backend, timer_id: &str) {
    self.status_message = "Timer hidden".to_string();
    self.map_timer_and_broadcast(be, timer_id, |timer| TimerState {
      show_on_output: false,
      show_on_stage: false,
      ..timer.clone()
    });
  }
}
