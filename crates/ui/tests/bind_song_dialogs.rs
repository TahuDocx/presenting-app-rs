//! New Song dialog, and a lyrics file dropped on the Songs tab.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::io;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use i_slint_backend_testing::ElementHandle;
use presenting_ui::bind::Studio;
use presenting_ui::{ControlWindow, NewSong, SongProperties};
use serde_json::{Value, json};
use slint::platform::{Key, WindowEvent};
use slint::{ComponentHandle, LogicalSize, Model, SharedString};
use support::FakeBackend;

fn open() -> (Arc<FakeBackend>, ControlWindow, Rc<Studio>) {
  i_slint_backend_testing::init_no_event_loop();
  let backend = Arc::new(FakeBackend::new());
  let window = ControlWindow::new().unwrap();
  window.window().set_size(LogicalSize::new(1440.0, 900.0));
  let studio = Studio::new(&window, backend.clone());
  let events = window.window();
  events.dispatch_event(WindowEvent::WindowActiveChanged(true));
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

fn write(window: &ControlWindow, text: &str) {
  for letter in text.chars() {
    tap(window, letter);
  }
}

fn ctrl_n(window: &ControlWindow) {
  let control: SharedString = Key::Control.into();
  let events = window.window();
  events.dispatch_event(WindowEvent::KeyPressed {
    text: control.clone(),
  });
  tap(window, "n");
  events.dispatch_event(WindowEvent::KeyReleased { text: control });
  settle();
}

fn song() -> Value {
  json!({
    "schemaVersion": 1, "slug": "made", "title": "Made", "tags": [], "collections": [],
    "lyricsRaw": "", "sections": []
  })
}

#[test]
fn ctrl_n_opens_and_save_sends_every_field() {
  let (backend, window, studio) = open();
  let dialog = window.global::<NewSong>();
  assert!(!dialog.get_open());
  ctrl_n(&window);
  assert!(dialog.get_open());
  assert_eq!(dialog.get_max_lines(), 2, "the library's default");
  assert!(!dialog.get_can_create());

  // The title has the focus; Tab goes on to the stepper, the lyrics and the other fields.
  write(&window, "Made ");
  assert_eq!(dialog.get_title(), "Made ");
  assert!(dialog.get_can_create());
  tap(&window, Key::Tab);
  tap(&window, Key::UpArrow);
  tap(&window, Key::Tab);
  write(&window, "a\nb\nc\nd");
  assert_eq!(dialog.get_summary(), "1 sections · 2 slides");
  for text in ["Me", "G", "123", "Free"] {
    tap(&window, Key::Tab);
    write(&window, text);
  }
  tap(&window, Key::Tab);
  write(&window, "hymn,");
  assert_eq!(dialog.get_tag_draft(), "", "the comma adds the tag");
  write(&window, "Hymn");
  tap(&window, Key::Return);
  write(&window, "late");
  let tags: Vec<_> = dialog.get_tags().iter().collect();
  assert_eq!(tags, ["hymn"], "no tag twice");

  backend.ok("createSong", song());
  dialog.invoke_confirmed();
  let calls = backend.calls_to("createSong");
  assert_eq!(calls.len(), 1);
  let expected = json!({
    "title": "Made", "maxLinesPerSlide": 3, "lyricsText": "a\nb\nc\nd", "author": "Me", "key": "G",
    "ccli": "123", "copyright": "Free", "tags": ["hymn", "late"]
  });
  assert_eq!(calls[0][0], expected);
  assert!(!dialog.get_open());
  assert_eq!(studio.state().active_song_slug.as_deref(), Some("made"));
}

#[test]
fn blank_fields_are_not_sent() {
  let (backend, window, _studio) = open();
  let dialog = window.global::<NewSong>();
  dialog.set_title("not used".into());
  ctrl_n(&window);
  assert_eq!(dialog.get_title(), "");
  dialog.set_author("  ".into());
  dialog.set_lyrics("[Verse 1]\nHoly".into());
  dialog.invoke_edited();
  assert!(dialog.get_can_create(), "lyrics are enough");
  backend.ok("createSong", song());
  dialog.invoke_confirmed();
  let calls = backend.calls_to("createSong");
  let expected = json!({ "maxLinesPerSlide": 2, "lyricsText": "[Verse 1]\nHoly", "tags": [] });
  assert_eq!(calls[0][0], expected);
}

#[test]
fn failed_save_keeps_the_dialog_and_text() {
  let (backend, window, studio) = open();
  ctrl_n(&window);
  write(&window, "Made");
  backend.fail("createSong", "IO_ERROR", "Disk full");
  let dialog = window.global::<NewSong>();
  dialog.invoke_confirmed();
  assert!(dialog.get_open());
  assert_eq!(dialog.get_title(), "Made");
  assert_eq!(studio.state().toasts.toasts.len(), 1);
}

#[test]
fn cancel_then_open_again_is_empty() {
  let (backend, window, studio) = open();
  let dialog = window.global::<NewSong>();
  ctrl_n(&window);
  write(&window, "Made b"); // Ctrl+B and Space would be shortcuts behind the dialog
  assert_eq!(studio.state().active_slide_index, None);
  dialog.invoke_add_tag();
  tap(&window, Key::Escape);
  assert!(!dialog.get_open());
  assert!(!studio.state().new_song_modal_open);
  ctrl_n(&window);
  assert_eq!(dialog.get_title(), "");
  assert_eq!(dialog.get_summary(), "0 sections · 0 slides");
  dialog.invoke_cancelled();
  assert!(!dialog.get_open());
  assert!(backend.calls_to("createSong").is_empty());
  tap(&window, Key::RightArrow);
  assert!(
    studio.state().active_slide_index.is_some(),
    "the shortcuts work again"
  );
}

#[test]
fn hints_come_from_the_lyrics() {
  let (_backend, window, _studio) = open();
  let dialog = window.global::<NewSong>();
  ctrl_n(&window);
  assert_eq!(dialog.get_title_hint(), "e.g. Great Are You Lord");
  assert_eq!(dialog.get_key_hint(), "e.g. G");
  dialog.set_lyrics("Title: Amazing Grace\nAuthor: John Newton\nKey: G\n\n[Verse 1]\nx".into());
  dialog.invoke_edited();
  assert_eq!(dialog.get_title_hint(), "Auto: Amazing Grace");
  assert_eq!(dialog.get_author_hint(), "Auto: John Newton");
  assert_eq!(dialog.get_key_hint(), "Auto: G");
  assert_eq!(dialog.get_ccli_hint(), "e.g. 22025");
  assert_eq!(
    dialog.get_copyright_hint(),
    "Public Domain or publisher notice"
  );
}

#[test]
fn tags_can_be_removed_and_long_lyrics_stay_in_the_window() {
  let (_backend, window, _studio) = open();
  let dialog = window.global::<NewSong>();
  ctrl_n(&window);
  dialog.set_tag_draft("a, b, c".into());
  dialog.invoke_add_tag();
  dialog.invoke_remove_tag(1);
  let tags: Vec<_> = dialog.get_tags().iter().collect();
  assert_eq!(tags, ["a", "c"]);
  dialog.set_lyrics("line\n".repeat(200).into());
  dialog.invoke_edited();
  for height in [900.0, 500.0] {
    window.window().set_size(LogicalSize::new(1440.0, height));
    settle();
    let create = ElementHandle::find_by_accessible_label(&window, "Create Song");
    let create = create.last().expect("the button");
    let bottom = create.absolute_position().y + create.size().height;
    assert!(bottom <= height, "{bottom} in a window of {height}");
  }
}

fn grace() -> Value {
  json!({
    "schemaVersion": 1, "slug": "amazing-grace", "title": "Amazing Grace", "author": "John Newton",
    "key": "G", "ccli": "22025", "copyright": "Public Domain", "tags": ["Hymn", "Grace"],
    "collections": [], "maxLinesPerSlide": 4, "lyricsRaw": "", "sections": []
  })
}

/// The Song Properties dialog of `grace`.
fn open_properties() -> (Arc<FakeBackend>, ControlWindow, Rc<Studio>) {
  let (backend, window, studio) = open();
  backend.ok("readSong", grace());
  studio.dispatch(|state, be| state.open_song_properties_modal(be, "amazing-grace"));
  settle();
  assert!(window.global::<SongProperties>().get_open());
  (backend, window, studio)
}

#[test]
fn properties_show_and_save_every_field() {
  let (backend, window, studio) = open_properties();
  let dialog = window.global::<SongProperties>();
  assert_eq!(dialog.get_slug(), "amazing-grace");
  assert_eq!(dialog.get_title(), "Amazing Grace");
  assert_eq!(dialog.get_max_lines(), 4);
  let fields = [
    dialog.get_author(),
    dialog.get_key(),
    dialog.get_ccli(),
    dialog.get_copyright(),
  ];
  assert_eq!(fields, ["John Newton", "G", "22025", "Public Domain"]);
  let tags: Vec<_> = dialog.get_tags().iter().collect();
  assert_eq!(tags, ["Hymn", "Grace"]);

  write(&window, " 2"); // the title has the focus, with the cursor at its start or end
  dialog.set_title(" Grace 2 ".into());
  dialog.set_max_lines(3);
  dialog.set_author("  ".into());
  dialog.set_key("A".into());
  dialog.set_tag_draft("hymn, slow".into()); // differs only in case: not added twice
  backend.ok("updateSongProperties", grace());
  dialog.invoke_confirmed();
  let calls = backend.calls_to("updateSongProperties");
  let expected = json!({
    "slug": "amazing-grace", "title": "Grace 2", "key": "A", "ccli": "22025",
    "copyright": "Public Domain", "tags": ["Hymn", "Grace", "slow"], "maxLinesPerSlide": 3
  });
  assert_eq!(calls[0][0], expected);
  assert!(!dialog.get_open());
  assert!(studio.state().song_properties_target.is_none());
}

#[test]
fn properties_need_a_title_and_stay_open_after_a_failed_save() {
  let (backend, window, studio) = open_properties();
  let dialog = window.global::<SongProperties>();
  dialog.set_title("  ".into());
  dialog.invoke_edited();
  assert!(!dialog.get_can_save());
  dialog.invoke_confirmed();
  assert!(backend.calls_to("updateSongProperties").is_empty());
  dialog.set_title("New name".into());
  dialog.invoke_edited();
  assert!(dialog.get_can_save());
  backend.fail("updateSongProperties", "IO_ERROR", "Disk full");
  dialog.invoke_confirmed();
  assert!(dialog.get_open());
  assert_eq!(dialog.get_title(), "New name");

  tap(&window, Key::Escape);
  assert!(!dialog.get_open());
  // Opened again it shows the song, not the old text.
  studio.dispatch(|state, be| state.open_song_properties_modal(be, "amazing-grace"));
  assert_eq!(dialog.get_title(), "Amazing Grace");
}

#[test]
fn properties_tags_are_added_and_removed() {
  let (_backend, window, _studio) = open_properties();
  let dialog = window.global::<SongProperties>();
  dialog.invoke_remove_tag(0);
  dialog.set_tag_draft("GRACE".into());
  dialog.invoke_add_tag();
  dialog.set_tag_draft("Easter,".into());
  dialog.invoke_tag_edited();
  assert_eq!(dialog.get_tag_draft(), "");
  let tags: Vec<_> = dialog.get_tags().iter().collect();
  assert_eq!(tags, ["Grace", "Easter"]);
}

/// Drop `files` (name and content) on the window.
fn drop_files(studio: &Studio, files: &[(&str, &[u8])]) {
  let paths = files
    .iter()
    .map(|(name, _)| PathBuf::from("C:/x").join(name));
  studio.files_dropped(&paths.collect::<Vec<_>>(), |path| {
    let name = path.file_name().unwrap().to_str().unwrap();
    let file = files.iter().find(|(known, _)| *known == name);
    let (_, bytes) = file.ok_or(io::ErrorKind::NotFound)?;
    if *bytes == b"unreadable" {
      return Err(io::ErrorKind::PermissionDenied.into());
    }
    Ok(bytes.to_vec())
  });
  settle();
}

#[test]
fn a_dropped_txt_file_opens_the_dialog() {
  let (_backend, window, studio) = open();
  let dialog = window.global::<NewSong>();
  let text = "\u{feff}[Verse 1]\r\none\r\ntwo\r\n\r\nthree";
  let files: [(&str, &[u8]); 2] = [("a.png", b"-"), ("Kasih Setia.TXT", text.as_bytes())];
  drop_files(&studio, &files);
  assert!(dialog.get_open());
  assert_eq!(dialog.get_title(), "Kasih Setia");
  assert_eq!(dialog.get_lyrics(), "[Verse 1]\none\ntwo\n\nthree");
  assert_eq!(dialog.get_summary(), "1 sections · 2 slides");
  assert!(studio.state().toasts.toasts.is_empty());
}

#[test]
fn a_file_dropped_on_the_open_dialog_fills_it() {
  let (_backend, window, studio) = open();
  let dialog = window.global::<NewSong>();
  window.set_active_bottom_tab(3); // Ctrl+N works from every tab
  settle();
  ctrl_n(&window);
  dialog.set_author("Me".into());
  drop_files(&studio, &[("Holy.txt", b"[Verse 1]\r\none")]);
  assert_eq!(dialog.get_title(), "Holy");
  assert_eq!(dialog.get_lyrics(), "[Verse 1]\none");
  assert_eq!(dialog.get_summary(), "1 sections · 1 slides");
  assert_eq!(dialog.get_author(), "Me", "the other fields stay");

  // A title that is there already stays too.
  drop_files(&studio, &[("other.txt", b"two")]);
  assert_eq!(dialog.get_title(), "Holy");
  assert_eq!(dialog.get_lyrics(), "two");
  drop_files(&studio, &[("a.png", b"-")]);
  assert_eq!(dialog.get_lyrics(), "two");
  let state = studio.state();
  let toast = state.toasts.toasts.last().unwrap();
  assert_eq!(toast.title, "Unsupported drop file");
}

#[test]
fn nothing_is_dropped_behind_another_dialog() {
  let (_backend, window, studio) = open();
  studio.dispatch(|state, _| state.request_app_close_prompt());
  settle();
  drop_files(&studio, &[("Holy.txt", b"one")]);
  assert!(!window.global::<NewSong>().get_open());
}

#[test]
fn other_files_and_tabs_do_not_open_it() {
  let (_backend, window, studio) = open();
  let dialog = window.global::<NewSong>();
  drop_files(&studio, &[("song.docx", b"-")]);
  let titles = || {
    let state = studio.state();
    let toasts = state.toasts.toasts.iter();
    toasts.map(|toast| toast.title.clone()).collect::<Vec<_>>()
  };
  assert_eq!(titles(), ["Unsupported drop file"]);
  drop_files(&studio, &[("song.txt", b"unreadable")]);
  assert_eq!(titles().len(), 2);
  drop_files(&studio, &[]);
  window.set_active_bottom_tab(3);
  settle();
  drop_files(&studio, &[("song.txt", b"words")]);
  assert!(!dialog.get_open(), "not on the Bible tab");
}
