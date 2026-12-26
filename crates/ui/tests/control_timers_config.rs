#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::collections::BTreeMap;

use presenting_core::types::{
  ClockFormat, TimerKind, TimerOverlayPosition, TimerState, TimerStatus,
};
use presenting_ui::state::control::ControlState;
use presenting_ui::state::control::timers::TimerConfigPatch;
use presenting_ui::state::toasts::ToastTone;
use serde_json::json;
use support::FakeBackend;

const BASE: i64 = 1_767_225_600_000;

fn timer<'a>(ctl: &'a ControlState, id: &str) -> &'a TimerState {
  ctl.timers.iter().find(|t| t.id == id).unwrap()
}

fn base_ctl() -> ControlState {
  let mut ctl = ControlState::new();
  ctl.status_message = "S0".to_string();
  ctl
}

fn forty_x() -> String {
  "x".repeat(40)
}

#[test]
fn control_timers_config_plain() {
  let be = FakeBackend::new();
  let mut ctl = base_ctl();
  let patch = TimerConfigPatch {
    show_on_output: Some(true),
    label: Some(Some("Warmup".to_string())),
    allow_overrun: Some(Some(true)),
    end_message: Some(Some("Go".to_string())),
    position: Some(Some(TimerOverlayPosition::BottomLeft)),
    clock_format: Some(Some(ClockFormat::H24)),
    ..TimerConfigPatch::default()
  };
  ctl.update_timer_config(&be, "timer-countdown", &patch, BASE);
  assert_eq!(ctl.output.output_state.timers, ctl.timers);

  let cd = timer(&ctl, "timer-countdown");
  assert_eq!(cd.label.as_deref(), Some("Warmup"));
  assert_eq!(cd.allow_overrun, Some(true));
  assert_eq!(cd.end_message.as_deref(), Some("Go"));
  assert_eq!(cd.position, Some(TimerOverlayPosition::BottomLeft));
  assert_eq!(cd.clock_format, Some(ClockFormat::H24));
  assert!(cd.show_on_output);
  assert!(cd.show_on_stage);
  assert_eq!(cd.kind, TimerKind::Countdown);
  assert_eq!(cd.status, TimerStatus::Idle);
  assert_eq!(cd.duration_ms, Some(300_000.0));
  assert_eq!(cd.paused_remaining_ms, Some(300_000.0));
  assert_eq!(ctl.status_message, "S0");
}

#[test]
fn control_timers_config_threshold() {
  let be = FakeBackend::new();
  let mut ctl = base_ctl();

  let patch = TimerConfigPatch {
    elapsed_threshold_ms: Some(Some(600_000.0)),
    ..TimerConfigPatch::default()
  };
  ctl.update_timer_config(&be, "timer-elapsed", &patch, BASE);
  assert_eq!(ctl.output.output_state.timers, ctl.timers);
  assert_eq!(
    timer(&ctl, "timer-elapsed").elapsed_threshold_ms,
    Some(600_000.0)
  );

  let patch = TimerConfigPatch {
    elapsed_threshold_ms: Some(None),
    ..TimerConfigPatch::default()
  };
  ctl.update_timer_config(&be, "timer-elapsed", &patch, BASE);
  assert_eq!(ctl.output.output_state.timers, ctl.timers);
  assert_eq!(timer(&ctl, "timer-elapsed").elapsed_threshold_ms, None);

  let before = ctl.timers.clone();
  let patch = TimerConfigPatch {
    show_on_stage: Some(false),
    ..TimerConfigPatch::default()
  };
  ctl.update_timer_config(&be, "zzz", &patch, BASE);
  assert_eq!(ctl.timers.len(), 4);
  assert_eq!(ctl.timers, before);
  assert_eq!(ctl.output.output_state.timers, ctl.timers);
}

#[test]
fn control_timers_config_kind_elapsed_to_countdown() {
  let be = FakeBackend::new();
  let mut ctl = base_ctl();
  ctl.toggle_timer_start_pause(&be, Some("timer-elapsed"), BASE);

  let patch = TimerConfigPatch {
    kind: Some(TimerKind::Countdown),
    ..TimerConfigPatch::default()
  };
  ctl.update_timer_config(&be, "timer-elapsed", &patch, BASE + 3_000);
  assert_eq!(ctl.output.output_state.timers, ctl.timers);

  let el = timer(&ctl, "timer-elapsed");
  assert_eq!(el.kind, TimerKind::Countdown);
  assert_eq!(el.status, TimerStatus::Idle);
  assert_eq!(el.duration_ms, Some(300_000.0));
  assert_eq!(el.paused_remaining_ms, Some(300_000.0));
  assert_eq!(el.started_at_epoch_ms, None);
}

#[test]
fn control_timers_config_kind_countdown_to_elapsed() {
  let be = FakeBackend::new();
  let mut ctl = base_ctl();
  ctl.toggle_timer_start_pause(&be, Some("timer-countdown"), BASE);

  let patch = TimerConfigPatch {
    kind: Some(TimerKind::Elapsed),
    ..TimerConfigPatch::default()
  };
  ctl.update_timer_config(&be, "timer-countdown", &patch, BASE);
  assert_eq!(ctl.output.output_state.timers, ctl.timers);

  let cd = timer(&ctl, "timer-countdown");
  assert_eq!(cd.kind, TimerKind::Elapsed);
  assert_eq!(cd.status, TimerStatus::Idle);
  assert_eq!(cd.paused_remaining_ms, Some(0.0));
  assert_eq!(cd.started_at_epoch_ms, None);
  assert_eq!(cd.duration_ms, Some(300_000.0));
}

#[test]
fn control_timers_config_kind_to_countdown_to() {
  let be = FakeBackend::new();
  let mut ctl = base_ctl();
  ctl.toggle_timer_start_pause(&be, Some("timer-countdown"), BASE);

  let patch = TimerConfigPatch {
    kind: Some(TimerKind::CountdownTo),
    ..TimerConfigPatch::default()
  };
  ctl.update_timer_config(&be, "timer-countdown", &patch, BASE);
  assert_eq!(ctl.output.output_state.timers, ctl.timers);

  let cd = timer(&ctl, "timer-countdown");
  assert_eq!(cd.kind, TimerKind::CountdownTo);
  assert_eq!(cd.status, TimerStatus::Idle);
  assert_eq!(cd.target_time_text.as_deref(), Some("10:00"));
  assert_eq!(cd.target_epoch_ms, Some(1_767_261_600_000));
  assert_eq!(cd.paused_remaining_ms, None);
  assert_eq!(cd.started_at_epoch_ms, Some(BASE));
  assert_eq!(cd.duration_ms, Some(300_000.0));

  let mut ctl = base_ctl();
  let el = ctl
    .timers
    .iter_mut()
    .find(|t| t.id == "timer-elapsed")
    .unwrap();
  el.target_time_text = Some("08:45".to_string());
  let patch = TimerConfigPatch {
    kind: Some(TimerKind::CountdownTo),
    ..TimerConfigPatch::default()
  };
  ctl.update_timer_config(&be, "timer-elapsed", &patch, BASE);
  assert_eq!(ctl.output.output_state.timers, ctl.timers);

  let el = timer(&ctl, "timer-elapsed");
  assert_eq!(el.kind, TimerKind::CountdownTo);
  assert_eq!(el.status, TimerStatus::Idle);
  assert_eq!(el.target_time_text.as_deref(), Some("08:45"));
  assert_eq!(el.target_epoch_ms, Some(1_767_257_100_000));
  assert_eq!(el.paused_remaining_ms, None);
}

#[test]
fn control_timers_config_kind_countdown_to_to_countdown() {
  let be = FakeBackend::new();
  let mut ctl = base_ctl();

  let patch = TimerConfigPatch {
    kind: Some(TimerKind::Countdown),
    ..TimerConfigPatch::default()
  };
  ctl.update_timer_config(&be, "timer-countdown-to", &patch, BASE);
  assert_eq!(ctl.output.output_state.timers, ctl.timers);

  let cdt = timer(&ctl, "timer-countdown-to");
  assert_eq!(cdt.kind, TimerKind::Countdown);
  assert_eq!(cdt.status, TimerStatus::Idle);
  assert_eq!(cdt.duration_ms, Some(300_000.0));
  assert_eq!(cdt.paused_remaining_ms, Some(300_000.0));
  assert_eq!(cdt.target_time_text.as_deref(), Some("10:00"));
}

#[test]
fn control_timers_config_kind_to_clock() {
  let be = FakeBackend::new();
  let mut ctl = base_ctl();

  let patch = TimerConfigPatch {
    kind: Some(TimerKind::Clock),
    ..TimerConfigPatch::default()
  };
  ctl.update_timer_config(&be, "timer-countdown", &patch, BASE);
  assert_eq!(ctl.output.output_state.timers, ctl.timers);

  let cd = timer(&ctl, "timer-countdown");
  assert_eq!(cd.kind, TimerKind::Clock);
  assert_eq!(cd.status, TimerStatus::Running);
  assert_eq!(cd.paused_remaining_ms, Some(300_000.0));
}

#[test]
fn control_timers_config_kind_same() {
  let be = FakeBackend::new();
  let mut ctl = base_ctl();

  let patch = TimerConfigPatch {
    kind: Some(TimerKind::CountdownTo),
    label: Some(Some("Same".to_string())),
    ..TimerConfigPatch::default()
  };
  ctl.update_timer_config(&be, "timer-countdown-to", &patch, BASE);
  assert_eq!(ctl.output.output_state.timers, ctl.timers);

  let cdt = timer(&ctl, "timer-countdown-to");
  assert_eq!(cdt.label.as_deref(), Some("Same"));
  assert_eq!(cdt.status, TimerStatus::Idle);
  assert_eq!(cdt.target_epoch_ms, None);
  assert_eq!(cdt.target_time_text.as_deref(), Some("10:00"));
}

#[test]
fn control_timers_config_rename() {
  let be = FakeBackend::new();
  be.ok("saveLibrarySettings", json!({}));
  let mut ctl = base_ctl();

  ctl.rename_timer(&be, "timer-countdown", "  Doors Open  ");
  assert_eq!(ctl.output.output_state.timers, ctl.timers);
  assert_eq!(
    timer(&ctl, "timer-countdown").label.as_deref(),
    Some("Doors Open")
  );
  assert_eq!(
    timer(&ctl, "timer-countdown-to").label.as_deref(),
    Some("Start 10:00")
  );
  assert_eq!(
    timer(&ctl, "timer-elapsed").label.as_deref(),
    Some("Sermon")
  );
  assert_eq!(
    timer(&ctl, "timer-clock").label.as_deref(),
    Some("System Clock")
  );
  let expected: BTreeMap<String, String> =
    [("timer-countdown".to_string(), "Doors Open".to_string())]
      .into_iter()
      .collect();
  assert_eq!(ctl.settings.library.timer_names, expected);
  assert_eq!(
    be.calls_to("saveLibrarySettings"),
    vec![json!([{"timerNames": {"timer-countdown": "Doors Open"}}])]
  );
  assert!(ctl.toasts.toasts.is_empty());

  ctl.rename_timer(&be, "timer-elapsed", &"x".repeat(50));
  assert_eq!(ctl.output.output_state.timers, ctl.timers);
  assert_eq!(
    timer(&ctl, "timer-elapsed").label.as_deref(),
    Some(forty_x().as_str())
  );
  assert_eq!(ctl.settings.library.timer_names.len(), 2);
  assert!(
    ctl
      .settings
      .library
      .timer_names
      .contains_key("timer-countdown")
  );
  assert!(
    ctl
      .settings
      .library
      .timer_names
      .contains_key("timer-elapsed")
  );

  ctl.rename_timer(&be, "timer-countdown", "   ");
  assert_eq!(ctl.output.output_state.timers, ctl.timers);
  assert_eq!(
    timer(&ctl, "timer-countdown").label.as_deref(),
    Some("Pre-Service")
  );
  let only_elapsed: BTreeMap<String, String> = [("timer-elapsed".to_string(), forty_x())]
    .into_iter()
    .collect();
  assert_eq!(ctl.settings.library.timer_names, only_elapsed);
  assert_eq!(
    be.calls_to("saveLibrarySettings").last().cloned(),
    Some(json!([{"timerNames": {"timer-elapsed": forty_x()}}]))
  );

  let patch = TimerConfigPatch {
    label: Some(Some("Warmup".to_string())),
    ..TimerConfigPatch::default()
  };
  ctl.update_timer_config(&be, "timer-countdown", &patch, BASE);
  assert_eq!(
    timer(&ctl, "timer-countdown").label.as_deref(),
    Some("Warmup")
  );
  ctl.rename_timer(&be, "timer-elapsed", "Message");
  assert_eq!(
    timer(&ctl, "timer-countdown").label.as_deref(),
    Some("Pre-Service")
  );
  assert_eq!(
    timer(&ctl, "timer-elapsed").label.as_deref(),
    Some("Message")
  );
}

#[test]
fn control_timers_config_rename_fail() {
  let be = FakeBackend::new();
  be.fail("saveLibrarySettings", "IO_ERROR", "disk full");
  let mut ctl = base_ctl();

  ctl.rename_timer(&be, "timer-clock", "Wall");
  assert_eq!(ctl.output.output_state.timers, ctl.timers);
  assert_eq!(timer(&ctl, "timer-clock").label.as_deref(), Some("Wall"));
  assert_eq!(
    ctl
      .settings
      .library
      .timer_names
      .get("timer-clock")
      .map(String::as_str),
    Some("Wall")
  );
  assert_eq!(ctl.toasts.toasts.len(), 1);
  let toast = &ctl.toasts.toasts[0];
  assert_eq!(toast.tone, ToastTone::Error);
  assert_eq!(toast.title, "disk full");
  assert_eq!(toast.detail.as_deref(), Some("[IO_ERROR]"));
}

#[test]
fn control_timers_config_hide() {
  let be = FakeBackend::new();
  let mut ctl = base_ctl();

  let patch = TimerConfigPatch {
    show_on_output: Some(true),
    ..TimerConfigPatch::default()
  };
  ctl.update_timer_config(&be, "timer-countdown", &patch, BASE);
  assert!(timer(&ctl, "timer-countdown").show_on_output);

  ctl.hide_timer_by_id(&be, "timer-countdown");
  assert_eq!(ctl.output.output_state.timers, ctl.timers);
  let cd = timer(&ctl, "timer-countdown");
  assert!(!cd.show_on_output);
  assert!(!cd.show_on_stage);
  assert_eq!(ctl.status_message, "Timer hidden");

  let before = ctl.timers.clone();
  ctl.hide_timer_by_id(&be, "zzz");
  assert_eq!(ctl.timers, before);
  assert_eq!(ctl.status_message, "Timer hidden");
  assert_eq!(ctl.output.output_state.timers, ctl.timers);
}
