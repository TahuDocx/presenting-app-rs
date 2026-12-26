#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use presenting_core::content::{DeckItem, Section, Slide, Song};
use presenting_core::types::default_template;
use presenting_ui::state::control::ControlState;
use presenting_ui::state::output::PresentSlideOptions;
use serde_json::{Value, json};
use support::FakeBackend;

fn song_json() -> Value {
  json!({
    "schemaVersion": 1,
    "slug": "grace",
    "title": "Grace",
    "tags": [],
    "collections": [],
    "lyricsRaw": "",
    "sectionTypes": {"Verse 1": "verse"},
    "sections": [
      {"id": "sec-bridge", "label": "Bridge", "type": "bridge", "slides": [{"id": "ag-b-1", "lines": ["x"]}]},
      {"id": "sec-other", "label": "Other", "type": "verse", "slides": []}
    ]
  })
}

fn song_fixture() -> Song {
  serde_json::from_value(song_json()).unwrap()
}

fn ids(ctl: &ControlState) -> Vec<Vec<&str>> {
  ctl
    .active_deck
    .as_ref()
    .unwrap()
    .sections
    .iter()
    .map(|s| s.slides.iter().map(|sl| sl.id.as_str()).collect())
    .collect()
}

#[test]
fn control_deck_edit_section_type() {
  // Step 1: no song, unknown section id.
  let be = FakeBackend::new();
  let mut ctl = ControlState::new();
  ctl.set_section_type(&be, "sec-bridge", "tag");
  assert_eq!(
    ctl.active_deck.as_ref().unwrap().sections[3].section_type,
    "tag"
  );
  assert!(be.call_names().is_empty());
  let before = ctl.active_deck.clone();
  ctl.set_section_type(&be, "nope", "tag");
  assert_eq!(ctl.active_deck, before);
  assert!(be.call_names().is_empty());

  // Step 2: saved song, persisted with the section label.
  let be = FakeBackend::new();
  let mut ctl = ControlState::new();
  ctl.active_song = Some(song_fixture());
  ctl.active_song_slug = Some("grace".to_string());
  be.ok("setSongSectionType", song_json());
  ctl.set_section_type(&be, "sec-bridge", "chorus");
  assert_eq!(
    be.calls_to("setSongSectionType"),
    vec![json!(["grace", "Bridge", "chorus"])]
  );
  let song = ctl.active_song.as_ref().unwrap();
  assert_eq!(
    serde_json::to_value(&song.section_types).unwrap(),
    json!({"Verse 1": "verse", "Bridge": "chorus"})
  );
  let types: Vec<(String, String)> = song
    .sections
    .iter()
    .map(|s| (s.id.clone(), s.section_type.clone()))
    .collect();
  assert_eq!(
    types,
    vec![
      ("sec-bridge".to_string(), "chorus".to_string()),
      ("sec-other".to_string(), "verse".to_string())
    ]
  );
  assert_eq!(
    ctl.active_deck.as_ref().unwrap().sections[3].section_type,
    "chorus"
  );

  // Step 3: song without section_types creates the map.
  let be = FakeBackend::new();
  let mut ctl = ControlState::new();
  let mut plain = song_fixture();
  plain.section_types = None;
  ctl.active_song = Some(plain);
  ctl.active_song_slug = Some("grace".to_string());
  be.ok("setSongSectionType", song_json());
  ctl.set_section_type(&be, "sec-bridge", "tag");
  assert_eq!(
    serde_json::to_value(&ctl.active_song.as_ref().unwrap().section_types).unwrap(),
    json!({"Bridge": "tag"})
  );

  // Step 4: blank section stays local, nothing persisted, song types unchanged.
  let be = FakeBackend::new();
  let mut ctl = ControlState::new();
  ctl.active_deck.as_mut().unwrap().sections.push(Section {
    id: "sec-blank-1".into(),
    label: "Blank".into(),
    section_type: "other".into(),
    slides: vec![Slide {
      id: "bl-1".into(),
      lines: vec![String::new()],
      ..Slide::default()
    }],
  });
  ctl.active_song = Some(song_fixture());
  ctl.active_song_slug = Some("grace".to_string());
  ctl.set_section_type(&be, "sec-blank-1", "tag");
  assert_eq!(
    ctl.active_deck.as_ref().unwrap().sections[4].section_type,
    "tag"
  );
  let song = ctl.active_song.as_ref().unwrap();
  assert_eq!(
    serde_json::to_value(&song.section_types).unwrap(),
    json!({"Verse 1": "verse"})
  );
  let types: Vec<(String, String)> = song
    .sections
    .iter()
    .map(|s| (s.id.clone(), s.section_type.clone()))
    .collect();
  assert_eq!(
    types,
    vec![
      ("sec-bridge".to_string(), "bridge".to_string()),
      ("sec-other".to_string(), "verse".to_string())
    ]
  );
  assert!(be.call_names().is_empty());

  // Step 5: no slug means no persistence, but the song map still changes.
  let be = FakeBackend::new();
  let mut ctl = ControlState::new();
  ctl.active_song = Some(song_fixture());
  ctl.active_song_slug = None;
  ctl.set_section_type(&be, "sec-bridge", "verse");
  assert!(be.call_names().is_empty());
  assert_eq!(
    serde_json::to_value(&ctl.active_song.as_ref().unwrap().section_types).unwrap(),
    json!({"Verse 1": "verse", "Bridge": "verse"})
  );

  // Step 6: a failed save keeps the local change and reports one error toast.
  let be = FakeBackend::new();
  be.fail("setSongSectionType", "INTERNAL", "");
  let mut ctl = ControlState::new();
  ctl.active_song = Some(song_fixture());
  ctl.active_song_slug = Some("grace".to_string());
  ctl.set_section_type(&be, "sec-bridge", "chorus");
  assert_eq!(ctl.toasts.toasts.len(), 1);
  assert_eq!(ctl.toasts.toasts[0].title, "Failed to save section type");
  assert_eq!(format!("{:?}", ctl.toasts.toasts[0].tone), "Error");
  assert_eq!(
    ctl.active_deck.as_ref().unwrap().sections[3].section_type,
    "chorus"
  );
}

#[test]
fn control_deck_edit_slides() {
  let be = FakeBackend::new();
  let mut ctl = ControlState::new();
  ctl.present_slide_at(&be, 2, &PresentSlideOptions::default());

  // Step 1: duplicate the first verse slide.
  ctl.duplicate_slide("ag-v1-1");
  assert_eq!(
    ids(&ctl),
    vec![
      vec!["ag-v1-1", "ag-v1-1-copy-1", "ag-v1-2"],
      vec!["ag-c-1"],
      vec!["ag-v2-1", "ag-v2-2"],
      vec!["ag-b-1"]
    ]
  );
  {
    let deck = ctl.active_deck.as_ref().unwrap();
    assert_eq!(
      deck.sections[0].slides[1].lines,
      deck.sections[0].slides[0].lines
    );
  }
  assert_eq!(ctl.active_slide_index, Some(3));
  assert_eq!(ctl.selected_slide_index, Some(3));
  assert_eq!(ctl.status_message, "Live: Slide 3/6");

  // Step 2: second copy gets the next free suffix.
  ctl.duplicate_slide("ag-v1-1");
  assert_eq!(
    ids(&ctl)[0],
    vec!["ag-v1-1", "ag-v1-1-copy-2", "ag-v1-1-copy-1", "ag-v1-2"]
  );
  assert_eq!(ctl.active_slide_index, Some(4));
  assert_eq!(ctl.selected_slide_index, Some(4));

  // Step 3: delete a copy before the live slide.
  ctl.delete_slide("ag-v1-1-copy-2");
  assert_eq!(ids(&ctl)[0], vec!["ag-v1-1", "ag-v1-1-copy-1", "ag-v1-2"]);
  assert_eq!(ctl.active_slide_index, Some(3));
  assert_eq!(ctl.selected_slide_index, Some(3));

  // Step 4: delete the live slide.
  ctl.delete_slide("ag-c-1");
  assert!(ids(&ctl)[1].is_empty());
  assert_eq!(ctl.active_slide_index, None);
  assert_eq!(ctl.selected_slide_index, Some(3));

  // Step 5: unknown ids change nothing.
  let before = ctl.active_deck.clone();
  let (active, selected) = (ctl.active_slide_index, ctl.selected_slide_index);
  ctl.duplicate_slide("nope");
  ctl.delete_slide("nope");
  assert_eq!(ctl.active_deck, before);
  assert_eq!(ctl.active_slide_index, active);
  assert_eq!(ctl.selected_slide_index, selected);

  // Step 6: status line is never touched by these calls.
  assert_eq!(ctl.status_message, "Live: Slide 3/6");
}

#[test]
fn control_deck_edit_index_cases() {
  // Deleting after the live slide, then the selected slide, moves the indices.
  let mut ctl = ControlState::new();
  ctl.active_slide_index = Some(1);
  ctl.selected_slide_index = Some(4);
  ctl.delete_slide("ag-v2-2");
  assert_eq!(ids(&ctl)[2], vec!["ag-v2-1"]);
  assert_eq!(ctl.active_slide_index, Some(1));
  assert_eq!(ctl.selected_slide_index, Some(4));
  ctl.delete_slide("ag-b-1");
  assert!(ids(&ctl)[3].is_empty());
  assert_eq!(ctl.active_slide_index, Some(1));
  assert_eq!(ctl.selected_slide_index, Some(3));

  // Deleting before the live slide shifts it down; selection clamps by position.
  let mut ctl = ControlState::new();
  ctl.active_slide_index = Some(5);
  ctl.selected_slide_index = Some(1);
  ctl.delete_slide("ag-v1-1");
  assert_eq!(ctl.active_slide_index, Some(4));
  assert_eq!(ctl.selected_slide_index, Some(0));

  // No live slide: duplicating keeps it unset and moves the selection.
  let mut ctl = ControlState::new();
  ctl.active_slide_index = None;
  ctl.selected_slide_index = Some(3);
  ctl.duplicate_slide("ag-v1-2");
  assert_eq!(ctl.active_slide_index, None);
  assert_eq!(ctl.selected_slide_index, Some(4));

  // Deleting the only slide clears both indices.
  let mut ctl = ControlState::new();
  ctl.active_deck = Some(
    serde_json::from_value::<DeckItem>(json!({
      "id": "x",
      "kind": "presentation",
      "title": "X",
      "sections": [
        {"id": "s", "label": "S", "type": "other", "slides": [{"id": "only", "lines": []}]}
      ]
    }))
    .unwrap(),
  );
  ctl.active_slide_index = Some(0);
  ctl.selected_slide_index = Some(0);
  ctl.delete_slide("only");
  assert_eq!(ctl.active_slide_index, None);
  assert_eq!(ctl.selected_slide_index, None);
  assert!(ids(&ctl)[0].is_empty());

  // Duplicate keeps every field of the original except the id.
  let original = Slide {
    id: "p1".into(),
    lines: vec!["l".into()],
    notes: Some("n".into()),
    dwell_ms: Some(5),
    elements: Some(vec![default_template().elements[0].clone()]),
    ..Slide::default()
  };
  let mut ctl = ControlState::new();
  ctl.active_deck = Some(
    serde_json::from_value::<DeckItem>(json!({
      "id": "x",
      "kind": "presentation",
      "title": "X",
      "sections": [
        {"id": "s", "label": "S", "type": "other", "slides": [serde_json::to_value(&original).unwrap()]}
      ]
    }))
    .unwrap(),
  );
  ctl.duplicate_slide("p1");
  assert_eq!(
    ctl.active_deck.as_ref().unwrap().sections[0].slides[1],
    Slide {
      id: "p1-copy-1".into(),
      ..original.clone()
    }
  );

  // No deck: every edit is a no-op with no backend call.
  let be = FakeBackend::new();
  let mut ctl = ControlState::new();
  ctl.active_deck = None;
  ctl.duplicate_slide("x");
  ctl.delete_slide("x");
  ctl.set_section_type(&be, "s", "x");
  assert!(ctl.active_deck.is_none());
  assert!(be.call_names().is_empty());
}

#[test]
fn control_deck_edit_lock() {
  let be = FakeBackend::new();
  let mut ctl = ControlState::new();
  ctl.present_slide_at(&be, 0, &PresentSlideOptions::default());
  assert_eq!(ctl.output.output_state.freeze, None);
  let rev0 = ctl.output.output_state.rev;

  ctl.toggle_output_lock(&be);
  assert!(ctl.output_locked);
  assert_eq!(ctl.status_message, "Output locked");
  assert_eq!(ctl.output.output_state.freeze, Some(true));
  assert_eq!(ctl.output.output_state.rev, rev0 + 1);

  ctl.present_slide_at(&be, 3, &PresentSlideOptions::default());
  assert_eq!(ctl.selected_slide_index, Some(3));
  assert_eq!(ctl.active_slide_index, Some(0));
  assert_eq!(
    ctl.status_message,
    "Output locked \u{2014} unlock to change live slide"
  );
  assert_eq!(ctl.output.output_state.rev, rev0 + 1);

  ctl.step_slide(&be, presenting_core::group_colors::TransportDirection::Next);
  assert_eq!(
    ctl.status_message,
    "Output locked \u{2014} unlock to advance"
  );
  assert_eq!(ctl.active_slide_index, Some(0));
  assert_eq!(ctl.output.output_state.rev, rev0 + 1);

  ctl.toggle_output_lock(&be);
  assert!(!ctl.output_locked);
  assert_eq!(ctl.status_message, "Output unlocked");
  assert_eq!(ctl.output.output_state.freeze, Some(false));
  assert_eq!(ctl.output.output_state.rev, rev0 + 2);
}
