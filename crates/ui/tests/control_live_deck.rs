#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use presenting_core::content::{DeckItem, Song, SongSummary};
use presenting_core::group_colors::build_output_deck_sections;
use presenting_core::service::ServicePlaylist;
use presenting_core::settings::CrossItemNext;
use presenting_core::types::{ShowState, Template};
use presenting_ui::state::control::{ControlState, LiveSlide};
use presenting_ui::state::output::PresentSlideOptions;
use serde_json::json;
use support::FakeBackend;

fn song_summary(slug: &str, title: &str) -> SongSummary {
  serde_json::from_value(json!({
    "slug": slug,
    "title": title,
    "tags": [],
    "collections": [],
    "slideCount": 2
  }))
  .unwrap()
}

fn playlist() -> ServicePlaylist {
  serde_json::from_value(json!({
    "schemaVersion": 1,
    "id": "sunday-1",
    "name": "Sunday",
    "createdAt": "2026-12-13T00:00:00.000Z",
    "updatedAt": "2026-12-13T00:00:00.000Z",
    "items": [
      { "id": "item-1", "kind": "song", "title": "Amazing Grace", "songSlug": "amazing-grace" },
      {
        "id": "item-2",
        "kind": "song",
        "title": "How Great Thou Art",
        "songSlug": "how-great",
        "subtitle": "Key of A"
      }
    ]
  }))
  .unwrap()
}

fn opts() -> PresentSlideOptions {
  PresentSlideOptions::default()
}

#[test]
fn control_live_deck_present() {
  let be = FakeBackend::new();
  let mut ctl = ControlState::new();

  ctl.present_slide_at(&be, 1, &opts());

  assert_eq!(ctl.active_slide_index, Some(1));
  assert_eq!(ctl.selected_slide_index, Some(1));
  assert_eq!(ctl.status_message, "Live: Slide 2/6");
  let out = &ctl.output.output_state;
  assert_eq!(out.show_state, ShowState::Program);
  assert_eq!(out.content.section_label.as_deref(), Some("Verse 1"));
  assert_eq!(
    out
      .next_preview
      .as_ref()
      .and_then(|c| c.section_label.as_deref()),
    Some("Chorus")
  );

  ctl.present_slide_at(&be, 99, &opts());

  assert_eq!(ctl.active_slide_index, Some(1));
  let expected_sections =
    build_output_deck_sections(ctl.active_deck.as_ref(), &ctl.section_types, Some(1));
  assert_eq!(
    ctl.output.output_state.deck_sections,
    Some(expected_sections)
  );
  assert_eq!(ctl.output.output_state.deck_arrangement, Some(None));
  assert_eq!(
    ctl.live_slide,
    Some(LiveSlide {
      deck_id: "demo-amazing-grace".to_string(),
      song_slug: None,
      index: 1,
    })
  );
}

#[test]
fn control_live_deck_locked() {
  let be = FakeBackend::new();
  let mut ctl = ControlState::new();
  ctl.present_slide_at(&be, 0, &opts());
  ctl.output_locked = true;
  let rev = ctl.output.output_state.rev;

  ctl.present_slide_at(&be, 3, &opts());

  assert_eq!(ctl.selected_slide_index, Some(3));
  assert_eq!(ctl.active_slide_index, Some(0));
  assert_eq!(
    ctl.status_message,
    "Output locked \u{2014} unlock to change live slide"
  );
  assert_eq!(ctl.output.output_state.rev, rev);
  assert_eq!(ctl.live_slide.as_ref().map(|l| l.index), Some(0));
}

#[test]
fn control_live_deck_clear_hold() {
  let be = FakeBackend::new();
  let mut ctl = ControlState::new();
  let release = PresentSlideOptions {
    release_clear: true,
    ..PresentSlideOptions::default()
  };

  ctl
    .output
    .set_output(&be, |s| s.show_state = ShowState::Clear);
  ctl.present_slide_at(&be, 1, &opts());
  assert_eq!(ctl.output.output_state.show_state, ShowState::Clear);

  ctl.present_slide_at(&be, 3, &release);
  assert_eq!(ctl.output.output_state.show_state, ShowState::Program);

  ctl
    .output
    .set_output(&be, |s| s.show_state = ShowState::Black);
  ctl.present_slide_at(&be, 4, &release);
  assert_eq!(ctl.output.output_state.show_state, ShowState::Black);

  ctl
    .output
    .set_output(&be, |s| s.show_state = ShowState::Logo);
  ctl.present_slide_at(&be, 5, &release);
  assert_eq!(ctl.output.output_state.show_state, ShowState::Logo);
}

#[test]
fn control_live_deck_set_active_deck() {
  let mut ctl = ControlState::new();
  ctl.active_song_slug = Some("grace".to_string());
  ctl.active_song = Some(
    serde_json::from_value::<Song>(json!({
      "schemaVersion": 1,
      "slug": "grace",
      "title": "Grace",
      "tags": [],
      "collections": [],
      "lyricsRaw": "",
      "sections": [],
      "lastPresentedAt": null
    }))
    .unwrap(),
  );
  ctl.active_presentation_slug = Some("pres".to_string());
  ctl.active_template_override_id = Some("default-song".to_string());
  ctl.active_slide_index = Some(2);

  let deck: DeckItem = serde_json::from_value(json!({
    "id": "custom",
    "kind": "presentation",
    "title": "Announcements",
    "sections": [
      {
        "id": "sec-1",
        "label": "Welcome",
        "type": "intro",
        "slides": [{ "id": "a1", "lines": ["Welcome!"] }]
      }
    ]
  }))
  .unwrap();
  ctl.set_active_deck(Some(deck));

  assert!(ctl.active_deck.is_some());
  assert_eq!(ctl.active_deck.as_ref().unwrap().title, "Announcements");
  assert_eq!(ctl.selected_slide_index, Some(0));
  assert_eq!(ctl.active_slide_index, None);
  assert_eq!(ctl.active_song_slug, None);
  assert!(ctl.active_song.is_none());
  assert_eq!(ctl.active_presentation_slug, None);
  assert!(ctl.active_presentation.is_none());
  assert_eq!(ctl.active_template_override_id, None);
  assert!(ctl.active_bible_passage.is_none());

  ctl.set_active_deck(None);

  assert_eq!(ctl.selected_slide_index, None);
}

#[test]
fn control_live_deck_cross_item() {
  let be = FakeBackend::new();
  let mut ctl = ControlState::new();
  ctl.active_playlist = Some(playlist());
  ctl.active_service_item_id = Some("item-1".to_string());

  ctl.present_slide_at(&be, 5, &opts());

  let next = ctl.output.output_state.next_preview.clone().unwrap();
  assert_eq!(next.title.as_deref(), Some("How Great Thou Art"));
  assert_eq!(next.id, "next-item-item-2");
  assert_eq!(next.section_label.as_deref(), Some("Next Item"));
  assert_eq!(next.section_type.as_deref(), Some("other"));
  assert_eq!(next.lines, vec!["How Great Thou Art", "Key of A"]);
  assert_eq!(next.is_next_item_preview, Some(true));
  assert_eq!(
    ctl.output.output_state.next_item_title.as_deref(),
    Some("How Great Thou Art")
  );

  ctl.present_slide_at(&be, 1, &opts());

  let next = ctl.output.output_state.next_preview.clone().unwrap();
  assert_eq!(next.section_label.as_deref(), Some("Chorus"));
  assert_eq!(
    ctl.output.output_state.next_item_title.as_deref(),
    Some("How Great Thou Art")
  );

  ctl.settings.library.cross_item_next = CrossItemNext::Blank;
  ctl.present_slide_at(&be, 5, &opts());

  assert!(ctl.output.output_state.next_preview.is_none());
  assert!(ctl.output.output_state.next_item_title.is_none());
}

#[test]
fn control_live_deck_template() {
  let be = FakeBackend::new();
  let mut ctl = ControlState::new();
  let song_template = Template {
    id: "default-song".to_string(),
    name: "Song TPL".to_string(),
    ..ctl.templates[0].clone()
  };
  ctl.templates.push(song_template);

  ctl.present_slide_at(&be, 0, &opts());
  assert_eq!(ctl.output.output_state.template.id, "default-song");

  ctl.active_template_override_id = Some("missing".to_string());
  let before = ctl.output.output_state.template.clone();
  ctl.present_slide_at(&be, 0, &opts());
  assert_eq!(ctl.output.output_state.template, before);
  assert_eq!(ctl.output.output_state.template.id, "default-song");

  let explicit = PresentSlideOptions {
    template: Some(Template {
      id: "opt".to_string(),
      ..ctl.templates[0].clone()
    }),
    ..PresentSlideOptions::default()
  };
  ctl.present_slide_at(&be, 0, &explicit);
  assert_eq!(ctl.output.output_state.template.id, "opt");
}

#[test]
fn control_live_deck_mark_presented() {
  let be = FakeBackend::new();
  be.ok(
    "markSongPresented",
    json!({
      "schemaVersion": 1,
      "slug": "grace",
      "title": "Grace",
      "tags": [],
      "collections": [],
      "lyricsRaw": "",
      "sections": [],
      "lastPresentedAt": "2026-12-20T10:00:00.000Z"
    }),
  );
  let mut ctl = ControlState::new();
  ctl.active_song_slug = Some("grace".to_string());
  ctl.songs = vec![song_summary("grace", "Grace")];

  ctl.present_slide_at(&be, 0, &opts());
  ctl.present_slide_at(&be, 1, &opts());

  assert_eq!(be.calls_to("markSongPresented"), vec![json!(["grace"])]);
  assert_eq!(
    ctl.songs[0].last_presented_at.as_deref(),
    Some("2026-12-20T10:00:00.000Z")
  );
  assert_eq!(ctl.last_marked_song_slug.as_deref(), Some("grace"));
  assert_eq!(
    ctl.live_slide.as_ref().and_then(|l| l.song_slug.as_deref()),
    Some("grace")
  );

  let failing = FakeBackend::new();
  failing.fail("markSongPresented", "IO_ERROR", "x");
  let mut ctl = ControlState::new();
  ctl.active_song_slug = Some("grace".to_string());
  ctl.songs = vec![song_summary("grace", "Grace")];

  ctl.present_slide_at(&failing, 0, &opts());

  assert_eq!(ctl.songs[0].last_presented_at, None);
  assert!(ctl.toasts.toasts.is_empty());
}
