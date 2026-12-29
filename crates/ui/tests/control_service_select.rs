#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use presenting_core::media::MediaItem;
use presenting_core::service::ServicePlaylist;
use presenting_core::settings::{MachineSettings, MediaClickBehavior};
use presenting_core::types::{
  AudioStatus, BackgroundFit, BackgroundKind, BackgroundSource, BackgroundSpec, VideoPlaybackStatus,
};
use presenting_ui::state::control::{ActiveBiblePassage, ControlState, LiveSlide};
use presenting_ui::state::output::PresentSlideOptions;
use serde_json::{Value, json};
use support::FakeBackend;

fn mi(id: &str, name: &str, kind: &str, media_url: &str) -> MediaItem {
  serde_json::from_value(json!({
    "id": id,
    "name": name,
    "filePath": format!("C:/m/{name}"),
    "kind": kind,
    "collections": [],
    "sizeBytes": 0,
    "codecStatus": "native",
    "addedAt": "2026-01-01T00:00:00.000Z",
    "mediaUrl": media_url,
    "isOutsideMediaFolder": false,
    "missingOnDisk": false
  }))
  .unwrap()
}

fn sample_playlist() -> ServicePlaylist {
  serde_json::from_value(json!({
    "schemaVersion": 1,
    "id": "pl-1",
    "name": "Sunday",
    "createdAt": "2026-01-01T00:00:00.000Z",
    "updatedAt": "2026-01-01T00:00:00.000Z",
    "items": [
      { "id": "i-song", "kind": "song", "title": "i-song", "subtitle": "x", "songSlug": "grace" },
      { "id": "i-song0", "kind": "song", "title": "i-song0", "subtitle": "x" },
      { "id": "i-pres", "kind": "presentation", "title": "i-pres", "subtitle": "x", "presentationSlug": "welcome" },
      {
        "id": "i-verse",
        "kind": "verse",
        "title": "i-verse",
        "subtitle": "x",
        "bibleRef": {
          "translationId": "kjv",
          "translationAbbreviation": "KJV",
          "reference": "John 3:16",
          "verses": [
            { "bookId": 43, "bookName": "John", "chapter": 3, "verse": 16, "text": "For God so loved" }
          ]
        }
      },
      {
        "id": "i-verse0",
        "kind": "verse",
        "title": "i-verse0",
        "subtitle": "x",
        "bibleRef": {
          "translationId": "kjv",
          "translationAbbreviation": "KJV",
          "reference": "John 3:16",
          "verses": []
        }
      },
      {
        "id": "i-img",
        "kind": "media",
        "title": "Photo",
        "subtitle": "x",
        "mediaId": "m1",
        "mediaKind": "image",
        "mediaSrc": "media://local/photo.png",
        "mediaName": "Photo"
      },
      {
        "id": "i-img2",
        "kind": "media",
        "title": "Other Photo",
        "subtitle": "x",
        "mediaId": "gone",
        "mediaKind": "image",
        "mediaSrc": "media://local/other.png"
      },
      {
        "id": "i-nokind",
        "kind": "media",
        "title": "i-nokind",
        "subtitle": "x",
        "mediaSrc": "media://local/nokind.bin"
      },
      {
        "id": "i-nosrc",
        "kind": "media",
        "title": "i-nosrc",
        "subtitle": "x",
        "mediaId": "m1",
        "mediaKind": "image"
      },
      {
        "id": "i-aud",
        "kind": "audio",
        "title": "Song",
        "subtitle": "x",
        "mediaId": "a1",
        "mediaSrc": "media://local/song.mp3",
        "mediaName": "Song"
      },
      {
        "id": "i-aud2",
        "kind": "audio",
        "title": "Loose",
        "subtitle": "x",
        "mediaId": "zz",
        "mediaSrc": "media://local/loose.mp3",
        "mediaName": "Loose"
      },
      {
        "id": "i-aud3",
        "kind": "audio",
        "title": "Bare Audio",
        "subtitle": "x",
        "mediaSrc": "media://local/bare.mp3"
      },
      {
        "id": "i-maud",
        "kind": "media",
        "title": "i-maud",
        "subtitle": "x",
        "mediaKind": "audio",
        "mediaId": "a1",
        "mediaSrc": "media://local/song.mp3"
      },
      {
        "id": "i-vid",
        "kind": "media",
        "title": "Clip",
        "subtitle": "x",
        "mediaId": "v1",
        "mediaKind": "video",
        "mediaSrc": "media://local/old-clip.mp4"
      },
      { "id": "i-note", "kind": "note", "title": "Prayer", "subtitle": "x" },
      { "id": "i-cd", "kind": "countdown", "title": "i-cd", "subtitle": "x" }
    ]
  }))
  .unwrap()
}

fn setup_state() -> ControlState {
  let mut state = ControlState::new();
  state.now_ms = 1_000_000;
  state.settings.library.show_verse_numbers = true;
  state.settings.machine.workspace_layout.active_bottom_tab = "media".to_string();
  state.settings.machine.workspace_layout.bottom_bin_collapsed = false;
  state.settings.library.media_click_behavior = MediaClickBehavior::SinglePreviewDoubleShow;
  state.media_items = vec![
    mi("m1", "photo.png", "image", "media://local/photo.png"),
    mi("a1", "song.mp3", "audio", "media://local/song.mp3"),
    mi("v1", "clip.mp4", "video", "media://local/clip.mp4"),
  ];
  state.active_playlist = Some(sample_playlist());
  state
}

fn grace_song_json() -> Value {
  json!({
    "schemaVersion": 1,
    "slug": "grace",
    "title": "Grace",
    "tags": [],
    "collections": [],
    "lyricsRaw": "[Verse 1]\nAmazing grace\n\nHow sweet",
    "sections": [
      {
        "id": "sec-1",
        "label": "Verse 1",
        "type": "verse",
        "slides": [
          { "id": "s1", "lines": ["Amazing grace"] },
          { "id": "s2", "lines": ["How sweet"] }
        ]
      }
    ]
  })
}

fn welcome_pres_json() -> Value {
  json!({
    "schemaVersion": 1,
    "slug": "welcome",
    "title": "Welcome",
    "tags": [],
    "collections": [],
    "sections": [
      {
        "id": "sec-p1",
        "label": "Slide 1",
        "type": "other",
        "slides": [
          { "id": "p1", "lines": ["Welcome"] }
        ]
      }
    ],
    "createdAt": "2026-01-01T00:00:00.000Z",
    "updatedAt": "2026-01-01T00:00:00.000Z"
  })
}

fn setup_backend() -> FakeBackend {
  let be = FakeBackend::new();
  let grace = grace_song_json();
  be.ok("readSong", grace.clone());
  be.ok("markSongPresented", grace);
  be.ok("readPresentation", welcome_pres_json());
  be.ok(
    "saveMachineSettings",
    serde_json::to_value(MachineSettings::default()).unwrap(),
  );
  be
}

#[test]
fn control_service_select_unknown() {
  let be = setup_backend();
  let mut state = setup_state();
  state.select_service_item(&be, "nope", false);
  assert_eq!(state.active_service_item_id, None);
  assert_eq!(state.status_message, "Ready");
  assert!(be.calls().is_empty());

  for id in ["i-song0", "i-nosrc", "i-verse0", "i-cd"] {
    let mut state = setup_state();
    state.select_service_item(&be, id, true);
    assert_eq!(state.active_service_item_id.as_deref(), Some(id));
    assert_eq!(state.status_message, "Ready");
    assert_eq!(
      state.active_deck.as_ref().map(|d| d.id.as_str()),
      Some("demo-amazing-grace")
    );
    assert!(be.calls().is_empty());
  }

  let mut state = setup_state();
  state.select_service_item(&be, "i-note", false);
  assert_eq!(state.active_service_item_id.as_deref(), Some("i-note"));
  assert_eq!(state.status_message, "Note: Prayer");
}

#[test]
fn control_service_select_library() {
  let be = setup_backend();
  let mut state = setup_state();
  state.select_service_item(&be, "i-song", false);
  assert_eq!(be.call_names(), vec!["readSong"]);
  assert_eq!(be.calls_to("readSong"), vec![json!(["grace"])]);
  assert_eq!(state.status_message, "Loaded: Grace");
  assert_eq!(state.active_song_slug.as_deref(), Some("grace"));
  assert_eq!(
    state.active_deck.as_ref().map(|d| d.id.as_str()),
    Some("grace")
  );
  assert_eq!(state.active_slide_index, None);
  assert_eq!(state.selected_slide_index, Some(0));

  let be = setup_backend();
  let mut state = setup_state();
  state.select_service_item(&be, "i-song", true);
  assert_eq!(state.status_message, "Live: Slide 1/3");
  assert_eq!(state.active_slide_index, Some(0));
  assert_eq!(
    state.live_slide,
    Some(LiveSlide {
      deck_id: "grace".to_string(),
      song_slug: Some("grace".to_string()),
      index: 0,
    })
  );

  let be = setup_backend();
  let mut state = setup_state();
  state.select_service_item(&be, "i-pres", false);
  assert_eq!(be.calls_to("readPresentation"), vec![json!(["welcome"])]);
  assert_eq!(state.status_message, "Loaded: Welcome");
  assert_eq!(state.active_presentation_slug.as_deref(), Some("welcome"));
  assert_eq!(
    state.active_deck.as_ref().map(|d| d.id.as_str()),
    Some("presentation:welcome")
  );
  assert_eq!(state.selected_slide_index, Some(0));

  let be = setup_backend();
  let mut state = setup_state();
  state.select_service_item(&be, "i-pres", true);
  assert_eq!(state.status_message, "Live: Slide 1/1");
  assert_eq!(
    state.live_slide,
    Some(LiveSlide {
      deck_id: "presentation:welcome".to_string(),
      song_slug: None,
      index: 0,
    })
  );

  let be = setup_backend();
  let mut state = setup_state();
  state.select_service_item(&be, "i-verse", false);
  assert!(be.calls().is_empty());
  assert_eq!(state.status_message, "Loaded: John 3:16 (KJV)");
  assert_eq!(
    state.active_bible_passage.as_ref().map(|p| p.verses.len()),
    Some(1)
  );
  assert_eq!(
    state.active_deck.as_ref().map(|d| d.id.as_str()),
    Some("bible-kjv-43-3-16")
  );
  assert_eq!(state.selected_slide_index, Some(0));

  let be = setup_backend();
  let mut state = setup_state();
  state.select_service_item(&be, "i-verse", true);
  assert_eq!(state.status_message, "Live: Slide 1/1");
  assert_eq!(state.active_slide_index, Some(0));
  assert_eq!(
    state.output.output_state.content.lines,
    vec!["16 For God so loved"]
  );
  assert_eq!(
    state.live_slide,
    Some(LiveSlide {
      deck_id: "bible-kjv-43-3-16".to_string(),
      song_slug: None,
      index: 0,
    })
  );
}

#[test]
fn control_service_select_media() {
  let be = setup_backend();
  let mut state = setup_state();
  state.select_service_item(&be, "i-img", false);
  assert_eq!(state.preview_media_id.as_deref(), Some("m1"));
  assert_eq!(state.status_message, "Preview media: Photo");
  assert!(be.calls().is_empty());
  assert_eq!(state.output.output_state.rev, 0);
  assert_eq!(state.output.output_state.background, None);

  let be = setup_backend();
  let mut state = setup_state();
  state.settings.machine.workspace_layout.active_bottom_tab = "songs".to_string();
  state.select_service_item(&be, "i-img", false);
  assert_eq!(be.calls_to("saveMachineSettings").len(), 1);
  assert_eq!(
    state.settings.machine.workspace_layout.active_bottom_tab,
    "media"
  );
  assert!(!state.settings.machine.workspace_layout.bottom_bin_collapsed);

  let be = setup_backend();
  let mut state = setup_state();
  state.settings.machine.workspace_layout.bottom_bin_collapsed = true;
  state.select_service_item(&be, "i-img", false);
  // The collapsed bin waits: opened at once, it would lie over the row before a second click.
  assert!(state.is_media_tab_wanted && be.calls().is_empty());
  state.show_wanted_media_tab(&be);
  assert_eq!(be.calls_to("saveMachineSettings").len(), 1);
  assert!(!state.settings.machine.workspace_layout.bottom_bin_collapsed);

  let be = setup_backend();
  let mut state = setup_state();
  state.settings.machine.workspace_layout.bottom_bin_collapsed = true;
  state.select_service_item(&be, "i-img", false);
  state.select_service_item(&be, "i-img", true);
  state.show_wanted_media_tab(&be);
  assert!(state.settings.machine.workspace_layout.bottom_bin_collapsed);

  let be = setup_backend();
  let mut state = setup_state();
  state.select_service_item(&be, "i-img", true);
  assert_eq!(state.status_message, "Live Background: photo.png");
  assert_eq!(state.preview_media_id.as_deref(), Some("m1"));
  assert_eq!(
    state.output.output_state.background,
    Some(BackgroundSpec {
      kind: BackgroundKind::Image,
      src: "media://local/photo.png".to_string(),
      fit: Some(BackgroundFit::Cover),
      muted: Some(true),
      loop_playback: Some(false),
    })
  );
  assert_eq!(
    state.output.output_state.background_source,
    Some(BackgroundSource::Media)
  );
  assert_eq!(state.output.output_state.rev, 1);

  let be = setup_backend();
  let mut state = setup_state();
  state.settings.library.media_click_behavior = MediaClickBehavior::SingleClickShow;
  state.select_service_item(&be, "i-img", false);
  assert_eq!(state.status_message, "Live Background: photo.png");
  assert_eq!(state.preview_media_id.as_deref(), Some("m1"));
  assert_eq!(
    state.output.output_state.background,
    Some(BackgroundSpec {
      kind: BackgroundKind::Image,
      src: "media://local/photo.png".to_string(),
      fit: Some(BackgroundFit::Cover),
      muted: Some(true),
      loop_playback: Some(false),
    })
  );
  assert_eq!(
    state.output.output_state.background_source,
    Some(BackgroundSource::Media)
  );
  assert_eq!(state.output.output_state.rev, 1);

  let be = setup_backend();
  let mut state = setup_state();
  state.select_service_item(&be, "i-img2", false);
  assert_eq!(state.status_message, "Preview media: Other Photo");
  assert_eq!(state.preview_media_id, None);
  assert!(be.calls().is_empty());

  let be = setup_backend();
  let mut state = setup_state();
  state.select_service_item(&be, "i-img2", true);
  assert_eq!(state.status_message, "Ready");
  assert_eq!(
    state.output.output_state.background,
    Some(BackgroundSpec {
      kind: BackgroundKind::Image,
      src: "media://local/other.png".to_string(),
      fit: Some(BackgroundFit::Cover),
      muted: Some(true),
      loop_playback: Some(true),
    })
  );
  assert_eq!(
    state.output.output_state.background_source,
    Some(BackgroundSource::Media)
  );
  assert_eq!(state.output.output_state.rev, 1);

  let be = setup_backend();
  let mut state = setup_state();
  state.select_service_item(&be, "i-nokind", true);
  assert_eq!(
    state.output.output_state.background,
    Some(BackgroundSpec {
      kind: BackgroundKind::Video,
      src: "media://local/nokind.bin".to_string(),
      fit: Some(BackgroundFit::Cover),
      muted: Some(true),
      loop_playback: Some(true),
    })
  );

  let be = setup_backend();
  let mut state = setup_state();
  state.output_locked = true;
  state.select_service_item(&be, "i-img", true);
  assert_eq!(
    state.status_message,
    "Output locked \u{2014} unlock to change live background"
  );
  assert_eq!(state.preview_media_id.as_deref(), Some("m1"));
  assert_eq!(state.output.output_state.rev, 0);
}

#[test]
fn control_service_select_audio() {
  let be = setup_backend();
  let mut state = setup_state();
  state.select_service_item(&be, "i-aud", true);
  assert_eq!(state.status_message, "Playing Audio: song.mp3");
  assert_eq!(state.preview_media_id.as_deref(), Some("a1"));
  assert_eq!(
    state.output.output_state.audio.src.as_deref(),
    Some("media://local/song.mp3")
  );
  assert_eq!(state.output.output_state.audio.status, AudioStatus::Playing);
  assert_eq!(state.output.output_state.audio.loop_playback, Some(false));
  assert_eq!(state.output.output_state.rev, 1);

  let be = setup_backend();
  let mut state = setup_state();
  state.select_service_item(&be, "i-maud", true);
  assert_eq!(state.status_message, "Playing Audio: song.mp3");
  assert_eq!(state.preview_media_id.as_deref(), Some("a1"));
  assert_eq!(
    state.output.output_state.audio.src.as_deref(),
    Some("media://local/song.mp3")
  );
  assert_eq!(state.output.output_state.audio.status, AudioStatus::Playing);
  assert_eq!(state.output.output_state.audio.loop_playback, Some(false));
  assert_eq!(state.output.output_state.rev, 1);

  let be = setup_backend();
  let mut state = setup_state();
  state.select_service_item(&be, "i-aud2", true);
  assert_eq!(state.status_message, "Playing Audio: Loose");
  assert_eq!(state.preview_media_id, None);
  assert_eq!(
    state.output.output_state.audio.src.as_deref(),
    Some("media://local/loose.mp3")
  );

  let be = setup_backend();
  let mut state = setup_state();
  state.select_service_item(&be, "i-aud3", true);
  assert_eq!(state.status_message, "Playing Audio: Bare Audio");
  assert_eq!(
    state.output.output_state.audio.src.as_deref(),
    Some("media://local/bare.mp3")
  );

  let be = setup_backend();
  let mut state = setup_state();
  state.select_service_item(&be, "i-aud", false);
  assert_eq!(state.status_message, "Preview media: Song");
  assert_eq!(state.preview_media_id.as_deref(), Some("a1"));
  assert_eq!(state.output.output_state.audio.src, None);
  assert_eq!(state.output.output_state.rev, 0);
}

#[test]
fn control_service_select_video() {
  let be = setup_backend();
  let mut state = setup_state();
  state.active_song_slug = Some("s".to_string());
  state.active_bible_passage = Some(ActiveBiblePassage {
    translation_id: "kjv".to_string(),
    translation_abbreviation: "KJV".to_string(),
    verses: Vec::new(),
  });
  state.active_slide_index = Some(2);
  state.selected_slide_index = Some(2);
  state.video_error = Some("old".to_string());
  state.select_service_item(&be, "i-vid", false);
  assert_eq!(state.status_message, "Video: Clip");
  assert_eq!(state.active_song_slug, None);
  assert_eq!(state.active_presentation_slug, None);
  assert_eq!(state.active_bible_passage, None);
  assert_eq!(state.active_deck, None);
  assert_eq!(state.active_slide_index, None);
  assert_eq!(state.selected_slide_index, None);
  assert_eq!(state.video_error, None);
  assert_eq!(
    state.output.output_state.video_playback.clone().flatten(),
    None
  );

  let be = setup_backend();
  let mut state = setup_state();
  state.select_service_item(&be, "i-vid", true);
  assert_eq!(state.status_message, "Playing Video: Clip");
  let pb = state
    .output
    .output_state
    .video_playback
    .clone()
    .flatten()
    .unwrap();
  assert_eq!(pb.src, "media://local/clip.mp4");
  assert_eq!(pb.status, VideoPlaybackStatus::Playing);
  assert_eq!(state.output.output_state.rev, 1);

  let be = setup_backend();
  let mut state = setup_state();
  state.settings.library.media_click_behavior = MediaClickBehavior::SingleClickShow;
  state.select_service_item(&be, "i-vid", false);
  assert_eq!(state.status_message, "Playing Video: Clip");
  let pb = state
    .output
    .output_state
    .video_playback
    .clone()
    .flatten()
    .unwrap();
  assert_eq!(pb.src, "media://local/clip.mp4");
  assert_eq!(pb.status, VideoPlaybackStatus::Playing);
  assert_eq!(state.output.output_state.rev, 1);

  let be = setup_backend();
  let mut state = setup_state();
  state.select_service_item(&be, "i-vid", true);
  state.select_service_item(&be, "i-vid", false);
  assert_eq!(state.status_message, "Video: Clip");
  assert!(
    state
      .output
      .output_state
      .video_playback
      .clone()
      .flatten()
      .is_some()
  );
  assert_eq!(state.output.output_state.rev, 1);

  let be = setup_backend();
  let mut state = setup_state();
  state.select_service_item(&be, "i-vid", true);
  state.output_locked = true;
  for id in ["i-song", "i-img"] {
    state.select_service_item(&be, id, true);
    assert!(state.is_video_live(), "{id}: the lock keeps the video");
  }
  state.output_locked = false;
  state.select_service_item(&be, "i-song", true);
  assert!(!state.is_video_live());

  let be = setup_backend();
  let mut state = setup_state();
  state.media_items[2].missing_on_disk = true;
  state.select_service_item(&be, "i-vid", true);
  assert_eq!(
    state.video_error.as_deref(),
    Some("Video file is missing: Clip")
  );
  assert_eq!(state.status_message, "Video: Clip");
  assert_eq!(
    state.output.output_state.video_playback.clone().flatten(),
    None
  );

  let be = setup_backend();
  let mut state = setup_state();
  state.output_locked = true;
  state.select_service_item(&be, "i-vid", true);
  assert_eq!(
    state.status_message,
    "Output locked \u{2014} unlock to play video"
  );
}

#[test]
fn control_service_peek_beside_a_live_video() {
  let live = |state: &ControlState| state.output.output_state.video_playback.clone().flatten();
  for (id, title) in [
    ("i-song", "Grace"),
    ("i-pres", "Welcome"),
    ("i-verse", "John 3:16"),
  ] {
    let be = setup_backend();
    let mut state = setup_state();
    // The same item was on before the video, so its slide is still the last one of the output.
    state.select_service_item(&be, id, true);
    state.select_service_item(&be, "i-vid", true);
    let video = live(&state);
    assert!(video.is_some());
    state.select_service_item(&be, id, false);
    assert_eq!(live(&state), video, "{id}: the video goes on");
    assert_eq!(state.active_service_item_id.as_deref(), Some(id));
    let deck = state.active_deck.as_ref().expect(id);
    assert!(deck.title.starts_with(title), "{id}: {}", deck.title);
    assert_eq!(state.active_slide_index, None, "{id}: no slide is live");
    assert_eq!(state.selected_slide_index, Some(0), "{id}: ready");

    // A sound beside it does not bring the player back.
    state.select_service_item(&be, "i-aud", true);
    assert_eq!(live(&state), video);
    assert!(state.active_deck.is_some());

    // Back to the video, then to the item again, and now it goes on.
    state.select_service_item(&be, "i-vid", false);
    assert_eq!(live(&state), video);
    assert!(state.active_deck.is_none(), "the player, no slides");
    state.select_service_item(&be, id, false);
    state.present_slide_at(&be, 0, &PresentSlideOptions::default());
    assert_eq!(live(&state), None, "{id}: a presented slide replaces it");
    assert_eq!(state.active_slide_index, Some(0));
  }
}
