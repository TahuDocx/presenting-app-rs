//! Stage mode on `ControlState`: the canvas, palette, inspector and buttons show the draft and act on it.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::rc::Rc;
use std::sync::Arc;

use presenting_core::types::{StageLayout, TimerKind, TimerStatus, default_stage_layout};
use presenting_core::workspace::StudioMode;
use presenting_ui::bind::Studio;
use presenting_ui::{ControlWindow, StageBoxData, StageBridge};
use serde_json::json;
use slint::{Color, ComponentHandle, Model};
use support::FakeBackend;

const NOW: i64 = 1_700_000_000_000;

/// A studio in Stage mode at a fixed time (10:13:20 PM UTC).
fn open() -> (ControlWindow, Rc<Studio>, Arc<FakeBackend>) {
  i_slint_backend_testing::init_no_event_loop();
  let window = ControlWindow::new().unwrap();
  let be = Arc::new(FakeBackend::new());
  let studio = Studio::new(&window, be.clone());
  studio.set_clock(|| NOW);
  studio.dispatch(|state, _| state.mode = StudioMode::Stage);
  (window, studio, be)
}

fn boxes(window: &ControlWindow) -> Vec<StageBoxData> {
  window.global::<StageBridge>().get_boxes().iter().collect()
}

fn lay(id: &str, name: &str) -> StageLayout {
  StageLayout {
    id: id.to_string(),
    name: name.to_string(),
    ..default_stage_layout()
  }
}

fn rgb(hex: u32) -> Color {
  Color::from_rgb_u8((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

#[test]
fn stagemode_shows_the_active_layout() {
  let (window, _studio, _be) = open();
  let rows = boxes(&window);
  let kinds: Vec<i32> = rows.iter().map(|row| row.kind).collect();
  assert_eq!(kinds, [0, 1, 2, 3, 5, 4]);
  let labels: Vec<&str> = rows.iter().map(|row| row.label.as_str()).collect();
  assert_eq!(
    labels,
    [
      "CURRENT SLIDE",
      "NEXT SLIDE",
      "CLOCK",
      "COUNTDOWN",
      "ELAPSED TIMER",
      "SPEAKER CUE"
    ]
  );
  let bodies: Vec<&str> = rows.iter().map(|row| row.body.as_str()).collect();
  assert_eq!(
    bodies,
    [
      "I once was lost, but now am found\nWas blind, but now I see",
      "My chains are gone,\nI\u{2019}ve been set free",
      "10:13:20 PM",
      "05:00",
      "00:00",
      "Speaker cue / message bar"
    ]
  );
  assert_eq!(
    (rows[0].x, rows[0].y, rows[0].w, rows[0].h),
    (0.025, 0.037, 0.608, 0.563)
  );
  assert_eq!(rows[0].accent, rgb(0xEC9C14));
  assert_eq!(rows[0].fill, rgb(0x14120E));
  assert_eq!(rows[0].radius, 8.0);
  let selected: Vec<bool> = rows.iter().map(|row| row.selected).collect();
  assert_eq!(selected, [true, false, false, false, false, false]);

  let bridge = window.global::<StageBridge>();
  let palette: Vec<_> = bridge.get_palette().iter().collect();
  let titles: Vec<&str> = palette.iter().map(|row| row.title.as_str()).collect();
  assert_eq!(
    titles,
    [
      "Current Slide",
      "Next Slide",
      "Clock (OS Locale)",
      "Countdown Timer",
      "Speaker Message",
      "Elapsed Timer",
      "Custom Text"
    ]
  );
  let active: Vec<bool> = palette.iter().map(|row| row.active).collect();
  assert_eq!(active, [true, true, true, true, true, true, false]);
  assert!(palette[0].selected && !palette[1].selected);
  assert!(bridge.get_has_selection());
  assert_eq!(bridge.get_selected_title(), "Current Slide");
  assert_eq!(
    (
      bridge.get_sel_x(),
      bridge.get_sel_y(),
      bridge.get_sel_w(),
      bridge.get_sel_h()
    ),
    (3, 4, 61, 56)
  );
  assert_eq!((bridge.get_radius_px(), bridge.get_font_pt()), (8, 64));
  assert_eq!(bridge.get_header_label(), "");
  assert_eq!(bridge.get_card_fill(), "#14120E");
  assert_eq!(bridge.get_border_color(), "#EC9C14");
  let names: Vec<String> = bridge.get_layout_names().iter().map(Into::into).collect();
  assert_eq!(names, ["Default Stage"]);
  assert_eq!(bridge.get_layout_index(), 0);
  assert_eq!(bridge.get_layout_name(), "Default Stage");
  assert!(bridge.get_delete_layout_disabled()); // one layout left
  assert!(!bridge.get_remove_item_disabled());
  assert!(!bridge.get_read_only() && !bridge.get_dirty());
  assert_eq!(bridge.get_behavior_clock(), "Auto \u{b7} 12h (10:13:20 PM)");
  assert_eq!(bridge.get_behavior_cross_item(), "Show Next Item");
  assert_eq!(
    bridge.get_behavior_monitor(),
    "Automatic (next free display)"
  );
}

#[test]
fn stagemode_palette_box_and_canvas_clicks_change_the_selection() {
  let (window, studio, _be) = open();
  let bridge = window.global::<StageBridge>();
  bridge.invoke_palette_clicked(1);
  assert!(boxes(&window)[1].selected);
  assert_eq!(bridge.get_selected_title(), "Next Slide");
  assert!(bridge.get_palette().row_data(1).unwrap().selected);
  bridge.invoke_canvas_pressed(0.1, 0.7, 0.01, 0.01);
  bridge.invoke_canvas_released();
  assert!(boxes(&window)[2].selected && !boxes(&window)[1].selected);
  bridge.invoke_canvas_pressed(0.01, 0.5, 0.01, 0.01); // beside every box
  bridge.invoke_canvas_released();
  assert!(!bridge.get_has_selection());
  assert!(bridge.get_remove_item_disabled());
  assert!(boxes(&window).iter().all(|row| !row.selected));
  assert!(studio.state().history.past.is_empty()); // selecting is not an edit
  bridge.invoke_palette_clicked(6); // Custom Text always adds one
  let rows = boxes(&window);
  assert_eq!(rows.len(), 7);
  assert_eq!(
    (rows[6].kind, rows[6].label.as_str(), rows[6].body.as_str()),
    (6, "CUSTOM LABEL", "Stage note")
  );
  assert!(rows[6].selected);
  let custom = bridge.get_palette().row_data(6).unwrap();
  assert!(custom.active && custom.selected);
  assert!(bridge.get_dirty());
  assert!(!bridge.get_remove_item_disabled());
  assert_eq!(studio.state().history.past.len(), 1);
  studio.dispatch(|state, be| {
    state.undo(be);
  });
  assert_eq!(boxes(&window).len(), 6);
  assert!(bridge.get_dirty()); // undo leaves the draft unsaved
  studio.dispatch(|state, be| {
    state.redo(be);
  });
  assert_eq!(boxes(&window).len(), 7);
}

#[test]
fn stagemode_inspector_edits_follow_react() {
  let (window, studio, _be) = open();
  let bridge = window.global::<StageBridge>();
  bridge.invoke_bounds_changed(0, 10);
  assert_eq!(boxes(&window)[0].x, 0.1);
  assert_eq!(bridge.get_sel_x(), 10);
  assert!(bridge.get_dirty());
  let edits = studio.state().history.past.len();
  bridge.invoke_bounds_changed(0, 10); // React's stepper is disabled at its limit
  assert_eq!(studio.state().history.past.len(), edits);
  bridge.invoke_bounds_changed(2, 1); // width has a floor of 4 %
  assert_eq!(boxes(&window)[0].w, 0.04);
  assert_eq!(bridge.get_sel_w(), 4);
  bridge.invoke_radius_changed(12);
  assert_eq!(boxes(&window)[0].radius, 12.0);
  assert_eq!(bridge.get_radius_px(), 12);
  bridge.invoke_font_changed(500);
  assert_eq!(bridge.get_font_pt(), 140);
  bridge.invoke_align_clicked(0);
  assert_eq!(bridge.get_sel_x(), 0);
  bridge.invoke_header_label_edited("Hello".into());
  assert_eq!(boxes(&window)[0].label, "HELLO");
  assert_eq!(bridge.get_header_label(), "Hello");
  bridge.invoke_card_fill_edited("#112233".into());
  assert_eq!(boxes(&window)[0].fill, rgb(0x112233));
  bridge.invoke_card_fill_edited("  ".into()); // empty: the default fill again
  assert_eq!(boxes(&window)[0].fill, rgb(0x14120E));
  assert_eq!(bridge.get_card_fill(), "#14120E");
  bridge.invoke_border_color_edited("#abcdef".into());
  assert_eq!(boxes(&window)[0].accent, rgb(0xABCDEF));
  assert_eq!(bridge.get_border_color(), "#abcdef");
}

#[test]
fn stagemode_refresh_never_overwrites_a_field_being_typed() {
  let (window, studio, _be) = open();
  let bridge = window.global::<StageBridge>();
  bridge.invoke_card_fill_edited("#fff".into());
  assert_eq!(boxes(&window)[0].fill, rgb(0xFFFFFF));
  bridge.set_card_fill("#fff ".into()); // the operator types a space
  bridge.invoke_card_fill_edited("#fff ".into()); // the state keeps the trimmed "#fff"
  assert_eq!(bridge.get_card_fill(), "#fff ");
  studio.dispatch(|_, _| {}); // any other redraw
  assert_eq!(bridge.get_card_fill(), "#fff ");
  bridge.invoke_layout_name_edited("Ban".into());
  bridge.set_layout_name("Band".into()); // typed on, the callback not yet heard
  studio.dispatch(|_, _| {});
  assert_eq!(bridge.get_layout_name(), "Band");
}

#[test]
fn stagemode_buttons_act_on_the_layouts() {
  let (window, studio, be) = open();
  let bridge = window.global::<StageBridge>();
  bridge.invoke_layout_name_edited("Band".into());
  assert!(bridge.get_dirty());
  // Both replies up front: a fake repeats only the last reply, the earlier ones answer once each.
  be.ok(
    "saveStageLayout",
    serde_json::to_value(lay("default-stage", "Band")).unwrap(),
  );
  be.ok(
    "saveStageLayout",
    serde_json::to_value(lay("custom-stage-x", "Custom Stage")).unwrap(),
  );
  bridge.invoke_save_clicked();
  assert_eq!(be.calls_to("saveStageLayout")[0][0]["name"], "Band");
  assert!(!bridge.get_dirty());
  let names: Vec<String> = bridge.get_layout_names().iter().map(Into::into).collect();
  assert_eq!(names, ["Band"]);

  studio.dispatch(|state, _| {
    state.stage_layouts = vec![lay("a", "A"), lay("b", "B")];
    state.active_stage_layout_id = "a".to_string();
  });
  let names: Vec<String> = bridge.get_layout_names().iter().map(Into::into).collect();
  assert_eq!(names, ["A", "B"]);
  assert!(!bridge.get_delete_layout_disabled());
  bridge.invoke_layout_selected(1);
  assert_eq!(studio.state().active_stage_layout_id, "b");
  assert_eq!(bridge.get_layout_index(), 1);
  assert_eq!(bridge.get_layout_name(), "B");

  bridge.invoke_delete_layout_clicked();
  assert!(window.get_danger_open());
  assert_eq!(window.get_danger_title(), "Delete Stage Layout");
  assert_eq!(window.get_danger_confirm_label(), "Delete Layout");
  assert!(be.calls_to("deleteStageLayout").is_empty());

  be.ok(
    "duplicateStageLayout",
    serde_json::to_value(lay("b-copy", "B (Copy)")).unwrap(),
  );
  bridge.invoke_copy_clicked();
  assert_eq!(be.calls_to("duplicateStageLayout"), [json!(["b"])]);
  assert_eq!(bridge.get_layout_name(), "B (Copy)");
  bridge.invoke_new_clicked();
  assert_eq!(bridge.get_layout_name(), "Custom Stage");
  assert_eq!(bridge.get_layout_index(), 3);

  bridge.invoke_remove_item_clicked(); // the first item is selected
  assert_eq!(boxes(&window).len(), 5);
  assert!(boxes(&window).iter().all(|row| row.kind != 0));
}

#[test]
fn stagemode_read_only_library_never_writes() {
  let (window, studio, be) = open();
  let bridge = window.global::<StageBridge>();
  studio.dispatch(|state, _| state.library_lock.read_only = true);
  assert!(bridge.get_read_only());
  assert!(bridge.get_delete_layout_disabled() && bridge.get_remove_item_disabled());
  let before = boxes(&window).len();
  bridge.invoke_palette_clicked(6);
  bridge.invoke_save_clicked();
  bridge.invoke_new_clicked();
  bridge.invoke_copy_clicked();
  bridge.invoke_delete_layout_clicked();
  bridge.invoke_remove_item_clicked();
  bridge.invoke_bounds_changed(0, 10);
  bridge.invoke_align_clicked(0);
  bridge.set_header_label("No".into()); // the field shows what was typed
  bridge.invoke_header_label_edited("No".into());
  assert_eq!(bridge.get_header_label(), ""); // and gets the draft's text back
  bridge.set_layout_name("No".into());
  bridge.invoke_layout_name_edited("No".into());
  assert_eq!(bridge.get_layout_name(), "Default Stage");
  assert_eq!(boxes(&window).len(), before);
  assert!(!bridge.get_dirty());
  assert!(!window.get_danger_open());
  assert!(be.call_names().is_empty());
  assert!(studio.state().history.past.is_empty());
  bridge.invoke_palette_clicked(1); // selecting still works
  assert!(boxes(&window)[1].selected);
  bridge.invoke_canvas_pressed(0.1, 0.7, 0.01, 0.01); // React: a box click selects nothing while read-only
  assert!(!bridge.get_has_selection());
}

#[test]
fn stagemode_clock_and_timers_follow_the_tick() {
  let (window, studio, _be) = open();
  assert_eq!(boxes(&window)[2].body, "10:13:20 PM");
  studio.set_clock(|| NOW + 10_000);
  studio.tick();
  assert_eq!(boxes(&window)[2].body, "10:13:30 PM");
  assert_eq!(
    window.global::<StageBridge>().get_behavior_clock(),
    "Auto \u{b7} 12h (10:13:30 PM)"
  );
  studio.dispatch(|state, _| state.clock_style = presenting_core::timers::ClockStyle::H24);
  assert_eq!(
    window.global::<StageBridge>().get_behavior_clock(),
    "Auto \u{b7} 24h (22:13:30)"
  );
  assert!(!boxes(&window)[4].overrun);
  studio.dispatch(|state, _| {
    for timer in &mut state.timers {
      if timer.kind == TimerKind::Elapsed {
        timer.status = TimerStatus::Running;
        timer.started_at_epoch_ms = Some(NOW);
        timer.elapsed_threshold_ms = Some(5_000.0);
      }
    }
  });
  let row = boxes(&window).remove(4);
  assert_eq!((row.body.as_str(), row.overrun), ("00:10", true));

  // A finished countdown blinks, as on the Stage window.
  let countdown = || {
    let found = boxes(&window).into_iter().find(|row| row.kind == 3);
    let row = found.unwrap();
    (row.body.to_string(), row.blinking)
  };
  assert_eq!(countdown(), ("05:00".to_string(), false));
  studio.dispatch(|state, _| {
    state.timers[0].status = TimerStatus::Running;
    state.timers[0].started_at_epoch_ms = Some(NOW - 600_000);
  });
  assert_eq!(countdown(), ("00:00".to_string(), true));
}
