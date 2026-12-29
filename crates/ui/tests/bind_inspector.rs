//! Inspector on `ControlState`: groups, arrangement, metadata and overlays.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::rc::Rc;
use std::sync::Arc;

use presenting_core::content::Song;
use presenting_core::workspace::InspectorTabId;
use presenting_ui::bind::Studio;
use presenting_ui::state::control::timers::TimerConfigPatch;
use presenting_ui::{ControlWindow, InspectorBridge};
use serde_json::{Value, json};
use slint::{ComponentHandle, Model};
use support::FakeBackend;

/// A saved song with two sections and the given arrangement.
fn song(arrangement: Value) -> Value {
  let mut saved = json!({
    "schemaVersion": 1, "slug": "grace", "title": "Grace", "tags": ["Hymn", "Grace"],
    "collections": [], "arrangement": arrangement, "maxLinesPerSlide": 2,
    "lyricsRaw": "x", "author": "John Newton", "key": "G",
    "sections": [
      {"id": "s1", "label": "Verse 1", "type": "verse", "slides": []},
      {"id": "s2", "label": "Chorus", "type": "chorus", "slides": []}
    ]
  });
  if arrangement.is_null() {
    saved.as_object_mut().unwrap().remove("arrangement");
  }
  saved
}

/// The window on the demo deck, with the song open when `with_song`.
fn open(with_song: bool) -> (Arc<FakeBackend>, ControlWindow, Rc<Studio>) {
  i_slint_backend_testing::init_no_event_loop();
  let backend = Arc::new(FakeBackend::new());
  let window = ControlWindow::new().unwrap();
  let studio = Studio::new(&window, backend.clone());
  studio.dispatch(move |state, _| {
    if with_song {
      let saved: Song = serde_json::from_value(song(Value::Null)).unwrap();
      state.active_song_slug = Some("grace".to_string());
      state.active_song = Some(saved);
    }
  });
  (backend, window, studio)
}

fn strings(model: impl Model<Data = slint::SharedString>) -> Vec<String> {
  model.iter().map(|text| text.to_string()).collect()
}

#[test]
fn inspector_groups_list_the_deck_sections() {
  let (_backend, window, studio) = open(false);
  let bridge = window.global::<InspectorBridge>();
  let rows: Vec<_> = window
    .get_section_rows()
    .iter()
    .map(|row| format!("{}|{}", row.label, row.type_index))
    .collect();
  assert_eq!(rows, ["Verse 1|0", "Chorus|1", "Verse 2|0", "Bridge|2"]);
  assert_eq!(bridge.get_type_options().row_count(), 8);
  bridge.invoke_type_selected(1, 2);
  let state = studio.state();
  let deck = state.active_deck.as_ref().unwrap();
  assert_eq!(deck.sections[1].section_type, "bridge");
  assert_eq!(window.get_section_rows().row_data(1).unwrap().type_index, 2);
}

#[test]
fn inspector_arrangement_edits_the_song() {
  let (backend, window, studio) = open(true);
  let bridge = window.global::<InspectorBridge>();
  assert!(bridge.get_has_song());
  assert!(!bridge.get_custom_arrangement());
  let labels: Vec<_> = bridge.get_arrangement().iter().map(|c| c.label).collect();
  assert_eq!(labels, ["Verse 1", "Chorus"]);
  assert_eq!(bridge.get_add_lines().row_count(), 1);
  // Replies are consumed in order: one per edit below.
  backend.ok(
    "setSongArrangement",
    song(json!(["Verse 1", "Chorus", "Chorus"])),
  );
  backend.ok(
    "setSongArrangement",
    song(json!(["Chorus", "Verse 1", "Chorus"])),
  );
  backend.ok("setSongArrangement", song(Value::Null));
  bridge.invoke_add_section("Chorus".into());
  assert_eq!(
    backend.calls_to("setSongArrangement"),
    [json!(["grace", ["Verse 1", "Chorus", "Chorus"]])]
  );
  assert!(bridge.get_custom_arrangement());
  assert_eq!(bridge.get_arrangement().row_count(), 3);
  bridge.invoke_move_section(0, 1);
  assert_eq!(
    backend.calls_to("setSongArrangement")[1],
    json!(["grace", ["Chorus", "Verse 1", "Chorus"]])
  );
  bridge.invoke_reset_arrangement();
  assert_eq!(
    backend.calls_to("setSongArrangement")[2],
    json!(["grace", null])
  );
  assert!(!bridge.get_custom_arrangement());
  assert!(studio.state().active_song.is_some());
}

#[test]
fn inspector_read_only_library_changes_nothing() {
  let (backend, window, studio) = open(true);
  studio.dispatch(|state, _| state.library_lock.read_only = true);
  let bridge = window.global::<InspectorBridge>();
  assert!(bridge.get_read_only());
  bridge.invoke_add_section("Chorus".into());
  bridge.invoke_move_section(0, 1);
  bridge.invoke_reset_arrangement();
  assert!(backend.calls_to("setSongArrangement").is_empty());
}

#[test]
fn inspector_metadata_and_settings() {
  let (backend, window, studio) = open(true);
  let bridge = window.global::<InspectorBridge>();
  bridge.invoke_tab_selected(2);
  assert_eq!(studio.state().inspector_tab, InspectorTabId::Metadata);
  assert_eq!(bridge.get_active_tab(), 2);
  assert_eq!(bridge.get_meta_author(), "John Newton");
  assert_eq!(bridge.get_meta_key(), "Key: G");
  assert_eq!(bridge.get_meta_ccli(), "22025");
  assert_eq!(strings(bridge.get_meta_tags()), ["Hymn", "Grace"]);
  backend.ok("updateLibrarySettings", json!({}));
  bridge.invoke_end_of_deck_selected(2);
  assert_eq!(bridge.get_end_of_deck_index(), 2);
  bridge.invoke_empty_slide_selected(3);
  assert_eq!(bridge.get_empty_slide_index(), 3);
  bridge.invoke_edit_properties();
  let target = studio.state().song_properties_target.clone();
  assert_eq!(target.map(|song| song.slug), Some("grace".to_string()));
}

#[test]
fn inspector_countdown_row_reads_as_the_output() {
  const NOW: i64 = 1_700_000_000_000;
  let (_backend, window, studio) = open(false);
  let bridge = window.global::<InspectorBridge>();
  let row = || {
    let text = bridge.get_countdown_display().to_string();
    (text, bridge.get_countdown_live())
  };
  studio.set_clock(|| NOW);
  studio.dispatch(|state, be| {
    let end = Some(Some("Welcome".to_string()));
    let patch = TimerConfigPatch {
      end_message: end,
      ..TimerConfigPatch::default()
    };
    state.update_timer_config(be, "timer-countdown", &patch, NOW);
    state.toggle_timer_start_pause(be, Some("timer-countdown"), NOW);
  });
  assert_eq!(row(), ("05:00".to_string(), false));
  studio.set_clock(|| NOW + 10_000);
  studio.tick();
  assert_eq!(row(), ("04:50".to_string(), false));
  studio.set_clock(|| NOW + 300_000);
  studio.tick();
  assert_eq!(row(), ("Welcome".to_string(), false));
  // A timer on the output goes before the countdown.
  studio.dispatch(|state, be| state.toggle_timer_output(be, "timer-elapsed"));
  assert_eq!(row(), ("00:00".to_string(), true));
  bridge.invoke_clear_layer("overlay".into());
  assert_eq!(row(), ("Welcome".to_string(), false));
}

#[test]
fn inspector_overlays_follow_the_output() {
  let (_backend, window, _studio) = open(false);
  let bridge = window.global::<InspectorBridge>();
  assert_eq!(bridge.get_countdown_display(), "05:00");
  assert!(!bridge.get_ticker_live());
  bridge.invoke_clear_layer("content".into());
  assert_eq!(bridge.get_content_badge(), "Cleared");
  bridge.invoke_clear_layer("bg".into());
  assert_eq!(bridge.get_bg_badge(), "Cleared");
}
