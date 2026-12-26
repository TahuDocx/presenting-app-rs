//! state_output_setters -- `OutputStore` setter tests (card 087).
//! Layer: ui tests  Rank: -

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use presenting_core::types::{
  InitialOutputMode, OutputDeckArrangement, OutputDeckSection, StageLayout, Template,
  default_stage_layout, default_template,
};
use presenting_ui::state::output::OutputStore;
use serde_json::json;
use support::FakeBackend;

fn fixture_sections() -> Vec<OutputDeckSection> {
  serde_json::from_value(json!([
    {
      "index": 0,
      "label": "Verse 1",
      "type": "verse",
      "colorCss": "#2563eb",
      "active": true
    }
  ]))
  .unwrap()
}

fn fixture_arrangement() -> OutputDeckArrangement {
  serde_json::from_value(json!({
    "songSlug": "a",
    "songTitle": "A",
    "hasCustomArrangement": false,
    "order": ["Verse 1"],
    "availableSections": [
      {
        "label": "Verse 1",
        "type": "verse",
        "colorCss": "#2563eb"
      }
    ]
  }))
  .unwrap()
}

#[test]
fn state_output_setters_deck_sections() {
  let mut store = OutputStore::new();
  let fake = FakeBackend::new();
  let sections = fixture_sections();
  let arr = fixture_arrangement();

  store.set_deck_sections(&fake, sections.clone(), None);
  assert_eq!(store.output_state.rev, 1);
  assert_eq!(fake.calls_to("broadcastOutput").len(), 1);
  assert_eq!(store.output_state.deck_arrangement, None);

  store.set_deck_sections(&fake, sections.clone(), None);
  assert_eq!(store.output_state.rev, 1);
  assert_eq!(fake.calls_to("broadcastOutput").len(), 1);

  store.set_deck_sections(&fake, sections.clone(), Some(None));
  assert_eq!(store.output_state.rev, 1);
  assert_eq!(fake.calls_to("broadcastOutput").len(), 1);
  assert_eq!(store.output_state.deck_arrangement, None);

  store.set_deck_sections(&fake, sections.clone(), Some(Some(arr.clone())));
  assert_eq!(store.output_state.rev, 2);
  assert_eq!(fake.calls_to("broadcastOutput").len(), 2);

  let mut arr_read_only_false = arr.clone();
  arr_read_only_false.read_only = Some(false);
  store.set_deck_sections(&fake, sections.clone(), Some(Some(arr_read_only_false)));
  assert_eq!(store.output_state.rev, 2);
  assert_eq!(fake.calls_to("broadcastOutput").len(), 2);

  let mut arr_chorus = arr;
  arr_chorus.order = vec!["Chorus".to_string()];
  store.set_deck_sections(&fake, sections.clone(), Some(Some(arr_chorus)));
  assert_eq!(store.output_state.rev, 3);
  assert_eq!(fake.calls_to("broadcastOutput").len(), 3);

  let mut sections_inactive = sections;
  sections_inactive[0].active = false;
  store.set_deck_sections(&fake, sections_inactive, None);
  assert_eq!(store.output_state.rev, 4);
  assert_eq!(fake.calls_to("broadcastOutput").len(), 4);
  assert_eq!(
    store
      .output_state
      .deck_arrangement
      .as_ref()
      .unwrap()
      .as_ref()
      .unwrap()
      .order,
    vec!["Chorus"]
  );
}

#[test]
fn state_output_setters_safe_area() {
  let mut store = OutputStore::new();
  let fake = FakeBackend::new();

  store.set_safe_area_pct(&fake, 20.0);
  assert_eq!(store.output_state.safe_area_pct, Some(15.0));
  assert_eq!(store.output_state.rev, 1);

  store.set_safe_area_pct(&fake, -3.0);
  assert_eq!(store.output_state.safe_area_pct, Some(0.0));
  assert_eq!(store.output_state.rev, 2);

  store.set_safe_area_pct(&fake, f64::NAN);
  assert_eq!(store.output_state.safe_area_pct, Some(0.0));
  assert_eq!(store.output_state.rev, 3);

  store.set_safe_area_pct(&fake, 7.5);
  assert_eq!(store.output_state.safe_area_pct, Some(7.5));
  assert_eq!(store.output_state.rev, 4);

  store.set_safe_area_pct(&fake, f64::INFINITY);
  assert_eq!(store.output_state.safe_area_pct, Some(0.0));
  assert_eq!(store.output_state.rev, 5);
  assert_eq!(fake.calls_to("broadcastOutput").len(), 5);
}

#[test]
fn state_output_setters_simple() {
  let mut store = OutputStore::new();
  let fake = FakeBackend::new();

  store.set_timers(&fake, vec![]);
  assert!(store.output_state.timers.is_empty());
  assert_eq!(store.output_state.rev, 1);

  let mut tpl: Template = default_template();
  tpl.id = "custom-tpl".to_string();
  tpl.name = "Custom".to_string();
  store.set_template(&fake, tpl.clone());
  assert_eq!(store.output_state.template, tpl);
  assert_eq!(store.output_state.rev, 2);

  let mut stage: StageLayout = default_stage_layout();
  stage.id = "custom-stage".to_string();
  store.set_stage_layout(&fake, stage.clone());
  assert_eq!(store.output_state.stage_layout.as_ref(), Some(&stage));
  assert_eq!(store.output_state.rev, 3);
  assert_eq!(fake.calls_to("broadcastOutput").len(), 3);

  store.reset_output();
  assert_eq!(store.output_state.rev, 0);
  assert_eq!(store.output_state.safe_area_pct, Some(0.0));
  assert_eq!(
    store.output_state.idle_output,
    Some(Some(InitialOutputMode::Black))
  );
  assert_eq!(fake.calls_to("broadcastOutput").len(), 3);
}
