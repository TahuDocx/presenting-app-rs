#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use presenting_core::settings::MachineSettings;
use presenting_core::shortcuts::ShortcutActionId as A;
use presenting_core::types::{ShowState, TimerKind, TimerState, TimerStatus};
use presenting_ui::state::control::ControlState;
use presenting_ui::state::control::timers::TimerConfigPatch;
use serde_json::json;
use support::FakeBackend;

const BASE: i64 = 1_767_225_600_000;

fn fresh() -> ControlState {
  let mut ctl = ControlState::new();
  ctl.now_ms = BASE;
  ctl.status_message = "X".to_string();
  ctl
}

fn row(ctl: &ControlState) -> (ShowState, Option<bool>, u64) {
  let s = &ctl.output.output_state;
  (s.show_state, s.clear_held, s.rev)
}

fn timer<'a>(ctl: &'a ControlState, id: &str) -> &'a TimerState {
  ctl.timers.iter().find(|t| t.id == id).unwrap()
}

#[test]
fn control_shdisp_transport() {
  let be = FakeBackend::new();
  let mut ctl = fresh();
  ctl.dispatch_shortcut_action(&be, A::NextSlide);
  assert_eq!(ctl.active_slide_index, Some(0));
  assert_eq!(ctl.selected_slide_index, Some(0));
  assert_eq!(ctl.status_message, "Live: Slide 1/6");

  ctl.dispatch_shortcut_action(&be, A::NextGroup);
  assert_eq!(ctl.active_slide_index, Some(2));
  assert_eq!(ctl.selected_slide_index, Some(2));
  assert_eq!(ctl.status_message, "Live: Slide 3/6");

  ctl.dispatch_shortcut_action(&be, A::PrevSlide);
  assert_eq!(ctl.active_slide_index, Some(1));
  assert_eq!(ctl.selected_slide_index, Some(1));
  assert_eq!(ctl.status_message, "Live: Slide 2/6");

  ctl.dispatch_shortcut_action(&be, A::PrevGroup);
  assert_eq!(ctl.active_slide_index, Some(0));
  assert_eq!(ctl.selected_slide_index, Some(0));
  assert_eq!(ctl.status_message, "Live: Slide 1/6");
}

#[test]
fn control_shdisp_screens() {
  let be = FakeBackend::new();
  let mut ctl = fresh();
  ctl.dispatch_shortcut_action(&be, A::ToggleBlack);
  assert_eq!(row(&ctl), (ShowState::Black, Some(false), 1));
  ctl.dispatch_shortcut_action(&be, A::ToggleBlack);
  assert_eq!(row(&ctl), (ShowState::Program, Some(false), 2));
  ctl.dispatch_shortcut_action(&be, A::ToggleLogo);
  assert_eq!(row(&ctl), (ShowState::Logo, Some(false), 3));
  ctl.dispatch_shortcut_action(&be, A::ToggleClear);
  assert_eq!(row(&ctl), (ShowState::Logo, Some(true), 4));
  ctl.dispatch_shortcut_action(&be, A::ToggleClear);
  assert_eq!(row(&ctl), (ShowState::Logo, Some(false), 5));
  ctl.dispatch_shortcut_action(&be, A::ToggleBlack);
  assert_eq!(row(&ctl), (ShowState::Black, Some(false), 6));
}

fn all_cleared(ctl: &ControlState) -> bool {
  let c = &ctl.output.output_state.cleared;
  c.bg && c.content && c.message && c.overlay && c.audio
}

#[test]
fn control_shdisp_clear_all() {
  let be = FakeBackend::new();
  let mut ctl = fresh();
  ctl.dispatch_shortcut_action(&be, A::ClearAll);
  let (show, held, rev) = row(&ctl);
  assert_eq!(show, ShowState::Program);
  assert_ne!(held, Some(true));
  assert!(all_cleared(&ctl));
  assert_eq!(rev, 1);

  let be = FakeBackend::new();
  let mut ctl = fresh();
  ctl.dispatch_shortcut_action(&be, A::ToggleBlack);
  ctl.dispatch_shortcut_action(&be, A::ClearAll);
  assert_eq!(row(&ctl), (ShowState::Program, Some(false), 3));
  assert!(all_cleared(&ctl));

  let be = FakeBackend::new();
  let mut ctl = fresh();
  ctl.dispatch_shortcut_action(&be, A::ToggleClear);
  ctl.dispatch_shortcut_action(&be, A::ClearAll);
  assert_eq!(row(&ctl), (ShowState::Program, Some(false), 3));

  let be = FakeBackend::new();
  let mut ctl = fresh();
  ctl.dispatch_shortcut_action(&be, A::ToggleLogo);
  ctl.dispatch_shortcut_action(&be, A::ClearAll);
  let (show, held, rev) = row(&ctl);
  assert_eq!(show, ShowState::Program);
  assert_eq!(held, Some(false));
  assert_eq!(rev, 3);
}

#[test]
fn control_shdisp_panels() {
  let be = FakeBackend::new();
  be.ok(
    "saveMachineSettings",
    serde_json::to_value(MachineSettings::default()).unwrap(),
  );
  let mut ctl = fresh();
  assert!(!ctl.settings.machine.workspace_layout.bottom_bin_collapsed);
  ctl.dispatch_shortcut_action(&be, A::ToggleBottomBin);
  assert!(ctl.settings.machine.workspace_layout.bottom_bin_collapsed);

  ctl.dispatch_shortcut_action(&be, A::NewSong);
  assert!(ctl.new_song_modal_open);
  assert_eq!(ctl.new_song_draft, None);

  ctl.dispatch_shortcut_action(&be, A::QuickTextSlide);
  assert!(ctl.quick_slide_open);

  let be = FakeBackend::new();
  be.ok("toggleWindow", json!({"output": true}));
  be.ok("toggleWindow", json!({"stage": true}));
  be.ok("toggleWindow", json!({"confidence": true}));
  let mut ctl = fresh();
  ctl.dispatch_shortcut_action(&be, A::ToggleOutputWindow);
  ctl.dispatch_shortcut_action(&be, A::ToggleStageWindow);
  ctl.dispatch_shortcut_action(&be, A::ToggleConfidenceWindow);
  assert_eq!(
    be.calls_to("toggleWindow"),
    vec![json!(["output"]), json!(["stage"]), json!(["confidence"])]
  );
  assert!(ctl.outputs_open.output);
  assert!(ctl.outputs_open.stage);
  assert!(ctl.outputs_open.confidence);
}

#[test]
fn control_shdisp_timers() {
  let be = FakeBackend::new();
  be.ok("saveLibrarySettings", json!({}));
  let mut ctl = fresh();
  assert_eq!(ctl.selected_timer_id, "timer-countdown");

  ctl.dispatch_shortcut_action(&be, A::ToggleCountdownOverlay);
  assert!(timer(&ctl, "timer-countdown").show_on_output);
  assert!(
    ctl
      .timers
      .iter()
      .filter(|t| t.id != "timer-countdown")
      .all(|t| !t.show_on_output)
  );
  ctl.dispatch_shortcut_action(&be, A::ToggleCountdownOverlay);
  assert!(!timer(&ctl, "timer-countdown").show_on_output);

  ctl.selected_timer_id = "timer-elapsed".to_string();
  ctl.dispatch_shortcut_action(&be, A::ToggleCountdownOverlay);
  assert!(timer(&ctl, "timer-countdown").show_on_output);

  ctl.selected_timer_id = "timer-countdown-to".to_string();
  ctl.dispatch_shortcut_action(&be, A::ToggleCountdownOverlay);
  assert!(timer(&ctl, "timer-countdown-to").show_on_output);
  assert!(timer(&ctl, "timer-countdown").show_on_output);

  ctl.selected_timer_id = "timer-countdown".to_string();
  ctl.dispatch_shortcut_action(&be, A::CountdownStartPause);
  assert_eq!(timer(&ctl, "timer-countdown").status, TimerStatus::Running);
  assert_eq!(ctl.status_message, "Pre-Service: Running");
  ctl.dispatch_shortcut_action(&be, A::CountdownStartPause);
  assert_eq!(timer(&ctl, "timer-countdown").status, TimerStatus::Paused);
  assert_eq!(ctl.status_message, "Pre-Service: Paused");
  ctl.dispatch_shortcut_action(&be, A::CountdownReset);
  assert_eq!(timer(&ctl, "timer-countdown").status, TimerStatus::Idle);
  assert_eq!(ctl.status_message, "Timer reset");

  ctl.selected_timer_id = "timer-elapsed".to_string();
  ctl.dispatch_shortcut_action(&be, A::CountdownStartPause);
  assert_eq!(timer(&ctl, "timer-countdown").status, TimerStatus::Running);
  assert_eq!(timer(&ctl, "timer-elapsed").status, TimerStatus::Idle);

  ctl
    .timers
    .retain(|t| matches!(t.kind, TimerKind::Elapsed | TimerKind::Clock));
  let before = ctl.timers.clone();
  ctl.dispatch_shortcut_action(&be, A::ToggleCountdownOverlay);
  assert_eq!(ctl.timers, before);
}

#[test]
fn control_shdisp_countdown_comes_back_alone_after_a_clear() {
  let be = FakeBackend::new();
  let mut ctl = fresh();
  let clock = TimerConfigPatch {
    show_on_output: Some(true),
    ..TimerConfigPatch::default()
  };
  ctl.update_timer_config(&be, "timer-clock", &clock, BASE);
  ctl.dispatch_shortcut_action(&be, A::ToggleCountdownOverlay);
  let seen = |ctl: &ControlState| -> Vec<String> {
    let shown = ctl.timers.iter().filter(|t| ctl.is_timer_on_output(t));
    shown.map(|t| t.id.clone()).collect()
  };
  assert_eq!(seen(&ctl), ["timer-countdown", "timer-clock"]);

  ctl.dispatch_shortcut_action(&be, A::ClearAll);
  assert_eq!(seen(&ctl), [""; 0]);
  let rev = ctl.output.output_state.rev;
  ctl.dispatch_shortcut_action(&be, A::ToggleCountdownOverlay);
  assert_eq!(seen(&ctl), ["timer-countdown"], "the clock stays away");
  assert!(!ctl.output.output_state.cleared.overlay);
  assert!(
    ctl.output.output_state.cleared.message,
    "the rest stays cleared"
  );
  assert_eq!(ctl.output.output_state.timers, ctl.timers);
  assert_eq!(ctl.output.output_state.rev, rev + 1, "one new picture");

  ctl.dispatch_shortcut_action(&be, A::ToggleCountdownOverlay);
  assert_eq!(seen(&ctl), [""; 0]);
}

#[test]
fn control_shdisp_jump() {
  let be = FakeBackend::new();
  let mut ctl = fresh();
  ctl.dispatch_shortcut_action(&be, A::JumpSection3);
  assert_eq!(ctl.active_slide_index, Some(3));
  assert_eq!(ctl.selected_slide_index, Some(3));
  assert_eq!(ctl.status_message, "Live: Slide 4/6");

  ctl.dispatch_shortcut_action(&be, A::JumpSection1);
  assert_eq!(ctl.active_slide_index, Some(0));
  assert_eq!(ctl.selected_slide_index, Some(0));
  assert_eq!(ctl.status_message, "Live: Slide 1/6");

  ctl.dispatch_shortcut_action(&be, A::JumpSection4);
  assert_eq!(ctl.active_slide_index, Some(5));
  assert_eq!(ctl.selected_slide_index, Some(5));
  assert_eq!(ctl.status_message, "Live: Slide 6/6");

  ctl.dispatch_shortcut_action(&be, A::JumpSection5);
  ctl.dispatch_shortcut_action(&be, A::JumpSection9);
  assert_eq!(ctl.active_slide_index, Some(5));
  assert_eq!(ctl.selected_slide_index, Some(5));
  assert_eq!(ctl.status_message, "Live: Slide 6/6");

  let mut ctl = fresh();
  ctl.active_deck = None;
  ctl.active_slide_index = None;
  ctl.selected_slide_index = None;
  ctl.dispatch_shortcut_action(&be, A::JumpSection1);
  assert_eq!(ctl.active_slide_index, None);
  assert_eq!(ctl.selected_slide_index, None);
  assert_eq!(ctl.status_message, "X");
}
