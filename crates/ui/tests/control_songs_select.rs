#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use presenting_core::content::{DeckItemKind, SongSummary};
use presenting_core::settings::{LibrarySettings, SongEmptySlideMode};
use presenting_ui::state::control::{ControlState, LiveSlide};
use presenting_ui::state::output::PresentSlideOptions;
use serde_json::{Value, json};
use support::FakeBackend;

/// React `GRACE` fixture (test lines 620-638); `last_presented` sets `lastPresentedAt`.
fn grace_json(last_presented: Value) -> Value {
  json!({
    "schemaVersion": 1,
    "slug": "grace",
    "title": "Grace",
    "tags": ["Hymn"],
    "collections": [],
    "lyricsRaw": "[Verse 1]\nAmazing grace",
    "sections": [
      {
        "id": "v1",
        "label": "Verse 1",
        "type": "verse",
        "slides": [
          { "id": "s1", "lines": ["Amazing grace"] },
          { "id": "s2", "lines": ["How sweet"] }
        ]
      }
    ],
    "lastPresentedAt": last_presented
  })
}

/// `{...GRACE, slug: 'hope', title: 'Hope'}` from the React live-marks test.
fn hope_json() -> Value {
  let mut value = grace_json(Value::Null);
  value["slug"] = json!("hope");
  value["title"] = json!("Hope");
  value
}

/// Backend with `listSongs` (one Grace summary) and `markSongPresented` (stamps Grace).
fn grace_library() -> FakeBackend {
  let be = FakeBackend::new();
  be.ok(
    "listSongs",
    json!({
      "songs": [{
        "slug": "grace",
        "title": "Grace",
        "tags": ["Hymn"],
        "collections": [],
        "slideCount": 2
      }],
      "corruptCount": 0
    }),
  );
  be.ok(
    "markSongPresented",
    grace_json(json!("2026-12-11T09:00:00.000Z")),
  );
  be
}

/// `(section id, slide ids)` for every section of the active deck.
fn section_ids(ctl: &ControlState) -> Vec<(String, Vec<String>)> {
  ctl
    .active_deck
    .as_ref()
    .unwrap()
    .sections
    .iter()
    .map(|sec| {
      (
        sec.id.clone(),
        sec.slides.iter().map(|slide| slide.id.clone()).collect(),
      )
    })
    .collect()
}

fn opts() -> PresentSlideOptions {
  PresentSlideOptions::default()
}

#[test]
fn control_songs_select_corrupt() {
  let be = FakeBackend::new();
  let mut ctl = ControlState::new();
  ctl.songs = vec![
    serde_json::from_value::<SongSummary>(json!({
      "slug": "bad",
      "title": "Bad Song",
      "tags": [],
      "collections": [],
      "slideCount": 0,
      "corrupt": true,
      "errorMessage": "lyrics.txt missing"
    }))
    .unwrap(),
    serde_json::from_value::<SongSummary>(json!({
      "slug": "bad2",
      "title": "Bad2",
      "tags": [],
      "collections": [],
      "slideCount": 0,
      "corrupt": true
    }))
    .unwrap(),
  ];

  ctl.select_song(&be, "bad", false);
  ctl.select_song(&be, "bad2", false);

  assert_eq!(ctl.toasts.toasts.len(), 2);
  assert_eq!(format!("{:?}", ctl.toasts.toasts[0].tone), "Warning");
  assert_eq!(ctl.toasts.toasts[0].title, "Cannot open \"Bad Song\"");
  assert_eq!(
    ctl.toasts.toasts[0].detail.as_deref(),
    Some("lyrics.txt missing")
  );
  assert_eq!(ctl.toasts.toasts[1].title, "Cannot open \"Bad2\"");
  assert_eq!(
    ctl.toasts.toasts[1].detail.as_deref(),
    Some("Song metadata or lyrics file is corrupt.")
  );
  assert!(be.calls().is_empty());
}

#[test]
fn control_songs_select_fail() {
  let be = FakeBackend::new();
  be.fail("readSong", "NOT_FOUND", "Song not found");
  let mut ctl = ControlState::new();

  ctl.select_song(&be, "grace", false);

  assert_eq!(ctl.toasts.toasts.len(), 1);
  let toast = &ctl.toasts.toasts[0];
  assert_eq!(format!("{:?}", toast.tone), "Error");
  assert_eq!(toast.title, "Song not found");
  assert_eq!(toast.detail.as_deref(), Some("[NOT_FOUND]"));
  assert_eq!(ctl.active_song_slug, None);
}

#[test]
fn control_songs_select_ok() {
  let be = FakeBackend::new();
  be.ok("readSong", grace_json(Value::Null));
  let mut ctl = ControlState::new();
  ctl.active_song_slug = Some("old".to_string());
  ctl.active_presentation_slug = Some("pres".to_string());
  ctl.active_template_override_id = Some("tpl".to_string());
  ctl.active_slide_index = Some(3);

  ctl.select_song(&be, "grace", false);

  assert_eq!(ctl.active_song_slug.as_deref(), Some("grace"));
  assert_eq!(ctl.active_presentation_slug, None);
  assert_eq!(ctl.active_template_override_id, None);
  assert_eq!(ctl.active_slide_index, None);
  assert_eq!(ctl.selected_slide_index, Some(0));
  assert_eq!(ctl.status_message, "Loaded: Grace");
  let deck = ctl.active_deck.as_ref().unwrap();
  assert_eq!(deck.id, "grace");
  assert!(matches!(deck.kind, DeckItemKind::Song));
  assert_eq!(
    section_ids(&ctl),
    vec![
      (
        "sec-blank-start-grace".to_string(),
        vec!["grace-blank-start".to_string()]
      ),
      ("v1".to_string(), vec!["s1".to_string(), "s2".to_string()]),
    ]
  );
}

#[test]
fn control_songs_select_ok_live_slide() {
  let be = FakeBackend::new();
  be.ok("readSong", grace_json(Value::Null));
  be.ok("readSong", grace_json(Value::Null));
  be.ok("readSong", grace_json(Value::Null));
  let mut ctl = ControlState::new();

  ctl.live_slide = Some(LiveSlide {
    deck_id: "grace".to_string(),
    song_slug: Some("grace".to_string()),
    index: 1,
  });
  ctl.select_song(&be, "grace", false);
  assert_eq!(ctl.active_slide_index, Some(1));
  assert_eq!(ctl.selected_slide_index, Some(1));

  ctl.live_slide = Some(LiveSlide {
    deck_id: "grace".to_string(),
    song_slug: Some("grace".to_string()),
    index: 9,
  });
  ctl.select_song(&be, "grace", false);
  assert_eq!(ctl.active_slide_index, None);
  assert_eq!(ctl.selected_slide_index, Some(0));
}

#[test]
fn control_songs_select_live_marks() {
  // React: marks_a_song_presented_once_when_it_first_goes_live
  let be = grace_library();
  be.ok("readSong", grace_json(Value::Null));
  let mut ctl = ControlState::new();
  ctl.load_songs(&be);
  ctl.select_song(&be, "grace", false);
  assert!(be.calls_to("markSongPresented").is_empty());

  ctl.present_slide_at(&be, 0, &opts());
  ctl.present_slide_at(&be, 1, &opts());

  assert_eq!(be.calls_to("markSongPresented"), vec![json!(["grace"])]);
  assert_eq!(
    ctl.songs[0].last_presented_at.as_deref(),
    Some("2026-12-11T09:00:00.000Z")
  );

  // React: keeps_the_live_slide_when_an_older_plain_select_resolves_after_present_first.
  // Rust is synchronous, so the plain select runs after the present-first one completes.
  let be = grace_library();
  be.ok("readSong", grace_json(Value::Null));
  be.ok("readSong", grace_json(Value::Null));
  let mut ctl = ControlState::new();
  ctl.load_songs(&be);
  ctl.select_song(&be, "grace", true);
  assert_eq!(ctl.active_slide_index, Some(0));
  ctl.select_song(&be, "grace", false);
  assert_eq!(ctl.active_slide_index, Some(0));
  ctl.present_slide_at(&be, 1, &opts());
  assert_eq!(ctl.active_slide_index, Some(1));

  // React: keeps_the_live_song_marked_live_when_it_is_clicked_again_or_reopened_after_another_song
  // Read order: present-first grace, plain grace, hope, grace again.
  let be = grace_library();
  be.ok("readSong", grace_json(Value::Null));
  be.ok("readSong", grace_json(Value::Null));
  be.ok("readSong", hope_json());
  be.ok("readSong", grace_json(Value::Null));
  let mut ctl = ControlState::new();
  ctl.load_songs(&be);
  ctl.select_song(&be, "grace", true);
  ctl.present_slide_at(&be, 1, &opts());
  let live_index = ctl.active_slide_index;
  assert_eq!(live_index, Some(1));

  ctl.select_song(&be, "grace", false);
  assert_eq!(ctl.active_slide_index, live_index);

  ctl.select_song(&be, "hope", false);
  assert_eq!(ctl.active_slide_index, None);
  ctl.select_song(&be, "grace", false);
  assert_eq!(ctl.active_slide_index, live_index);

  let rev_before = ctl.output.output_state.rev;
  ctl.present_slide_at(&be, 0, &opts());
  assert_eq!(ctl.active_slide_index, Some(0));
  assert_eq!(ctl.output.output_state.rev, rev_before + 1);
}

#[test]
fn control_songs_select_empty_mode() {
  let be = FakeBackend::new();
  be.ok("readSong", grace_json(Value::Null));
  be.ok(
    "saveLibrarySettings",
    serde_json::to_value(LibrarySettings::default()).unwrap(),
  );
  be.fail("saveLibrarySettings", "IO_ERROR", "Disk full");
  let mut ctl = ControlState::new();
  ctl.select_song(&be, "grace", false);

  ctl.set_default_song_empty_slide(&be, SongEmptySlideMode::Both);

  assert_eq!(
    section_ids(&ctl)
      .iter()
      .map(|(id, _)| id.as_str())
      .collect::<Vec<_>>(),
    vec!["sec-blank-start-grace", "v1", "sec-blank-end-grace"]
  );
  assert_eq!(ctl.active_slide_index, None);
  assert_eq!(ctl.selected_slide_index, Some(0));

  // Failed save: the setting is optimistic, the deck keeps its three sections, a toast reports it.
  ctl.set_default_song_empty_slide(&be, SongEmptySlideMode::None);

  assert_eq!(
    ctl.settings.library.default_song_empty_slide,
    SongEmptySlideMode::None
  );
  assert_eq!(section_ids(&ctl).len(), 3);
  let toast = ctl.toasts.toasts.last().unwrap();
  assert_eq!(toast.title, "Disk full");
}
