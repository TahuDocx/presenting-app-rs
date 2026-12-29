//! Timers tab and bin header on `ControlState`: rows, adjust pane, drafts and tick.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::rc::Rc;
use std::sync::Arc;

use presenting_core::types::{TimerKind, TimerState, TimerStatus};
use presenting_ui::bind::Studio;
use presenting_ui::state::output::ClearLayerTarget;
use presenting_ui::{ControlWindow, TimersBridge};
use slint::{ComponentHandle, Model};
use support::FakeBackend;

const NOW: i64 = 1_700_000_000_000;

fn open() -> (ControlWindow, Rc<Studio>, Arc<FakeBackend>) {
  i_slint_backend_testing::init_no_event_loop();
  let window = ControlWindow::new().unwrap();
  let be = Arc::new(FakeBackend::new());
  let studio = Studio::new(&window, be.clone());
  studio.set_clock(|| NOW);
  studio.dispatch(|_, _| {});
  (window, studio, be)
}

fn timer(studio: &Studio, index: usize) -> TimerState {
  studio.state().timers[index].clone()
}

fn display(window: &ControlWindow, index: usize) -> String {
  window.get_timers().row_data(index).unwrap().display.into()
}

#[test]
fn bind_timers_rows_and_pane_show_the_state() {
  let (window, studio, _be) = open();
  let rows: Vec<_> = window.get_timers().iter().collect();
  let labels: Vec<&str> = rows.iter().map(|row| row.label.as_str()).collect();
  assert_eq!(
    labels,
    ["Pre-Service", "Start 10:00", "Sermon", "System Clock"]
  );
  assert_eq!(rows[0].display, "05:00");
  assert!(rows[0].is_selected);
  assert!(!rows[3].is_running); // the clock row has no pause button
  let bridge = window.global::<TimersBridge>();
  assert_eq!(bridge.get_selected_index(), 0);
  assert_eq!(bridge.get_mode_index(), 0);
  assert_eq!(bridge.get_duration_draft(), "05:00");
  assert!(bridge.get_time_editable());
  assert!(bridge.get_has_target());
  assert!(bridge.get_header_visible());
  assert!(!bridge.get_header_running());
  assert_eq!(bridge.get_auto_label(), "Auto (12h)");

  // A computer that writes the time as in Indonesian.
  assert!(rows[3].display.ends_with('M'), "{}", rows[3].display);
  studio.dispatch(|state, _| {
    state.clock_style = presenting_core::timers::ClockStyle {
      uses_12h: false,
      separator: '.',
    };
  });
  assert_eq!(bridge.get_auto_label(), "Auto (24h)");
  assert_eq!(bridge.get_clock_12h().row_data(3), Some(false));
  let clock = display(&window, 3);
  assert!(clock.len() == 8 && clock.contains('.'), "{clock}");
}

#[test]
fn bind_timers_start_and_the_tick_redraws_without_the_backend() {
  let (window, studio, be) = open();
  let bridge = window.global::<TimersBridge>();
  bridge.invoke_header_clicked();
  assert_eq!(timer(&studio, 0).status, TimerStatus::Running);
  assert!(bridge.get_header_running());
  assert!(bridge.get_running());
  assert!(window.get_timers().row_data(0).unwrap().is_running);
  let calls = be.call_names().len();
  studio.set_clock(|| NOW + 10_000);
  studio.tick();
  assert_eq!(display(&window, 0), "04:50");
  assert_eq!(be.call_names().len(), calls);
  bridge.invoke_start_pause_clicked();
  assert_eq!(timer(&studio, 0).status, TimerStatus::Paused);
  bridge.invoke_reset_clicked();
  assert_eq!(timer(&studio, 0).status, TimerStatus::Idle);
  assert_eq!(display(&window, 0), "05:00");
  bridge.invoke_play_clicked(2);
  assert_eq!(timer(&studio, 2).status, TimerStatus::Running);
}

#[test]
fn bind_timers_row_is_red_past_the_limit_and_blinks_while_it_runs() {
  let (window, studio, _be) = open();
  let row = || {
    let row = window.get_timers().row_data(2).unwrap();
    (row.overrun, row.blinking)
  };
  studio.dispatch(|state, _| state.timers[2].elapsed_threshold_ms = Some(5_000.0));
  window.global::<TimersBridge>().invoke_play_clicked(2);
  assert_eq!(row(), (false, false));
  studio.set_clock(|| NOW + 9_000);
  studio.tick();
  assert_eq!(row(), (true, true));
  window.global::<TimersBridge>().invoke_play_clicked(2); // pause
  assert_eq!(row(), (true, false));
}

#[test]
fn bind_timers_row_of_a_finished_countdown_blinks_until_reset() {
  let (window, studio, _be) = open();
  let bridge = window.global::<TimersBridge>();
  bridge.invoke_play_clicked(0);
  studio.set_clock(|| NOW + 300_000);
  studio.tick();
  assert_eq!(display(&window, 0), "00:00");
  assert!(window.get_timers().row_data(0).unwrap().blinking);
  bridge.invoke_reset_clicked();
  assert!(!window.get_timers().row_data(0).unwrap().blinking);
}

#[test]
fn bind_timers_out_is_lit_only_while_the_timer_can_be_seen() {
  let (window, studio, _be) = open();
  let bridge = window.global::<TimersBridge>();
  let lit = || {
    let rows = window.get_timers();
    let row = |index| rows.row_data(index).unwrap().show_output;
    (row(0), row(3), bridge.get_show_out())
  };
  bridge.invoke_out_clicked(0);
  bridge.invoke_out_clicked(3);
  assert_eq!(lit(), (true, true, true));
  studio.dispatch(|state, be| state.output.clear_layer(be, ClearLayerTarget::Overlay));
  assert_eq!(lit(), (false, false, false));
  bridge.invoke_adjust_out_clicked();
  assert_eq!(lit(), (true, false, true), "only the one asked for");
  bridge.invoke_out_clicked(3);
  assert_eq!(lit(), (true, true, true));
  bridge.invoke_out_clicked(0);
  assert_eq!(lit(), (false, true, false));
}

#[test]
fn bind_timers_typed_fields_are_saved_before_the_next_action() {
  let (window, studio, _be) = open();
  let bridge = window.global::<TimersBridge>();
  bridge.set_duration_draft("10:00".into());
  bridge.invoke_draft_accepted();
  assert_eq!(timer(&studio, 0).duration_ms, Some(600_000.0));
  bridge.set_end_draft("  Welcome  ".into());
  bridge.invoke_row_clicked(2); // saved to the timer it was typed for
  assert_eq!(timer(&studio, 0).end_message.as_deref(), Some("Welcome"));
  assert_eq!(bridge.get_selected_index(), 2);
  assert_eq!(bridge.get_mode_index(), 2);
  assert!(!bridge.get_time_editable());
  assert_eq!(bridge.get_readout(), "00:00");
  assert_eq!(bridge.get_end_draft(), "");
  bridge.set_threshold_draft("45:00".into());
  bridge.invoke_draft_accepted();
  assert_eq!(timer(&studio, 2).elapsed_threshold_ms, Some(2_700_000.0));
  bridge.set_threshold_draft("abc".into());
  bridge.invoke_draft_accepted();
  assert_eq!(timer(&studio, 2).elapsed_threshold_ms, Some(2_700_000.0));
  bridge.set_threshold_draft("".into());
  bridge.invoke_draft_accepted();
  assert_eq!(timer(&studio, 2).elapsed_threshold_ms, None);
  bridge.invoke_row_clicked(1);
  assert_eq!(bridge.get_duration_draft(), "10:00");
  bridge.set_duration_draft("11:15".into());
  bridge.invoke_draft_accepted();
  assert_eq!(timer(&studio, 1).target_time_text.as_deref(), Some("11:15"));
}

#[test]
fn bind_timers_pane_buttons_change_the_selected_timer() {
  let (window, studio, _be) = open();
  let bridge = window.global::<TimersBridge>();
  let before = timer(&studio, 0);
  bridge.invoke_adjust_out_clicked();
  bridge.invoke_adjust_stage_clicked();
  bridge.invoke_overrun_clicked();
  bridge.invoke_placement_chosen(3);
  let after = timer(&studio, 0);
  assert_eq!(after.show_on_output, !before.show_on_output);
  assert_eq!(after.show_on_stage, !before.show_on_stage);
  assert_eq!(after.allow_overrun, Some(true));
  assert_eq!(bridge.get_placement_index(), 3);
  assert_eq!(bridge.get_show_out(), after.show_on_output);
  bridge.invoke_out_clicked(1);
  bridge.invoke_stage_clicked(1);
  assert_eq!(timer(&studio, 1).show_on_output, !before.show_on_output);
  bridge.invoke_nudge_clicked(1);
  assert_eq!(display(&window, 0), "06:00");
  bridge.invoke_kind_chosen(2);
  assert_eq!(timer(&studio, 0).kind, TimerKind::Elapsed);
  bridge.invoke_hide_clicked();
  assert!(!timer(&studio, 0).show_on_output && !timer(&studio, 0).show_on_stage);
}

#[test]
fn bind_timers_clock_format_and_presets() {
  let (window, studio, _be) = open();
  let bridge = window.global::<TimersBridge>();
  bridge.invoke_format_clicked(3);
  assert_eq!(bridge.get_clock_12h().row_data(3), Some(false));
  bridge.invoke_row_clicked(3);
  assert_eq!(bridge.get_clock_format_index(), 2);
  assert!(bridge.get_header_visible()); // the header never drives the clock
  bridge.invoke_clock_format_chosen(0);
  assert_eq!(bridge.get_clock_12h().row_data(3), Some(true));
  bridge.invoke_preset_clicked(15); // the clock is selected: the first countdown gets it
  assert_eq!(studio.state().selected_timer_id, "timer-countdown");
  assert_eq!(timer(&studio, 0).duration_ms, Some(900_000.0));
  bridge.invoke_target_clicked();
  assert_eq!(studio.state().selected_timer_id, "timer-countdown-to");
  assert_eq!(timer(&studio, 1).target_time_text.as_deref(), Some("10:30"));
  assert_eq!(timer(&studio, 1).status, TimerStatus::Running);
}
