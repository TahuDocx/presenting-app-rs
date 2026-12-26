//! Slides panel on `ControlState`: the deck, presenting, and the header buttons.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::rc::Rc;
use std::sync::Arc;

use i_slint_backend_testing::ElementHandle;
use presenting_core::content::{DeckItemKind, Presentation, Song};
use presenting_ui::bind::Studio;
use presenting_ui::{ControlWindow, SlidesBridge};
use slint::{Color, ComponentHandle, Model};
use support::FakeBackend;

/// The window on the built-in demo deck (4 sections, 6 slides).
fn open() -> (ControlWindow, Rc<Studio>) {
  i_slint_backend_testing::init_no_event_loop();
  let window = ControlWindow::new().unwrap();
  let studio = Studio::new(&window, Arc::new(FakeBackend::new()));
  studio.dispatch(|_, _| {});
  (window, studio)
}

#[test]
fn slides_panel_shows_the_deck() {
  let (window, _studio) = open();
  let bridge = window.global::<SlidesBridge>();
  assert_eq!(window.get_active_deck_title(), "Amazing Grace");
  let numbers: Vec<_> = window.get_slides().iter().map(|s| s.number_label).collect();
  assert_eq!(numbers, ["01", "02", "03", "04", "05", "06"]);
  let chips: Vec<_> = window
    .get_arrangement_chips()
    .iter()
    .map(|c| format!("{}@{}", c.label, c.slide_index))
    .collect();
  assert_eq!(chips, ["Verse 1@0", "Chorus@2", "Verse 2@3", "Bridge@5"]);
  let groups: Vec<_> = bridge
    .get_groups()
    .iter()
    .map(|g| format!("{}|{}|{}", g.label, g.first, g.count_label))
    .collect();
  assert_eq!(
    groups,
    [
      "Verse 1|0|2 slides",
      "Chorus|2|1 slide",
      "Verse 2|3|2 slides",
      "Bridge|5|1 slide"
    ]
  );
  let first = bridge.get_rows().row_data(0).unwrap();
  assert_eq!(
    first.summary,
    "Amazing grace how sweet the sound · That saved a wretch like me"
  );
  assert_eq!(first.lines_label, "2 lines");
  assert!(!bridge.get_has_song());
  assert!(!bridge.get_can_edit_slide());
  assert_eq!(
    bridge.get_footer_hint(),
    "Right-click any slide for actions · Space / → Next"
  );
}

#[test]
fn slides_panel_says_what_to_do_when_it_is_empty() {
  let (window, studio) = open();
  let shows = |text: &str| ElementHandle::find_by_accessible_label(&window, text).count() > 0;
  let title = "Select a song or presentation";
  assert!(!shows(title));
  studio.dispatch(|state, _| state.set_active_deck(None));
  assert!(shows(title));
  assert!(shows(
    "Choose an item from Songs or Service Plan to view and present slides."
  ));
  window.global::<SlidesBridge>().invoke_view_selected(1);
  assert!(shows(title), "also in List view");
}

#[test]
fn slides_clicks_present_and_switch_the_view() {
  let (window, studio) = open();
  let bridge = window.global::<SlidesBridge>();
  let active_chips = || {
    let chips = window.get_arrangement_chips();
    chips.iter().map(|c| c.is_active).collect::<Vec<_>>()
  };
  window.invoke_slide_selected(2);
  assert_eq!(window.get_active_slide_index(), 2);
  assert_eq!(active_chips(), [false, true, false, false]);
  assert!(window.get_slides().row_data(2).unwrap().is_live);
  bridge.invoke_chip_clicked(2);
  assert_eq!(window.get_active_slide_index(), 3);
  bridge.invoke_slide_double_clicked(5);
  assert_eq!(window.get_active_slide_index(), 5);
  bridge.invoke_view_selected(1);
  assert_eq!(window.get_slides_view_mode(), 1);
  assert_eq!(studio.state().view_mode as u8, 1);
}

#[test]
fn slides_header_buttons_open_the_editors() {
  let (window, studio) = open();
  let bridge = window.global::<SlidesBridge>();
  bridge.invoke_quick_slide_clicked();
  assert!(studio.state().quick_slide_open);
  studio.dispatch(|state, _| {
    state.active_song = Some(Song {
      slug: "grace".to_string(),
      ..Song::default()
    });
  });
  assert!(bridge.get_has_song());
  bridge.invoke_quick_edit_clicked();
  assert!(studio.state().quick_edit_song_target.is_some());
  studio.dispatch(|state, _| {
    state.active_presentation = Some(Presentation {
      slug: "talk".to_string(),
      ..Presentation::default()
    });
    state.active_deck.as_mut().unwrap().kind = DeckItemKind::Presentation;
  });
  assert!(bridge.get_can_edit_slide());
  bridge.invoke_edit_slide_clicked();
  assert_eq!(studio.state().editing_slide_id.as_deref(), Some("ag-v1-1"));
}

#[test]
fn slides_colours_follow_the_section_types() {
  let (window, studio) = open();
  let bridge = window.global::<SlidesBridge>();
  let blue = Color::from_rgb_u8(0x3b, 0x82, 0xf6);
  assert_eq!(bridge.get_slide_colors().row_data(0), Some(blue));
  studio.dispatch(|state, _| {
    let verse = state.section_types.iter_mut().find(|t| t.id == "verse");
    verse.unwrap().custom_color = Some("#102030".to_string());
  });
  let custom = Some(Color::from_rgb_u8(0x10, 0x20, 0x30));
  assert_eq!(bridge.get_slide_colors().row_data(0), custom);
  assert_eq!(bridge.get_chip_colors().row_data(0), custom);
  assert_eq!(bridge.get_group_colors().row_data(0), custom);
}
