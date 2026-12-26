#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use presenting_core::content::{Song, SongSummary};
use presenting_core::library_types::{CreateSongInput, ImportSongInput, UpdateSongPropertiesInput};
use presenting_ui::state::control::{ControlState, NewSongDraft};
use serde_json::{Value, json};
use support::FakeBackend;

/// Song fixture: one section `v1` with `n` slides `s1..sn` (card 092 Tests).
fn song(slug: &str, title: &str, n: usize) -> Value {
  let slides: Vec<Value> = (1..=n)
    .map(|i| json!({ "id": format!("s{i}"), "lines": [format!("Line {i}")] }))
    .collect();
  json!({
    "schemaVersion": 1,
    "slug": slug,
    "title": title,
    "tags": [],
    "collections": [],
    "lyricsRaw": "[Verse 1]\nLine 1",
    "sections": [{
      "id": "v1",
      "label": "Verse 1",
      "type": "verse",
      "slides": slides
    }],
    "lastPresentedAt": null
  })
}

/// Summary fixture for `song(slug, title, _)` in a library list (card 092 Tests).
fn summary(slug: &str, title: &str) -> Value {
  json!({
    "slug": slug,
    "title": title,
    "tags": [],
    "collections": [],
    "slideCount": 1
  })
}

/// Corrupt summary fixture (card 092 Tests).
fn bad(slug: &str, title: &str) -> Value {
  json!({
    "slug": slug,
    "title": title,
    "tags": [],
    "collections": [],
    "slideCount": 0,
    "corrupt": true
  })
}

/// `listSongs` reply with the given summaries and corrupt count.
fn list(songs: Vec<Value>, corrupt_count: u32) -> Value {
  json!({ "songs": songs, "corruptCount": corrupt_count })
}

/// Parses a song fixture into the typed `Song` held by the state.
fn typed_song(value: Value) -> Song {
  serde_json::from_value(value).unwrap()
}

#[test]
fn control_songs_crud_import() {
  let be = FakeBackend::new();
  be.ok("importSong", song("new", "New Song", 2));
  be.ok("listSongs", list(vec![summary("new", "New Song")], 0));
  let mut ctl = ControlState::new();
  ctl.new_song_modal_open = true;
  ctl.new_song_draft = Some(NewSongDraft {
    lyrics_text: "[Verse 1]\nLine 1".to_string(),
    title_fallback: "Fallback".to_string(),
  });
  let input = ImportSongInput {
    lyrics_text: "[Verse 1]\nLine 1".to_string(),
    ..ImportSongInput::default()
  };

  assert!(ctl.import_song(&be, &input));

  assert_eq!(ctl.active_song_slug.as_deref(), Some("new"));
  assert_eq!(ctl.active_presentation_slug, None);
  assert_eq!(ctl.active_slide_index, None);
  assert_eq!(ctl.selected_slide_index, Some(0));
  assert!(!ctl.new_song_modal_open);
  assert_eq!(ctl.new_song_draft, None);
  assert_eq!(ctl.status_message, "Imported: New Song");
  assert_eq!(be.call_names(), ["importSong", "listSongs"]);

  // Failure on a fresh backend: false returned, error toast and log call.
  let failing = FakeBackend::new();
  failing.fail("importSong", "INVALID_INPUT", "Lyrics are empty");
  let before = ctl.toasts.toasts.len();

  assert!(!ctl.import_song(&failing, &input));

  assert_eq!(ctl.toasts.toasts.len(), before + 1);
  let toast = ctl.toasts.toasts.last().unwrap();
  assert_eq!(toast.title, "Lyrics are empty");
  assert_eq!(toast.detail.as_deref(), Some("[INVALID_INPUT]"));
  assert_eq!(failing.call_names(), ["importSong", "logError"]);
}

#[test]
fn control_songs_crud_create() {
  let be = FakeBackend::new();
  be.ok("createSong", song("made", "Made", 1));
  be.ok("listSongs", list(vec![summary("made", "Made")], 0));
  let mut ctl = ControlState::new();
  let input = CreateSongInput {
    title: Some("Made".to_string()),
    ..CreateSongInput::default()
  };

  let created = ctl.create_song(&be, &input).expect("created");

  assert_eq!(created.slug, "made");
  assert_eq!(ctl.status_message, "Created: Made");
  assert_eq!(be.call_names(), ["createSong", "listSongs"]);

  // Failure on a fresh backend: None returned and an error toast added.
  let failing = FakeBackend::new();
  failing.fail("createSong", "IO_ERROR", "Disk full");
  let before = ctl.toasts.toasts.len();

  assert!(ctl.create_song(&failing, &input).is_none());

  assert_eq!(ctl.toasts.toasts.len(), before + 1);
  assert_eq!(ctl.toasts.toasts.last().unwrap().title, "Disk full");
}

#[test]
fn control_songs_crud_modal() {
  let mut ctl = ControlState::new();
  let draft = NewSongDraft {
    lyrics_text: "[Verse 1]\nLine 1".to_string(),
    title_fallback: "Fallback".to_string(),
  };

  ctl.open_new_song_modal(Some(draft.clone()));
  assert!(ctl.new_song_modal_open);
  assert_eq!(ctl.new_song_draft, Some(draft));

  ctl.open_new_song_modal(None);
  assert!(ctl.new_song_modal_open);
  assert_eq!(ctl.new_song_draft, None);

  ctl.open_new_song_modal(Some(NewSongDraft {
    lyrics_text: "x".to_string(),
    title_fallback: "y".to_string(),
  }));
  ctl.close_new_song_modal();
  assert!(!ctl.new_song_modal_open);
  assert_eq!(ctl.new_song_draft, None);
}

#[test]
fn control_songs_crud_properties() {
  let be = FakeBackend::new();
  let mut ctl = ControlState::new();
  ctl.songs = vec![serde_json::from_value::<SongSummary>(bad("bad", "Bad")).unwrap()];

  // Corrupt summary: warning toast, no backend call, no target.
  ctl.open_song_properties_modal(&be, "bad");
  let toast = ctl.toasts.toasts.last().unwrap();
  assert_eq!(format!("{:?}", toast.tone), "Warning");
  assert_eq!(toast.title, "Cannot edit \"Bad\"");
  assert_eq!(
    toast.detail.as_deref(),
    Some("Song metadata or lyrics file is corrupt.")
  );
  assert!(be.calls().is_empty());
  assert!(ctl.song_properties_target.is_none());

  // Active song: target is the active song, no backend call.
  ctl.active_song_slug = Some("made".to_string());
  ctl.active_song = Some(typed_song(song("made", "Made", 1)));
  ctl.open_song_properties_modal(&be, "made");
  assert_eq!(ctl.song_properties_target.as_ref().unwrap().slug, "made");
  assert!(be.calls().is_empty());

  // Other song: one readSong call, target becomes that song.
  be.ok("readSong", song("other", "Other", 1));
  ctl.open_song_properties_modal(&be, "other");
  assert_eq!(be.call_names(), ["readSong"]);
  assert_eq!(ctl.song_properties_target.as_ref().unwrap().slug, "other");

  // Failure on a fresh backend: target unchanged and an error toast added.
  let failing = FakeBackend::new();
  failing.fail("readSong", "NOT_FOUND", "gone");
  let before = ctl.toasts.toasts.len();
  ctl.open_song_properties_modal(&failing, "missing");
  assert_eq!(ctl.song_properties_target.as_ref().unwrap().slug, "other");
  assert_eq!(ctl.toasts.toasts.len(), before + 1);

  ctl.close_song_properties_modal();
  assert!(ctl.song_properties_target.is_none());
}

#[test]
fn control_songs_crud_update() {
  let be = FakeBackend::new();
  be.ok("updateSongProperties", song("made", "Made v2", 2));
  be.ok("listSongs", list(vec![summary("made", "Made v2")], 0));
  let mut ctl = ControlState::new();
  ctl.active_song_slug = Some("made".to_string());
  ctl.active_song = Some(typed_song(song("made", "Made", 2)));
  ctl.active_slide_index = Some(5);
  ctl.selected_slide_index = Some(4);
  ctl.song_properties_target = Some(typed_song(song("made", "Made", 2)));
  let input = UpdateSongPropertiesInput {
    slug: "made".to_string(),
    title: "Made v2".to_string(),
    ..UpdateSongPropertiesInput::default()
  };

  // Deck has 3 slides (blank start + 2), so both indexes clamp to 2.
  assert!(ctl.update_song_properties(&be, &input));

  assert_eq!(ctl.active_slide_index, Some(2));
  assert_eq!(ctl.selected_slide_index, Some(2));
  assert_eq!(ctl.status_message, "Updated properties: Made v2");
  assert!(ctl.song_properties_target.is_none());

  // Both indexes None: active stays None, selected falls back to 0.
  ctl.active_slide_index = None;
  ctl.selected_slide_index = None;
  assert!(ctl.update_song_properties(&be, &input));
  assert_eq!(ctl.active_slide_index, None);
  assert_eq!(ctl.selected_slide_index, Some(0));

  // Reply for another slug: the active song is untouched, status still updates.
  let other_be = FakeBackend::new();
  other_be.ok("updateSongProperties", song("else", "Else", 1));
  other_be.ok("listSongs", list(vec![summary("else", "Else")], 0));
  ctl.active_slide_index = Some(1);
  assert!(ctl.update_song_properties(
    &other_be,
    &UpdateSongPropertiesInput {
      slug: "else".to_string(),
      title: "Else".to_string(),
      ..UpdateSongPropertiesInput::default()
    }
  ));
  assert_eq!(ctl.active_song.as_ref().unwrap().title, "Made v2");
  assert_eq!(ctl.active_slide_index, Some(1));
  assert_eq!(ctl.status_message, "Updated properties: Else");

  // Failure on a fresh backend: false returned and an error toast added.
  let failing = FakeBackend::new();
  failing.fail("updateSongProperties", "IO_ERROR", "Disk full");
  let before = ctl.toasts.toasts.len();
  assert!(!ctl.update_song_properties(&failing, &input));
  assert_eq!(ctl.toasts.toasts.len(), before + 1);
  assert_eq!(ctl.toasts.toasts.last().unwrap().title, "Disk full");
}

#[test]
fn control_songs_crud_duplicate_delete() {
  // Duplicate ok: status and call order.
  let be = FakeBackend::new();
  be.ok("duplicateSong", song("made-copy", "Made (Copy)", 1));
  be.ok(
    "listSongs",
    list(
      vec![summary("made", "Made"), summary("made-copy", "Made (Copy)")],
      0,
    ),
  );
  let mut ctl = ControlState::new();
  ctl.duplicate_song(&be, "made");
  assert_eq!(ctl.status_message, "Duplicated: Made (Copy)");
  assert_eq!(be.call_names(), ["duplicateSong", "listSongs"]);

  // Duplicate fail: an error toast is added.
  let failing = FakeBackend::new();
  failing.fail("duplicateSong", "IO_ERROR", "Disk full");
  let before = ctl.toasts.toasts.len();
  ctl.duplicate_song(&failing, "made");
  assert_eq!(ctl.toasts.toasts.len(), before + 1);

  // Delete the active song while a corrupt entry comes first: reselects `next`.
  let be = FakeBackend::new();
  be.ok("deleteSong", Value::Null);
  be.ok(
    "listSongs",
    list(vec![bad("bad", "Bad"), summary("next", "Next")], 1),
  );
  be.ok("readSong", song("next", "Next", 1));
  let mut ctl = ControlState::new();
  ctl.active_song_slug = Some("made".to_string());
  ctl.active_song = Some(typed_song(song("made", "Made", 1)));
  ctl.delete_song(&be, "made");
  assert_eq!(ctl.active_song_slug.as_deref(), Some("next"));
  assert_eq!(ctl.status_message, "Loaded: Next");
  assert_eq!(be.call_names(), ["deleteSong", "listSongs", "readSong"]);

  // Delete the active song when only corrupt songs remain: the Slides panel goes empty.
  let be = FakeBackend::new();
  be.ok("deleteSong", Value::Null);
  be.ok("listSongs", list(vec![bad("bad", "Bad")], 1));
  let mut ctl = ControlState::new();
  ctl.active_song_slug = Some("made".to_string());
  ctl.active_song = Some(typed_song(song("made", "Made", 1)));
  ctl.active_slide_index = Some(2);
  ctl.selected_slide_index = Some(1);
  ctl.delete_song(&be, "made");
  assert_eq!(ctl.active_song_slug, None);
  assert!(ctl.active_song.is_none());
  assert_eq!(ctl.active_slide_index, None);
  assert_eq!(ctl.selected_slide_index, None);
  assert_eq!(ctl.status_message, "Ready");
  assert_eq!(ctl.active_deck, None);

  // Delete an inactive song: only deleteSong and listSongs are called.
  let be = FakeBackend::new();
  be.ok("deleteSong", Value::Null);
  be.ok("listSongs", list(vec![summary("made", "Made")], 0));
  let mut ctl = ControlState::new();
  ctl.active_song_slug = Some("made".to_string());
  ctl.delete_song(&be, "other");
  assert_eq!(be.call_names(), ["deleteSong", "listSongs"]);
  assert_eq!(ctl.active_song_slug.as_deref(), Some("made"));

  // Delete fail: an error toast is added.
  let failing = FakeBackend::new();
  failing.fail("deleteSong", "IO_ERROR", "Disk full");
  let before = ctl.toasts.toasts.len();
  ctl.delete_song(&failing, "made");
  assert_eq!(ctl.toasts.toasts.len(), before + 1);
  assert_eq!(ctl.toasts.toasts.last().unwrap().title, "Disk full");
}

#[test]
fn control_songs_crud_reveal() {
  // Fail: the shell error reaches a toast.
  let failing = FakeBackend::new();
  failing.fail("revealSong", "IO_ERROR", "no shell");
  let mut ctl = ControlState::new();
  ctl.reveal_song(&failing, "made");
  assert_eq!(ctl.toasts.toasts.len(), 1);
  assert_eq!(ctl.toasts.toasts[0].title, "no shell");

  // Ok: no toast.
  let be = FakeBackend::new();
  be.ok("revealSong", Value::Null);
  let mut ctl = ControlState::new();
  ctl.reveal_song(&be, "made");
  assert!(ctl.toasts.toasts.is_empty());
}
