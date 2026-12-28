//! Quick Edit dialog: the lyrics of a song as text, Format Lyrics, saving with one undo step, and the guards.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use i_slint_backend_testing::ElementHandle;
use presenting_ui::bind::Studio;
use presenting_ui::{ControlWindow, QuickEdit};
use serde_json::{Value, json};
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, LogicalSize, SharedString};
use support::FakeBackend;

const LYRICS: &str = "[Verse 1]\nfirst line\n";

fn song(lyrics: &str) -> Value {
  json!({
    "schemaVersion": 1, "slug": "made", "title": "Made", "tags": [], "collections": [],
    "maxLinesPerSlide": 2, "sectionTypes": {"verse 1": "verse"}, "lyricsRaw": lyrics,
    "sections": [{"id": "s1", "label": "Verse 1", "type": "verse",
      "slides": [{"id": "s1-1", "lines": ["first line"]}]}]
  })
}

/// The window with the dialog open on a song that is not the open one.
fn open() -> (Arc<FakeBackend>, ControlWindow, Rc<Studio>) {
  i_slint_backend_testing::init_no_event_loop();
  let backend = Arc::new(FakeBackend::new());
  backend.ok("readSong", song(LYRICS));
  let window = ControlWindow::new().unwrap();
  window.window().set_size(LogicalSize::new(1440.0, 900.0));
  let studio = Studio::new(&window, backend.clone());
  let events = window.window();
  events.dispatch_event(WindowEvent::WindowActiveChanged(true));
  settle();
  studio.dispatch(|state, be| state.open_quick_edit_modal(be, "made"));
  settle();
  (backend, window, studio)
}

fn settle() {
  i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(20));
}

fn tap(window: &ControlWindow, key: impl Into<SharedString>) {
  let text = key.into();
  let window = window.window();
  window.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
  window.dispatch_event(WindowEvent::KeyReleased { text });
  settle();
}

fn click(window: &ControlWindow, label: &str) {
  let found = ElementHandle::find_by_accessible_label(window, label).last();
  let element = found.expect(label);
  let (at, size) = (element.absolute_position(), element.size());
  let position = LogicalPosition::new(at.x + size.width / 2.0, at.y + size.height / 2.0);
  let button = PointerEventButton::Left;
  let events = window.window();
  events.dispatch_event(WindowEvent::PointerMoved { position });
  events.dispatch_event(WindowEvent::PointerPressed { position, button });
  events.dispatch_event(WindowEvent::PointerReleased { position, button });
  settle();
}

/// Put `text` into the field as if it was typed.
fn write(window: &ControlWindow, text: &str) {
  let dialog = window.global::<QuickEdit>();
  dialog.set_lyrics(text.into());
  dialog.invoke_edited();
  settle();
}

#[test]
fn quick_edit_shows_the_lyrics_and_counts_the_slides() {
  let (_backend, window, _studio) = open();
  let dialog = window.global::<QuickEdit>();
  assert!(dialog.get_open() && window.get_dialog_open());
  assert_eq!(dialog.get_title(), "Quick Edit \u{2014} Made");
  assert_eq!(dialog.get_lyrics(), LYRICS);
  assert_eq!(dialog.get_summary(), "1 sections \u{b7} 1 slides");
  assert_eq!(dialog.get_max_lines(), 2);
  assert!(dialog.get_can_save());

  // The field has the focus: typing goes into it, not to a shortcut.
  tap(&window, "x");
  assert_eq!(dialog.get_lyrics().len(), LYRICS.len() + 1);
  write(&window, "[Verse 1]\na\nb\nc\n\n[Chorus]\nd");
  assert_eq!(dialog.get_summary(), "2 sections \u{b7} 3 slides");
  write(&window, " \n ");
  assert!(!dialog.get_can_save());
}

#[test]
fn quick_edit_formats_the_text_as_react_does() {
  let (backend, window, _studio) = open();
  let dialog = window.global::<QuickEdit>();
  // Text and result: `serializeLyrics(parseLyricsText(...))` of shared/lyrics.ts, run with node on 2026-12-28.
  write(
    &window,
    "[verse 1]\none\ntwo\nthree\n\n\n\n[Chorus]\n  sing  \n",
  );
  click(&window, "Format Lyrics");
  assert_eq!(
    dialog.get_lyrics(),
    "Title: Made\n\n[verse 1]\none\ntwo\n\nthree\n\n[Chorus]\nsing\n"
  );
  assert_eq!(dialog.get_summary(), "2 sections \u{b7} 3 slides");
  assert!(backend.calls_to("saveSong").is_empty(), "only Save writes");
}

#[test]
fn quick_edit_saves_once_and_undo_brings_the_old_lyrics_back() {
  let (backend, window, studio) = open();
  write(&window, "[Verse 1]\nnew line\n");
  backend.ok("saveSong", song("[Verse 1]\nnew line\n"));
  click(&window, "Save Lyrics");
  assert!(!window.global::<QuickEdit>().get_open());
  assert_eq!(backend.calls_to("saveSong").len(), 1);
  let sent = backend.calls_to("saveSong")[0].to_string();
  assert!(sent.contains("new line"), "{sent}");
  let label = studio.state().history.past.last().unwrap().label.clone();
  assert_eq!(label, "Quick Edit Made");
  studio.dispatch(|state, be| {
    state.undo(be);
  });
  let sent = backend.calls_to("saveSong")[1].to_string();
  assert!(sent.contains("first line"), "{sent}");
}

#[test]
fn quick_edit_keeps_the_text_when_saving_fails() {
  let (backend, window, studio) = open();
  let dialog = window.global::<QuickEdit>();
  write(&window, "[Verse 1]\nnew line\n");
  backend.fail("saveSong", "IO_ERROR", "disk full");
  backend.ok("logError", json!(null));
  click(&window, "Save Lyrics");
  assert!(dialog.get_open());
  assert_eq!(dialog.get_lyrics(), "[Verse 1]\nnew line\n");
  assert_eq!(studio.state().toasts.toasts[0].title, "disk full");

  // Escape drops the text; opened again, the dialog shows the saved lyrics.
  tap(&window, Key::Escape);
  assert!(!dialog.get_open());
  studio.dispatch(|state, be| state.open_quick_edit_modal(be, "made"));
  assert_eq!(dialog.get_lyrics(), LYRICS);
}

#[test]
fn quick_edit_saves_nothing_in_a_read_only_library() {
  let (backend, window, studio) = open();
  studio.dispatch(|state, _| state.library_lock.read_only = true);
  settle();
  assert!(!window.global::<QuickEdit>().get_can_save());
  click(&window, "Save Lyrics");
  assert!(backend.calls_to("saveSong").is_empty());
}
