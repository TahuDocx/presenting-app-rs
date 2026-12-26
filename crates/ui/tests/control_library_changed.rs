#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use presenting_core::library_change::{LibraryChange, LibraryChangeKind};
use presenting_ui::state::control::ControlState;
use serde_json::{Value, json};
use support::FakeBackend;

fn song_json(title: &str, line: &str) -> Value {
  json!({
    "schemaVersion": 1,
    "slug": "grace",
    "title": title,
    "tags": [],
    "collections": [],
    "lyricsRaw": "x",
    "sections": [{
      "id": "v1",
      "label": "Verse 1",
      "type": "verse",
      "slides": [{ "id": "s1", "lines": [line] }, { "id": "s2", "lines": ["How sweet"] }]
    }]
  })
}

fn song_list() -> Value {
  json!({
    "songs": [{"slug": "grace", "title": "grace", "tags": [], "collections": [], "slideCount": 2}],
    "corruptCount": 0
  })
}

fn pres_json(title: &str) -> Value {
  json!({
    "schemaVersion": 1,
    "slug": "welcome",
    "title": title,
    "tags": [],
    "collections": [],
    "sections": [{
      "id": "sec-1",
      "label": "Main",
      "type": "other",
      "slides": [{ "id": "p1", "lines": ["Hello"] }]
    }],
    "createdAt": "2026-12-20T00:00:00.000Z",
    "updatedAt": "2026-12-20T00:00:00.000Z"
  })
}

fn pres_list() -> Value {
  json!({
    "presentations": [{
      "slug": "welcome",
      "title": "welcome",
      "tags": [],
      "collections": [],
      "slideCount": 1,
      "updatedAt": "2026-12-20T00:00:00.000Z"
    }],
    "corruptCount": 0
  })
}

fn template_list() -> Value {
  json!({"templates": [], "corrupt": []})
}

fn change(kinds: &[LibraryChangeKind], paths: &[&str]) -> LibraryChange {
  LibraryChange {
    kinds: kinds.to_vec(),
    paths: paths.iter().map(|p| p.to_string()).collect(),
  }
}

fn s1_lines(ctl: &ControlState) -> Vec<String> {
  ctl
    .active_deck
    .as_ref()
    .unwrap()
    .sections
    .iter()
    .flat_map(|sec| sec.slides.iter())
    .find(|slide| slide.id == "s1")
    .unwrap()
    .lines
    .clone()
}

fn song_title(ctl: &ControlState) -> String {
  ctl.active_song.as_ref().unwrap().title.clone()
}

fn pres_title(ctl: &ControlState) -> String {
  ctl.active_presentation.as_ref().unwrap().title.clone()
}

fn song_open() -> ControlState {
  let be = FakeBackend::new();
  be.ok("listSongs", song_list());
  be.ok("readSong", song_json("Grace", "Amazing grace"));
  let mut ctl = ControlState::new();
  ctl.load_songs(&be);
  ctl.select_song(&be, "grace", true);
  ctl
}

fn pres_open() -> ControlState {
  let be = FakeBackend::new();
  be.ok("readPresentation", pres_json("Welcome"));
  let mut ctl = ControlState::new();
  ctl.select_presentation(&be, "welcome", false);
  ctl
}

const SONG_PATH: &str = "songs/grace/lyrics.txt";

#[test]
fn control_libchange_songs() {
  // A
  let mut ctl = song_open();
  let rev = ctl.output.output_state.rev;
  let be = FakeBackend::new();
  be.ok("listSongs", song_list());
  be.ok("readSong", song_json("Grace 2", "Edited outside"));
  ctl.handle_library_changed(&be, &change(&[LibraryChangeKind::Songs], &[SONG_PATH]));
  assert_eq!(be.call_names(), ["listSongs", "readSong"]);
  assert_eq!(song_title(&ctl), "Grace 2");
  assert_eq!(s1_lines(&ctl), ["Edited outside"]);
  assert_eq!(ctl.status_message, "Reloaded from disk: Grace 2");
  assert_eq!(ctl.output.output_state.rev, rev);
  assert!(ctl.toasts.toasts.is_empty());

  // B
  let mut ctl = song_open();
  let status = ctl.status_message.clone();
  let be = FakeBackend::new();
  be.ok("listSongs", song_list());
  ctl.handle_library_changed(
    &be,
    &change(&[LibraryChangeKind::Songs], &["songs/other/lyrics.txt"]),
  );
  assert_eq!(be.call_names(), ["listSongs"]);
  assert_eq!(song_title(&ctl), "Grace");
  assert_eq!(ctl.status_message, status);

  // D
  let mut ctl = song_open();
  let be = FakeBackend::new();
  be.ok("listSongs", song_list());
  ctl.handle_library_changed(
    &be,
    &change(
      &[LibraryChangeKind::Songs],
      &["songs/grace-2/lyrics.txt", "songs/grace"],
    ),
  );
  assert_eq!(be.call_names(), ["listSongs"]);
  assert_eq!(song_title(&ctl), "Grace");

  // E
  let mut ctl = song_open();
  let status = ctl.status_message.clone();
  let be = FakeBackend::new();
  be.ok("listSongs", song_list());
  be.fail("readSong", "IO_ERROR", "boom");
  ctl.handle_library_changed(&be, &change(&[LibraryChangeKind::Songs], &[SONG_PATH]));
  assert_eq!(be.call_names(), ["listSongs", "readSong"]);
  assert_eq!(song_title(&ctl), "Grace");
  assert_eq!(ctl.status_message, status);
  assert!(ctl.toasts.toasts.is_empty());

  // E2
  let mut ctl = song_open();
  let be = FakeBackend::new();
  be.fail("listSongs", "IO_ERROR", "boom");
  be.ok("readSong", song_json("Grace 4", "After fail"));
  ctl.handle_library_changed(&be, &change(&[LibraryChangeKind::Songs], &[SONG_PATH]));
  assert_eq!(ctl.toasts.toasts.len(), 1);
  assert_eq!(ctl.toasts.toasts[0].title, "boom");
  assert_eq!(be.calls_to("readSong").len(), 1);
  assert_eq!(song_title(&ctl), "Grace 4");
  assert_eq!(ctl.status_message, "Reloaded from disk: Grace 4");

  // C
  let mut ctl = ControlState::new();
  let be = FakeBackend::new();
  be.ok("listSongs", song_list());
  ctl.handle_library_changed(&be, &change(&[LibraryChangeKind::Songs], &[SONG_PATH]));
  assert_eq!(be.call_names(), ["listSongs"]);
}

#[test]
fn control_libchange_skips() {
  let mut ctl = song_open();
  let be = FakeBackend::new();
  ctl.handle_library_changed(
    &be,
    &change(
      &[
        LibraryChangeKind::Playlists,
        LibraryChangeKind::Media,
        LibraryChangeKind::Other,
      ],
      &["playlists/a.json", "media.json"],
    ),
  );
  ctl.handle_library_changed(&be, &change(&[], &[]));
  assert!(be.call_names().is_empty());
  assert_eq!(song_title(&ctl), "Grace");
}

#[test]
fn control_libchange_templates() {
  let mut ctl = ControlState::new();
  let be = FakeBackend::new();
  be.ok("listTemplates", template_list());
  ctl.handle_library_changed(
    &be,
    &change(&[LibraryChangeKind::Templates], &["templates/t.json"]),
  );
  assert_eq!(be.calls_to("listTemplates").len(), 1);
  assert!(be.calls_to("listSongs").is_empty());
  assert!(be.calls_to("listPresentations").is_empty());
  assert!(be.calls_to("readSong").is_empty());
}

#[test]
fn control_libchange_presentations() {
  let kinds = [LibraryChangeKind::Presentations];

  // H
  let mut ctl = pres_open();
  let be = FakeBackend::new();
  be.ok("listPresentations", pres_list());
  be.ok("readPresentation", pres_json("Welcome v2"));
  ctl.handle_library_changed(
    &be,
    &change(&kinds, &["presentations/welcome/presentation.json"]),
  );
  assert_eq!(be.call_names(), ["listPresentations", "readPresentation"]);
  assert_eq!(pres_title(&ctl), "Welcome v2");
  assert_eq!(ctl.status_message, "Reloaded from disk: Welcome v2");
  assert_eq!(ctl.active_deck.as_ref().unwrap().sections[0].label, "Main");

  // J
  let mut ctl = pres_open();
  let be = FakeBackend::new();
  be.ok("listPresentations", pres_list());
  ctl.handle_library_changed(
    &be,
    &change(
      &kinds,
      &[
        "presentations/other/presentation.json",
        "presentations/welcome",
      ],
    ),
  );
  assert_eq!(be.call_names(), ["listPresentations"]);

  // K
  let mut ctl = pres_open();
  ctl.status_message = "keep".to_string();
  let be = FakeBackend::new();
  be.ok("listPresentations", pres_list());
  be.fail("readPresentation", "IO_ERROR", "boom");
  ctl.handle_library_changed(
    &be,
    &change(&kinds, &["presentations/welcome/presentation.json"]),
  );
  assert_eq!(be.call_names(), ["listPresentations", "readPresentation"]);
  assert_eq!(pres_title(&ctl), "Welcome");
  assert_eq!(ctl.status_message, "keep");
  assert!(ctl.toasts.toasts.is_empty());
}

#[test]
fn control_libchange_order() {
  let mut ctl = song_open();
  let be = FakeBackend::new();
  be.ok("listSongs", song_list());
  be.ok("readSong", song_json("Grace 5", "All kinds"));
  be.ok("listTemplates", template_list());
  be.ok("listPresentations", pres_list());
  ctl.handle_library_changed(
    &be,
    &change(
      &[
        LibraryChangeKind::Songs,
        LibraryChangeKind::Templates,
        LibraryChangeKind::Presentations,
      ],
      &[SONG_PATH],
    ),
  );
  let wanted = [
    "listTemplates",
    "listPresentations",
    "listSongs",
    "readSong",
  ];
  let names: Vec<String> = be
    .call_names()
    .into_iter()
    .filter(|name| wanted.contains(&name.as_str()))
    .collect();
  assert_eq!(names, wanted);
  assert_eq!(song_title(&ctl), "Grace 5");
}
