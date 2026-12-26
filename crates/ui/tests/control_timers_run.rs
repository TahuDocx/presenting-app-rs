#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use presenting_core::timers::create_default_timers;
use presenting_core::types::{TimerKind, TimerState, TimerStatus};
use presenting_ui::state::control::ControlState;
use support::FakeBackend;

const BASE: i64 = 1_767_225_600_000;

fn timer<'a>(ctl: &'a ControlState, id: &str) -> &'a TimerState {
  ctl.timers.iter().find(|t| t.id == id).unwrap()
}

#[test]
fn control_timers_run_select() {
  let mut ctl = ControlState::new();
  assert_eq!(ctl.utc_offset_minutes, 0);
  ctl.select_timer("timer-elapsed");
  assert_eq!(ctl.selected_timer_id, "timer-elapsed");
}

#[test]
fn control_timers_run_toggle_default_target() {
  let be = FakeBackend::new();
  let mut ctl = ControlState::new();
  ctl.select_timer("timer-elapsed");

  let before = be.calls_to("broadcastOutput").len();
  ctl.toggle_timer_start_pause(&be, None, BASE);
  assert_eq!(be.calls_to("broadcastOutput").len(), before + 1);
  assert_eq!(ctl.output.output_state.timers, ctl.timers);

  let cd = timer(&ctl, "timer-countdown");
  assert_eq!(cd.status, TimerStatus::Running);
  assert_eq!(cd.started_at_epoch_ms, Some(BASE));
  assert_eq!(ctl.status_message, "Pre-Service: Running");
  assert_eq!(timer(&ctl, "timer-elapsed").status, TimerStatus::Idle);

  let before = be.calls_to("broadcastOutput").len();
  ctl.toggle_timer_start_pause(&be, None, BASE + 10_000);
  assert_eq!(be.calls_to("broadcastOutput").len(), before + 1);
  assert_eq!(ctl.output.output_state.timers, ctl.timers);

  let cd = timer(&ctl, "timer-countdown");
  assert_eq!(cd.status, TimerStatus::Paused);
  assert_eq!(cd.paused_remaining_ms, Some(290_000.0));
  assert_eq!(cd.started_at_epoch_ms, None);
  assert_eq!(ctl.status_message, "Pre-Service: Paused");
}

#[test]
fn control_timers_run_toggle_by_id() {
  let be = FakeBackend::new();
  let mut ctl = ControlState::new();

  let before = be.calls_to("broadcastOutput").len();
  ctl.toggle_timer_start_pause(&be, Some("timer-elapsed"), BASE + 10_000);
  assert_eq!(be.calls_to("broadcastOutput").len(), before + 1);
  assert_eq!(ctl.output.output_state.timers, ctl.timers);

  let el = timer(&ctl, "timer-elapsed");
  assert_eq!(el.status, TimerStatus::Running);
  assert_eq!(el.started_at_epoch_ms, Some(1_767_225_610_000));
  assert_eq!(ctl.status_message, "Sermon: Running");
}

#[test]
fn control_timers_run_toggle_selected_countdown_to() {
  let be = FakeBackend::new();
  let mut ctl = ControlState::new();
  ctl.select_timer("timer-countdown-to");

  let before = be.calls_to("broadcastOutput").len();
  ctl.toggle_timer_start_pause(&be, None, BASE);
  assert_eq!(be.calls_to("broadcastOutput").len(), before + 1);
  assert_eq!(ctl.output.output_state.timers, ctl.timers);

  let cdt = timer(&ctl, "timer-countdown-to");
  assert_eq!(cdt.status, TimerStatus::Running);
  assert_eq!(cdt.started_at_epoch_ms, Some(BASE));
  assert_eq!(cdt.target_epoch_ms, Some(1_767_261_600_000));
  assert_eq!(ctl.status_message, "Start 10:00: Running");
  assert_eq!(timer(&ctl, "timer-countdown").status, TimerStatus::Idle);
}

#[test]
fn control_timers_run_toggle_unknown() {
  let be = FakeBackend::new();
  let mut ctl = ControlState::new();
  ctl.status_message = "S0".to_string();
  let prev = ctl.timers.clone();

  let before = be.calls_to("broadcastOutput").len();
  ctl.toggle_timer_start_pause(&be, Some("zzz"), BASE);
  assert_eq!(be.calls_to("broadcastOutput").len(), before + 1);
  assert_eq!(ctl.output.output_state.timers, ctl.timers);
  assert_eq!(ctl.timers, prev);
  assert_eq!(ctl.status_message, "S0");
}

#[test]
fn control_timers_run_toggle_fallback_selected() {
  let be = FakeBackend::new();
  let mut ctl = ControlState::new();
  ctl.timers = create_default_timers()
    .into_iter()
    .filter(|t| matches!(t.kind, TimerKind::Elapsed | TimerKind::Clock))
    .collect();
  ctl.select_timer("timer-clock");

  let before = be.calls_to("broadcastOutput").len();
  ctl.toggle_timer_start_pause(&be, None, BASE);
  assert_eq!(be.calls_to("broadcastOutput").len(), before + 1);
  assert_eq!(ctl.output.output_state.timers, ctl.timers);
  assert_eq!(ctl.status_message, "System Clock: Running");

  ctl.timers = create_default_timers()
    .into_iter()
    .filter(|t| t.kind == TimerKind::Elapsed)
    .collect();
  ctl.select_timer("gone");
  let prev = ctl.timers.clone();

  let before = be.calls_to("broadcastOutput").len();
  ctl.toggle_timer_start_pause(&be, None, BASE);
  assert_eq!(be.calls_to("broadcastOutput").len(), before + 1);
  assert_eq!(ctl.output.output_state.timers, ctl.timers);
  assert_eq!(ctl.timers, prev);
  assert_eq!(ctl.status_message, "System Clock: Running");
}

#[test]
fn control_timers_run_reset() {
  let be = FakeBackend::new();
  let mut ctl = ControlState::new();

  let before = be.calls_to("broadcastOutput").len();
  ctl.toggle_timer_start_pause(&be, None, BASE);
  assert_eq!(be.calls_to("broadcastOutput").len(), before + 1);
  assert_eq!(ctl.output.output_state.timers, ctl.timers);

  let before = be.calls_to("broadcastOutput").len();
  ctl.reset_timer_by_id(&be, None);
  assert_eq!(be.calls_to("broadcastOutput").len(), before + 1);
  assert_eq!(ctl.output.output_state.timers, ctl.timers);

  let cd = timer(&ctl, "timer-countdown");
  assert_eq!(cd.status, TimerStatus::Idle);
  assert_eq!(cd.paused_remaining_ms, Some(300_000.0));
  assert_eq!(cd.started_at_epoch_ms, None);
  assert_eq!(ctl.status_message, "Timer reset");

  let before = be.calls_to("broadcastOutput").len();
  ctl.toggle_timer_start_pause(&be, Some("timer-elapsed"), BASE);
  assert_eq!(be.calls_to("broadcastOutput").len(), before + 1);
  assert_eq!(ctl.output.output_state.timers, ctl.timers);

  let before = be.calls_to("broadcastOutput").len();
  ctl.reset_timer_by_id(&be, Some("timer-elapsed"));
  assert_eq!(be.calls_to("broadcastOutput").len(), before + 1);
  assert_eq!(ctl.output.output_state.timers, ctl.timers);

  let el = timer(&ctl, "timer-elapsed");
  assert_eq!(el.status, TimerStatus::Idle);
  assert_eq!(el.paused_remaining_ms, Some(0.0));
  assert_eq!(el.started_at_epoch_ms, None);

  let before = be.calls_to("broadcastOutput").len();
  ctl.reset_timer_by_id(&be, Some("zzz"));
  assert_eq!(be.calls_to("broadcastOutput").len(), before + 1);
  assert_eq!(ctl.output.output_state.timers, ctl.timers);
  assert_eq!(ctl.status_message, "Timer reset");
}

#[test]
fn control_timers_run_nudge() {
  let be = FakeBackend::new();

  // Case 1: idle countdown +30000
  let mut ctl = ControlState::new();
  let before = be.calls_to("broadcastOutput").len();
  ctl.nudge_timer_by_id(&be, "timer-countdown", 30_000, BASE);
  assert_eq!(be.calls_to("broadcastOutput").len(), before + 1);
  assert_eq!(ctl.output.output_state.timers, ctl.timers);
  let cd = timer(&ctl, "timer-countdown");
  assert_eq!(cd.duration_ms, Some(330_000.0));
  assert_eq!(cd.paused_remaining_ms, Some(330_000.0));

  // Case 2: running countdown -60000 at BASE + 1000
  let mut ctl = ControlState::new();
  let before = be.calls_to("broadcastOutput").len();
  ctl.toggle_timer_start_pause(&be, Some("timer-countdown"), BASE);
  assert_eq!(be.calls_to("broadcastOutput").len(), before + 1);
  assert_eq!(ctl.output.output_state.timers, ctl.timers);

  let before = be.calls_to("broadcastOutput").len();
  ctl.nudge_timer_by_id(&be, "timer-countdown", -60_000, BASE + 1_000);
  assert_eq!(be.calls_to("broadcastOutput").len(), before + 1);
  assert_eq!(ctl.output.output_state.timers, ctl.timers);
  let cd = timer(&ctl, "timer-countdown");
  assert_eq!(cd.status, TimerStatus::Running);
  assert_eq!(cd.duration_ms, Some(300_000.0));
  assert_eq!(cd.paused_remaining_ms, Some(239_000.0));
  assert_eq!(cd.started_at_epoch_ms, Some(1_767_225_601_000));

  // Case 3: clock +5000 stays default clock and status stays S0
  let mut ctl = ControlState::new();
  ctl.status_message = "S0".to_string();
  let before = be.calls_to("broadcastOutput").len();
  ctl.nudge_timer_by_id(&be, "timer-clock", 5_000, BASE);
  assert_eq!(be.calls_to("broadcastOutput").len(), before + 1);
  assert_eq!(ctl.output.output_state.timers, ctl.timers);
  let default_clock = create_default_timers()
    .into_iter()
    .find(|t| t.id == "timer-clock")
    .unwrap();
  assert_eq!(timer(&ctl, "timer-clock"), &default_clock);
  assert_eq!(ctl.status_message, "S0");

  // Case 4: timer-countdown-to +60000
  let mut ctl = ControlState::new();
  let before = be.calls_to("broadcastOutput").len();
  ctl.nudge_timer_by_id(&be, "timer-countdown-to", 60_000, BASE);
  assert_eq!(be.calls_to("broadcastOutput").len(), before + 1);
  assert_eq!(ctl.output.output_state.timers, ctl.timers);
  assert_eq!(
    timer(&ctl, "timer-countdown-to").target_epoch_ms,
    Some(1_767_261_660_000)
  );

  // Case 5: timer-elapsed +7000
  let mut ctl = ControlState::new();
  let before = be.calls_to("broadcastOutput").len();
  ctl.nudge_timer_by_id(&be, "timer-elapsed", 7_000, BASE);
  assert_eq!(be.calls_to("broadcastOutput").len(), before + 1);
  assert_eq!(ctl.output.output_state.timers, ctl.timers);
  assert_eq!(
    timer(&ctl, "timer-elapsed").paused_remaining_ms,
    Some(7_000.0)
  );
}

#[test]
fn control_timers_run_duration() {
  let be = FakeBackend::new();

  // Idle case
  let mut ctl = ControlState::new();
  let prev_status = ctl.status_message.clone();
  let before = be.calls_to("broadcastOutput").len();
  ctl.set_timer_duration(&be, "timer-countdown", 120_400.6, BASE);
  assert_eq!(be.calls_to("broadcastOutput").len(), before + 1);
  assert_eq!(ctl.output.output_state.timers, ctl.timers);
  let cd = timer(&ctl, "timer-countdown");
  assert_eq!(cd.duration_ms, Some(120_401.0));
  assert_eq!(cd.paused_remaining_ms, Some(120_401.0));
  assert_eq!(ctl.status_message, prev_status);

  // Running case
  let mut ctl = ControlState::new();
  let before = be.calls_to("broadcastOutput").len();
  ctl.toggle_timer_start_pause(&be, Some("timer-countdown"), BASE);
  assert_eq!(be.calls_to("broadcastOutput").len(), before + 1);
  assert_eq!(ctl.output.output_state.timers, ctl.timers);

  let before = be.calls_to("broadcastOutput").len();
  ctl.set_timer_duration(&be, "timer-countdown", -50.0, BASE + 2_000);
  assert_eq!(be.calls_to("broadcastOutput").len(), before + 1);
  assert_eq!(ctl.output.output_state.timers, ctl.timers);
  let cd = timer(&ctl, "timer-countdown");
  assert_eq!(cd.status, TimerStatus::Running);
  assert_eq!(cd.duration_ms, Some(0.0));
  assert_eq!(cd.paused_remaining_ms, Some(0.0));
  assert_eq!(cd.started_at_epoch_ms, Some(1_767_225_602_000));
}

#[test]
fn control_timers_run_target() {
  let be = FakeBackend::new();

  let mut ctl = ControlState::new();
  let before = be.calls_to("broadcastOutput").len();
  ctl.set_timer_target(&be, "timer-countdown-to", "9:30 pm", BASE);
  assert_eq!(be.calls_to("broadcastOutput").len(), before + 1);
  assert_eq!(ctl.output.output_state.timers, ctl.timers);
  let cdt = timer(&ctl, "timer-countdown-to");
  assert_eq!(cdt.kind, TimerKind::CountdownTo);
  assert_eq!(cdt.status, TimerStatus::Idle);
  assert_eq!(cdt.target_time_text.as_deref(), Some("21:30"));
  assert_eq!(cdt.target_epoch_ms, Some(1_767_303_000_000));
  assert_eq!(cdt.paused_remaining_ms, None);

  let before = be.calls_to("broadcastOutput").len();
  ctl.set_timer_target(&be, "timer-countdown", "07:15", BASE);
  assert_eq!(be.calls_to("broadcastOutput").len(), before + 1);
  assert_eq!(ctl.output.output_state.timers, ctl.timers);
  let cd = timer(&ctl, "timer-countdown");
  assert_eq!(cd.kind, TimerKind::CountdownTo);
  assert_eq!(cd.target_time_text.as_deref(), Some("07:15"));
  assert_eq!(cd.target_epoch_ms, Some(1_767_251_700_000));
  assert_eq!(cd.duration_ms, Some(300_000.0));
  assert_eq!(cd.paused_remaining_ms, None);

  let mut ctl = ControlState::new();
  let before = be.calls_to("broadcastOutput").len();
  ctl.set_timer_target(&be, "timer-countdown-to", "bad", BASE);
  assert_eq!(be.calls_to("broadcastOutput").len(), before + 1);
  assert_eq!(ctl.output.output_state.timers, ctl.timers);
  let cdt = timer(&ctl, "timer-countdown-to");
  assert_eq!(cdt.target_time_text.as_deref(), Some("bad"));
  assert_eq!(cdt.target_epoch_ms, None);
}
