#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use presenting_core::bible::BibleVerse;
use presenting_core::content::DeckItemKind;
use presenting_core::service::{ServiceItem, ServiceItemKind, ServicePlaylist};
use presenting_core::settings::LibrarySettings;
use presenting_core::types::ShowState;
use presenting_ui::state::control::{
  ActiveBiblePassage, BibleDisplayPatch, ControlState, LiveSlide,
};
use presenting_ui::state::toasts::ToastTone;
use serde_json::json;
use support::FakeBackend;

fn v(verse: u32, text: &str) -> BibleVerse {
  serde_json::from_value(json!({
    "bookId": 43,
    "bookName": "John",
    "chapter": 3,
    "verse": verse,
    "text": text
  }))
  .unwrap()
}

fn sample_verses() -> Vec<BibleVerse> {
  vec![
    v(16, "For God so loved"),
    v(17, "For God sent not"),
    v(18, "He that believeth"),
  ]
}

fn setup_state() -> ControlState {
  let mut state = ControlState::new();
  state.now_ms = 1_000_000;
  state.settings.library.verses_per_slide = 2;
  state.settings.library.show_verse_numbers = false;
  state.settings.library.autosave_interval_ms = 1500;
  state
}

fn setup_queue_backend() -> FakeBackend {
  let be = FakeBackend::new();
  be.ok(
    "savePlaylist",
    json!({
      "schemaVersion": 1,
      "id": "pl-a",
      "name": "Sunday",
      "createdAt": "2026-01-01T00:00:00.000Z",
      "updatedAt": "2026-01-01T00:00:00.000Z",
      "items": []
    }),
  );
  be.ok(
    "createPlaylist",
    json!({
      "schemaVersion": 1,
      "id": "pl-n",
      "name": "A",
      "createdAt": "2026-01-01T00:00:00.000Z",
      "updatedAt": "2026-01-01T00:00:00.000Z",
      "items": []
    }),
  );
  be.ok("listPlaylists", json!({"playlists": [], "corruptCount": 0}));
  be
}

#[test]
fn control_bible_present() {
  let be = FakeBackend::new();
  let mut state = setup_state();
  let vs = sample_verses();

  state.active_song_slug = Some("x".to_string());
  state.active_presentation_slug = Some("p".to_string());
  state.active_slide_index = Some(3);
  state.active_template_override_id = Some("t".to_string());

  state.present_bible_verses(&be, &[], "kjv", "KJV", false);
  assert_eq!(state.active_song_slug.as_deref(), Some("x"));
  assert_eq!(state.active_presentation_slug.as_deref(), Some("p"));
  assert_eq!(state.active_slide_index, Some(3));
  assert_eq!(state.active_template_override_id.as_deref(), Some("t"));

  let rev_before = state.output.output_state.rev;
  state.present_bible_verses(&be, &vs, "kjv", "KJV", false);
  assert_eq!(state.active_song_slug, None);
  assert_eq!(state.active_presentation_slug, None);
  assert_eq!(state.active_template_override_id, None);
  assert_eq!(state.active_slide_index, None);
  assert_eq!(state.selected_slide_index, Some(0));
  assert_eq!(state.status_message, "Loaded: John 3:16-18 (KJV)");
  assert_eq!(
    state.active_bible_passage,
    Some(ActiveBiblePassage {
      translation_id: "kjv".to_string(),
      translation_abbreviation: "KJV".to_string(),
      verses: vs.clone(),
    })
  );
  let deck = state.active_deck.as_ref().unwrap();
  assert_eq!(deck.id, "bible-kjv-43-3-16");
  assert_eq!(deck.kind, DeckItemKind::Bible);
  assert_eq!(deck.title, "John 3:16-18 (KJV)");
  assert_eq!(deck.sections.len(), 1);
  assert_eq!(deck.sections[0].id, "sec-bible-43-3");
  assert_eq!(deck.sections[0].label, "John 3:16-18 (KJV)");
  assert_eq!(deck.sections[0].section_type, "verse");
  assert_eq!(deck.sections[0].slides.len(), 2);
  assert_eq!(
    deck.sections[0].slides[0].lines,
    vec!["For God so loved", "For God sent not"]
  );
  assert_eq!(deck.sections[0].slides[1].lines, vec!["He that believeth"]);
  assert_eq!(state.output.output_state.rev, rev_before);
  assert_eq!(state.live_slide, None);

  state.present_bible_verses(&be, &vs[..1], "web", "WEB", true);
  assert_eq!(state.active_slide_index, Some(0));
  assert_eq!(state.selected_slide_index, Some(0));
  assert_eq!(state.status_message, "Live: Slide 1/1");
  assert_eq!(
    state.output.output_state.content.lines,
    vec!["For God so loved"]
  );
  assert_eq!(
    state.output.output_state.content.title.as_deref(),
    Some("John 3:16 (WEB)")
  );
  assert_eq!(
    state.output.output_state.content.section_label.as_deref(),
    Some("John 3:16 (WEB)")
  );
  assert_eq!(state.output.output_state.show_state, ShowState::Program);
  assert_eq!(
    state.live_slide,
    Some(LiveSlide {
      deck_id: "bible-web-43-3-16".to_string(),
      song_slug: None,
      index: 0,
    })
  );

  state.settings.library.show_verse_numbers = true;
  state.settings.library.verses_per_slide = 3;
  state.present_bible_verses(&be, &vs, "kjv", "KJV", false);
  let deck = state.active_deck.as_ref().unwrap();
  assert_eq!(deck.sections[0].slides.len(), 1);
  assert_eq!(
    deck.sections[0].slides[0].lines,
    vec![
      "16 For God so loved",
      "17 For God sent not",
      "18 He that believeth",
    ]
  );
}

#[test]
fn control_bible_settings() {
  let be = FakeBackend::new();
  be.ok(
    "saveLibrarySettings",
    serde_json::to_value(LibrarySettings::default()).unwrap(),
  );
  let mut state = setup_state();
  let vs = sample_verses();

  state.present_bible_verses(&be, &vs, "kjv", "KJV", false);
  state.selected_slide_index = Some(1);

  state.set_bible_display_settings(
    &be,
    &BibleDisplayPatch {
      verses_per_slide: Some(1),
      show_verse_numbers: None,
    },
  );
  assert_eq!(
    be.calls_to("saveLibrarySettings"),
    vec![json!([{"versesPerSlide": 1}])]
  );
  assert_eq!(state.settings.library.verses_per_slide, 1);
  assert_eq!(
    state.active_deck.as_ref().unwrap().sections[0].slides.len(),
    3
  );
  assert_eq!(state.active_slide_index, None);
  assert_eq!(state.selected_slide_index, Some(1));
  assert_eq!(state.live_slide, None);

  state.active_slide_index = Some(2);
  state.selected_slide_index = Some(2);
  state.set_bible_display_settings(
    &be,
    &BibleDisplayPatch {
      verses_per_slide: Some(3),
      show_verse_numbers: None,
    },
  );
  assert_eq!(
    state.active_deck.as_ref().unwrap().sections[0].slides.len(),
    1
  );
  assert_eq!(state.selected_slide_index, Some(0));
  assert_eq!(state.active_slide_index, Some(0));
  assert_eq!(state.status_message, "Live: Slide 1/1");
  assert_eq!(
    state.output.output_state.content.lines,
    vec!["For God so loved", "For God sent not", "He that believeth",]
  );
  assert_eq!(
    state.live_slide,
    Some(LiveSlide {
      deck_id: "bible-kjv-43-3-16".to_string(),
      song_slug: None,
      index: 0,
    })
  );

  state.active_slide_index = None;
  state.selected_slide_index = None;
  let rev_before = state.output.output_state.rev;
  state.set_bible_display_settings(
    &be,
    &BibleDisplayPatch {
      verses_per_slide: Some(1),
      show_verse_numbers: None,
    },
  );
  assert_eq!(
    state.active_deck.as_ref().unwrap().sections[0].slides.len(),
    3
  );
  assert_eq!(state.selected_slide_index, Some(0));
  assert_eq!(state.active_slide_index, None);
  assert_eq!(state.output.output_state.rev, rev_before);

  let prev_calls = be.calls_to("saveLibrarySettings").len();
  state.set_bible_display_settings(
    &be,
    &BibleDisplayPatch {
      verses_per_slide: None,
      show_verse_numbers: Some(true),
    },
  );
  assert_eq!(
    &be.calls_to("saveLibrarySettings")[prev_calls..],
    &[json!([{"showVerseNumbers": true}])]
  );
  assert_eq!(
    state.active_deck.as_ref().unwrap().sections[0].slides[0].lines,
    vec!["16 For God so loved"]
  );
  assert_eq!(state.selected_slide_index, Some(0));

  state.active_bible_passage = None;
  state.active_deck.as_mut().unwrap().id = "keep".to_string();
  let prev_calls = be.calls_to("saveLibrarySettings").len();
  state.set_bible_display_settings(
    &be,
    &BibleDisplayPatch {
      verses_per_slide: Some(2),
      show_verse_numbers: None,
    },
  );
  assert_eq!(be.calls_to("saveLibrarySettings").len(), prev_calls + 1);
  assert_eq!(state.active_deck.as_ref().unwrap().id, "keep");

  let be_fail = FakeBackend::new();
  be_fail.fail("saveLibrarySettings", "IO_ERROR", "x");
  let mut fail_state = setup_state();
  fail_state.present_bible_verses(&be_fail, &vs, "kjv", "KJV", false);
  let deck_before = fail_state.active_deck.clone();
  fail_state.set_bible_display_settings(
    &be_fail,
    &BibleDisplayPatch {
      verses_per_slide: Some(1),
      show_verse_numbers: None,
    },
  );
  assert_eq!(fail_state.toasts.toasts.len(), 1);
  assert_eq!(fail_state.toasts.toasts[0].tone, ToastTone::Error);
  assert_eq!(fail_state.toasts.toasts[0].title, "x");
  assert_eq!(
    fail_state.toasts.toasts[0].detail.as_deref(),
    Some("[IO_ERROR]")
  );
  assert_eq!(fail_state.active_deck, deck_before);
  assert_eq!(fail_state.settings.library.verses_per_slide, 1);
}

#[test]
fn control_bible_queue() {
  let vs = sample_verses();

  // (1) no playlist
  let be1 = setup_queue_backend();
  let mut state1 = setup_state();
  state1.queue_bible_to_service(&be1, &vs, "KJV", None, None);
  assert_eq!(
    be1.call_names(),
    vec!["createPlaylist", "saveMachineSettings", "listPlaylists"]
  );
  assert_eq!(
    be1.calls_to("createPlaylist"),
    vec![json!([
      "Sunday Service",
      [{
        "id": "svc-42400001",
        "kind": "verse",
        "title": "John 3:16-18",
        "subtitle": "KJV \u{b7} 3 verses",
        "bibleRef": {
          "translationId": "kjv",
          "translationAbbreviation": "KJV",
          "reference": "John 3:16-18",
          "verses": vs,
        }
      }]
    ])]
  );
  assert_eq!(state1.status_message, "Created service: A");

  // (2) active playlist pl-a with items a, b
  let be2 = setup_queue_backend();
  let mut state2 = setup_state();
  let item_a: ServiceItem = serde_json::from_value(json!({
    "id": "a",
    "kind": "song",
    "title": "a",
    "subtitle": "x",
    "songSlug": "a"
  }))
  .unwrap();
  let item_b: ServiceItem = serde_json::from_value(json!({
    "id": "b",
    "kind": "song",
    "title": "b",
    "subtitle": "x",
    "songSlug": "b"
  }))
  .unwrap();
  state2.active_playlist = Some(ServicePlaylist {
    schema_version: 1,
    id: "pl-a".to_string(),
    name: "Sunday".to_string(),
    created_at: "2026-01-01T00:00:00.000Z".to_string(),
    updated_at: "2026-01-01T00:00:00.000Z".to_string(),
    items: vec![item_a, item_b],
  });
  state2.active_service_item_id = Some("a".to_string());

  state2.queue_bible_to_service(&be2, &vs[..1], "WEB", Some("web-id"), Some(1));
  let items = &state2.active_playlist.as_ref().unwrap().items;
  assert_eq!(items.len(), 3);
  assert_eq!(items[0].id, "a");
  assert_eq!(items[2].id, "b");
  assert_eq!(
    serde_json::to_value(&items[1]).unwrap(),
    json!({
      "id": "svc-42400001",
      "kind": "verse",
      "title": "John 3:16",
      "subtitle": "WEB \u{b7} 1 verse",
      "bibleRef": {
        "translationId": "web-id",
        "translationAbbreviation": "WEB",
        "reference": "John 3:16",
        "verses": [vs[0]],
      }
    })
  );
  assert_eq!(state2.status_message, "Added to service: John 3:16 (WEB)");
  assert_eq!(
    state2.history.past.last().map(|cmd| cmd.label.as_str()),
    Some("Add John 3:16 (WEB) to Service")
  );
  assert_eq!(be2.call_names(), vec!["savePlaylist"]);

  // (3) untrimmed abbr appended
  state2.queue_bible_to_service(&be2, &vs[..2], " KJV ", None, None);
  let items = &state2.active_playlist.as_ref().unwrap().items;
  assert_eq!(items.len(), 4);
  let last = items.last().unwrap();
  assert_eq!(last.id, "svc-42400002");
  assert_eq!(last.kind, ServiceItemKind::Verse);
  assert_eq!(last.title, "John 3:16-17");
  assert_eq!(last.subtitle.as_deref(), Some(" KJV  \u{b7} 2 verses"));
  let bref = last.bible_ref.as_ref().unwrap();
  assert_eq!(bref.translation_id, "kjv");
  assert_eq!(bref.translation_abbreviation, " KJV ");
  assert_eq!(
    state2.status_message,
    "Added to service: John 3:16-17 (KJV)"
  );

  // (4) whitespace-only abbr
  state2.queue_bible_to_service(&be2, &vs[..2], "   ", None, None);
  let items = &state2.active_playlist.as_ref().unwrap().items;
  assert_eq!(items.len(), 5);
  let last = items.last().unwrap();
  assert_eq!(last.subtitle.as_deref(), Some("    \u{b7} 2 verses"));
  assert_eq!(last.bible_ref.as_ref().unwrap().translation_id, "kjv");
  assert_eq!(state2.status_message, "Added to service: John 3:16-17");

  // (5) empty verses -> unchanged
  state2.queue_bible_to_service(&be2, &[], "KJV", None, None);
  assert_eq!(state2.active_playlist.as_ref().unwrap().items.len(), 5);

  // (6) cross-chapter range inserted at index 0
  let cross: Vec<BibleVerse> = vec![
    v(31, "He that cometh"),
    serde_json::from_value::<BibleVerse>(json!({
      "bookId": 43,
      "bookName": "John",
      "chapter": 4,
      "verse": 2,
      "text": "Though Jesus himself"
    }))
    .unwrap(),
  ];
  state2.queue_bible_to_service(&be2, &cross, "KJV", Some("kjv"), Some(0));
  let items = &state2.active_playlist.as_ref().unwrap().items;
  assert_eq!(items.len(), 6);
  assert_eq!(items[0].title, "John 3:31-4:2");
  assert_eq!(
    items[0].bible_ref.as_ref().unwrap().reference,
    "John 3:31-4:2"
  );
  assert_eq!(
    state2.status_message,
    "Added to service: John 3:31-4:2 (KJV)"
  );
}
