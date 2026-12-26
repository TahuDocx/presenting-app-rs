#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use presenting_core::content::{Song, SongSummary};
use presenting_core::library_types::SaveSongInput;
use presenting_core::types::{BackgroundKind, BackgroundSpec};
use presenting_ui::state::control::ControlState;
use serde_json::{Value, json};
use support::FakeBackend;

fn grace_json() -> Value {
  json!({
    "schemaVersion": 1,
    "slug": "grace",
    "title": "Grace",
    "author": "John Newton",
    "tags": ["Hymn"],
    "collections": ["Sunday"],
    "arrangement": ["Verse 1"],
    "maxLinesPerSlide": 2,
    "lyricsRaw": "Title: Grace\n[Verse 1]\nAmazing grace",
    "sections": [
      {
        "id": "sec-1-verse-1",
        "label": "Verse 1",
        "type": "verse",
        "slides": [{"id": "a", "lines": ["Amazing grace"]}]
      }
    ]
  })
}

fn saved_json() -> Value {
  json!({
    "schemaVersion": 1,
    "slug": "grace",
    "title": "Grace 2",
    "author": "John Newton",
    "tags": ["Hymn"],
    "collections": ["Sunday"],
    "arrangement": ["Verse 1"],
    "maxLinesPerSlide": 2,
    "lyricsRaw": "Title: Grace 2\n[Verse 1]\nNew line\n[Chorus]\nC",
    "sections": [
      {
        "id": "sec-1-verse-1",
        "label": "Verse 1",
        "type": "verse",
        "slides": [{"id": "a", "lines": ["New line"]}]
      },
      {
        "id": "sec-2-chorus",
        "label": "Chorus",
        "type": "chorus",
        "slides": [{"id": "b", "lines": ["C"]}]
      }
    ]
  })
}

fn state_with_grace() -> (ControlState, Song) {
  let mut s = ControlState::new();
  let grace: Song = serde_json::from_value(grace_json()).unwrap();
  s.active_song_slug = Some("grace".to_string());
  s.active_song = Some(grace.clone());
  s.songs = vec![SongSummary {
    slug: "grace".to_string(),
    title: "Grace".to_string(),
    author: Some("John Newton".to_string()),
    key: None,
    ccli: None,
    tags: vec!["Hymn".to_string()],
    collections: vec!["Sunday".to_string()],
    slide_count: 1,
    last_presented_at: None,
    corrupt: None,
    error_message: None,
  }];
  (s, grace)
}

#[test]
fn control_song_edit_open() {
  let (mut s, grace) = state_with_grace();
  let be = FakeBackend::new();

  s.open_quick_edit_modal(&be, "grace");
  assert_eq!(s.quick_edit_song_target, Some(grace.clone()));
  assert!(be.calls().is_empty());

  be.fail("readSong", "NOT_FOUND", "gone");
  s.open_quick_edit_modal(&be, "zz");
  assert_eq!(s.quick_edit_song_target, Some(grace));
  assert_eq!(s.toasts.toasts.len(), 1);

  s.close_quick_edit_modal();
  assert_eq!(s.quick_edit_song_target, None);
}

#[test]
fn control_song_edit_save() {
  let (mut s, _) = state_with_grace();
  let be = FakeBackend::new();
  be.ok("saveSong", saved_json());

  let new_lyrics = "Title: Grace 2\n[Verse 1]\nNew line\n[Chorus]\nC";
  assert!(s.save_quick_edit_lyrics(&be, "grace", new_lyrics));

  let calls = be.calls_to("saveSong");
  assert_eq!(calls.len(), 1);
  let input: SaveSongInput = serde_json::from_value(calls[0][0].clone()).unwrap();
  assert_eq!(input.slug, "grace");
  assert_eq!(input.meta.title, "Grace 2");
  assert_eq!(input.meta.author.as_deref(), Some("John Newton"));
  assert_eq!(input.meta.tags, vec!["Hymn"]);
  assert_eq!(input.meta.collections, vec!["Sunday"]);
  assert_eq!(input.meta.arrangement, Some(vec!["Verse 1".to_string()]));
  assert_eq!(input.meta.max_lines_per_slide, Some(2));
  assert_eq!(input.lyrics_raw, new_lyrics);

  assert_eq!(s.status_message, "Saved lyrics: Grace 2");
  assert_eq!(s.active_song.as_ref().unwrap().title, "Grace 2");
  assert_eq!(s.songs[0].title, "Grace 2");
  assert_eq!(s.songs[0].slide_count, 2);
  assert_eq!(s.songs[0].author.as_deref(), Some("John Newton"));
  let sec_ids: Vec<&str> = s
    .active_deck
    .as_ref()
    .unwrap()
    .sections
    .iter()
    .map(|sec| sec.id.as_str())
    .collect();
  assert_eq!(
    sec_ids,
    vec!["sec-blank-start-grace", "sec-1-verse-1", "sec-2-chorus"]
  );
  assert_eq!(s.quick_edit_song_target, None);
  assert_eq!(s.history.past.len(), 1);
  assert_eq!(s.history.past[0].label, "Quick Edit Grace 2");
  assert_eq!(s.history.past[0].scope.as_deref(), Some("song"));
}

#[test]
fn control_song_edit_undo() {
  let (mut s, grace) = state_with_grace();
  let be = FakeBackend::new();
  be.ok("saveSong", saved_json());

  let new_lyrics = "Title: Grace 2\n[Verse 1]\nNew line\n[Chorus]\nC";
  assert!(s.save_quick_edit_lyrics(&be, "grace", new_lyrics));

  let payload = s.history.start_undo().unwrap();
  let be_undo = FakeBackend::new();
  be_undo.ok("saveSong", grace_json());
  assert!(s.apply_song_history_action(&be_undo, &payload));

  let calls = be_undo.calls_to("saveSong");
  assert_eq!(calls.len(), 1);
  let input: SaveSongInput = serde_json::from_value(calls[0][0].clone()).unwrap();
  assert_eq!(input.meta.title, "Grace");
  assert_eq!(input.lyrics_raw, grace.lyrics_raw);
  assert_eq!(s.status_message, "Saved lyrics: Grace");
  assert!(s.history.finish(true));

  let be_noop = FakeBackend::new();
  be_noop.ok("saveSong", grace_json());
  let past_len = s.history.past.len();
  assert!(s.save_quick_edit_lyrics(&be_noop, "grace", &grace.lyrics_raw));
  assert_eq!(s.history.past.len(), past_len);
}

#[test]
fn control_song_edit_save_fail() {
  let (mut s, grace) = state_with_grace();
  let be = FakeBackend::new();
  be.fail("readSong", "NOT_FOUND", "missing");

  assert!(!s.save_quick_edit_lyrics(&be, "zz", "Title: ZZ\n[Verse 1]\nHi"));
  assert_eq!(s.toasts.toasts.len(), 1);
  assert_eq!(s.toasts.toasts[0].title, "Song \"zz\" not found.");
  assert!(
    s.toasts.toasts[0]
      .detail
      .as_deref()
      .is_some_and(|d| d.contains("[NOT_FOUND]"))
  );

  let be2 = FakeBackend::new();
  be2.fail("saveSong", "IO_ERROR", "Disk full");
  assert!(!s.save_quick_edit_lyrics(&be2, "grace", &format!("{}\nmore", grace.lyrics_raw)));
  assert_eq!(s.toasts.toasts.len(), 2);
  assert!(s.history.past.is_empty());
}

#[test]
fn control_song_edit_arrangement() {
  let (mut s, _) = state_with_grace();
  let be = FakeBackend::new();
  let mut reply_arr = grace_json();
  reply_arr["arrangement"] = json!(["Verse 1", "Verse 1"]);
  be.ok("setSongArrangement", reply_arr);

  let next_arr = vec!["Verse 1".to_string(), "Verse 1".to_string()];
  assert!(s.set_song_arrangement(&be, "grace", Some(&next_arr)));
  assert_eq!(s.status_message, "Updated arrangement (2 sections)");
  assert_eq!(s.history.past.len(), 1);
  assert_eq!(s.history.past[0].label, "Change Arrangement");
  assert_eq!(s.history.past[0].scope.as_deref(), Some("song"));
  assert_eq!(
    be.calls_to("setSongArrangement")[0],
    json!(["grace", ["Verse 1", "Verse 1"]])
  );

  let undo_payload = s.history.start_undo().unwrap();
  let be_undo = FakeBackend::new();
  let mut reply_no_arr = grace_json();
  reply_no_arr.as_object_mut().unwrap().remove("arrangement");
  be_undo.ok("setSongArrangement", reply_no_arr);
  assert!(s.apply_song_history_action(&be_undo, &undo_payload));
  assert_eq!(
    be_undo.calls_to("setSongArrangement")[0],
    json!(["grace", ["Verse 1"]])
  );
  assert_eq!(s.status_message, "Reset song arrangement to default order");
  assert!(s.history.finish(true));

  let be_clear = FakeBackend::new();
  let mut reply_empty_arr = grace_json();
  reply_empty_arr["arrangement"] = json!([]);
  be_clear.ok("setSongArrangement", reply_empty_arr);
  assert!(s.set_song_arrangement(&be_clear, "grace", None));
  assert_eq!(s.status_message, "Reset song arrangement to default order");

  let be_fail = FakeBackend::new();
  be_fail.fail("setSongArrangement", "INVALID_INPUT", "Unknown section");
  let hist_len = s.history.past.len();
  assert!(!s.set_song_arrangement(&be_fail, "grace", Some(&["Nope".to_string()])));
  assert_eq!(s.toasts.toasts.len(), 1);
  assert_eq!(s.history.past.len(), hist_len);
}

#[test]
fn control_song_edit_background() {
  let (mut s, _) = state_with_grace();
  let be = FakeBackend::new();
  be.ok("setSongSlideBackground", grace_json());

  let bg = BackgroundSpec {
    kind: BackgroundKind::Image,
    src: "media/bg.jpg".to_string(),
    fit: None,
    muted: None,
    loop_playback: None,
  };
  assert!(s.set_song_slide_background(&be, "grace", "a", Some(&bg)));
  assert_eq!(s.status_message, "Assigned background to a");

  be.ok("setSongSlideBackground", grace_json());
  assert!(s.set_song_slide_background(&be, "grace", "a", None));
  assert_eq!(s.status_message, "Cleared background on a");

  let be_fail = FakeBackend::new();
  be_fail.fail("setSongSlideBackground", "IO_ERROR", "fail");
  assert!(!s.set_song_slide_background(&be_fail, "grace", "a", None));
  assert_eq!(s.toasts.toasts.len(), 1);
}
