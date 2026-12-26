//! The menu of a slide.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::rc::Rc;
use std::sync::Arc;

use presenting_core::content::Song;
use presenting_ui::ControlWindow;
use presenting_ui::bind::Studio;
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, LogicalSize, Model};
use support::FakeBackend;

/// The window on the built-in demo deck.
fn open() -> (Arc<FakeBackend>, ControlWindow, Rc<Studio>) {
  i_slint_backend_testing::init_no_event_loop();
  let backend = Arc::new(FakeBackend::new());
  let window = ControlWindow::new().unwrap();
  window.window().set_size(LogicalSize::new(1440.0, 900.0));
  let studio = Studio::new(&window, backend.clone());
  studio.dispatch(|_, _| {});
  (backend, window, studio)
}

fn with_song(studio: &Studio) {
  studio.dispatch(|state, _| {
    state.active_song = Some(Song {
      slug: "grace".to_string(),
      ..Song::default()
    });
  });
}

/// `id|label` per entry, `!` when disabled, `-` for a separator.
fn menu(window: &ControlWindow, index: i32) -> Vec<String> {
  window.invoke_context_menu_opening("slide".into(), index);
  let entries = window.get_context_menu_items();
  let lines = entries.iter().map(|entry| {
    if entry.is_separator {
      return "-".to_string();
    }
    let off = if entry.disabled { "!" } else { "" };
    format!("{off}{}|{}", entry.id, entry.label)
  });
  lines.collect()
}

fn right_click(window: &ControlWindow, x: f32, y: f32) {
  let position = LogicalPosition::new(x, y);
  let button = PointerEventButton::Right;
  let slint_window = window.window();
  slint_window.dispatch_event(WindowEvent::PointerMoved { position });
  slint_window.dispatch_event(WindowEvent::PointerPressed { position, button });
  slint_window.dispatch_event(WindowEvent::PointerReleased { position, button });
}

/// Right-click the first card of the grid and pick an entry.
fn pick(window: &ControlWindow, id: &str) {
  right_click(window, 330.0, 190.0);
  assert_eq!(window.get_context_menu_kind(), "slide");
  assert_eq!(window.get_context_menu_index(), 0);
  window.invoke_menu_action(id.into());
}

#[test]
fn slidemenu_entries_match_react() {
  let (_backend, window, studio) = open();
  assert_eq!(
    menu(&window, 0),
    [
      "slide-present|Present Live",
      "slide-duplicate|Duplicate Slide",
      "slide-section-type|Section Type",
      "-",
      "slide-delete|Delete Slide"
    ]
  );
  assert!(menu(&window, -1).is_empty());
  with_song(&studio);
  assert_eq!(
    menu(&window, 0),
    [
      "slide-present|Present Live",
      "slide-duplicate|Duplicate Slide",
      "slide-section-type|Section Type",
      "slide-set-bg|Set Slide Background",
      "slide-quick-edit|Quick Edit Lyrics…",
      "slide-convert|Convert to Presentation…",
      "-",
      "slide-delete|Delete Slide"
    ]
  );
}

#[test]
fn slidemenu_stays_closed_on_an_empty_area() {
  let (_backend, window, studio) = open();
  studio.dispatch(|state, _| state.active_deck = None);
  right_click(&window, 330.0, 190.0);
  assert_eq!(window.get_context_menu_index(), -1);
  assert!(!window.get_context_menu_open());
}

#[test]
fn slidemenu_opens_on_a_slide() {
  let (_backend, window, _studio) = open();
  right_click(&window, 330.0, 190.0);
  assert!(window.get_context_menu_open());
}

#[test]
fn slidemenu_present_duplicate_and_delete() {
  let (_backend, window, studio) = open();
  pick(&window, "slide-present");
  assert_eq!(window.get_active_slide_index(), 0);
  pick(&window, "slide-duplicate");
  assert_eq!(window.get_slides().row_count(), 7);
  pick(&window, "slide-delete");
  assert!(window.get_danger_open());
  assert_eq!(window.get_danger_title(), "Delete Slide");
  assert_eq!(window.get_danger_confirm_label(), "Delete Slide");
  assert_eq!(window.get_slides().row_count(), 7);
  assert!(studio.state().pending_confirm.is_some());
}

#[test]
fn slidemenu_quick_edit_opens_the_song() {
  let (backend, window, studio) = open();
  with_song(&studio);
  pick(&window, "slide-quick-edit");
  assert!(studio.state().quick_edit_song_target.is_some());
  assert!(backend.calls_to("readSong").is_empty());
}
