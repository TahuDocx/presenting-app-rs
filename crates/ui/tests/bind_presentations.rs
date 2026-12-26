//! Presentations tab on `ControlState`: cards, filters, search, row menu and delete dialog.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::rc::Rc;
use std::sync::Arc;

use i_slint_backend_testing::ElementHandle;
use presenting_core::workspace::BottomBinTabId;
use presenting_ui::bind::Studio;
use presenting_ui::{ControlWindow, PresBridge};
use serde_json::json;
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{Color, ComponentHandle, LogicalPosition, LogicalSize, Model};
use support::FakeBackend;

fn open() -> (Arc<FakeBackend>, ControlWindow, Rc<Studio>) {
  i_slint_backend_testing::init_no_event_loop();
  let backend = Arc::new(FakeBackend::new());
  let decks = json!([
    {"slug": "zulu-welcome", "title": "Zulu Welcome", "tags": ["Welcome"],
     "collections": ["Sermons"], "slideCount": 1, "previewLines": ["Zulu Poster", "Second"],
     "updatedAt": "2026-01-01T00:00:00Z"},
    {"slug": "announce", "title": "Notices", "tags": [], "collections": [], "slideCount": 3,
     "updatedAt": "2026-01-01T00:00:00Z"},
    {"slug": "broken", "title": "Broken Deck", "tags": [], "collections": [], "slideCount": 0,
     "updatedAt": "", "corrupt": true},
  ]);
  backend.ok(
    "listPresentations",
    json!({"presentations": decks, "corruptCount": 1}),
  );
  let window = ControlWindow::new().unwrap();
  window.window().set_size(LogicalSize::new(1440.0, 900.0));
  let studio = Studio::new(&window, backend.clone());
  studio.dispatch(|state, be| {
    state.set_bottom_tab(be, BottomBinTabId::Presentations);
    state.load_presentations(be);
  });
  (backend, window, studio)
}

fn titles(window: &ControlWindow) -> Vec<String> {
  let rows = window.get_decks();
  rows.iter().map(|row| row.title.to_string()).collect()
}

fn right_click(window: &ControlWindow, label: &str) {
  let element = ElementHandle::find_by_accessible_label(window, label).next();
  let element = element.expect(label);
  let (at, size) = (element.absolute_position(), element.size());
  let position = LogicalPosition::new(at.x + size.width / 2.0, at.y + size.height / 2.0);
  let button = PointerEventButton::Right;
  let window = window.window();
  window.dispatch_event(WindowEvent::PointerMoved { position });
  window.dispatch_event(WindowEvent::PointerPressed { position, button });
  window.dispatch_event(WindowEvent::PointerReleased { position, button });
}

#[test]
fn bindpres_cards_sidebar_and_tag_filters() {
  let (_backend, window, _studio) = open();
  let bridge = window.global::<PresBridge>();
  assert_eq!(bridge.get_total(), 3);
  assert_eq!(titles(&window), ["Zulu Welcome", "Notices", "Broken Deck"]);
  let first = window.get_decks().row_data(0).unwrap();
  assert_eq!(
    (first.slides_count.as_str(), first.subtitle.as_str()),
    ("1 slide", "Second")
  );
  assert_eq!(first.bg_color_a, Color::from_rgb_u8(0x13, 0x3B, 0x34));
  let extra = bridge.get_extra();
  assert_eq!(extra.row_data(0).unwrap().heading, "Zulu Poster");
  assert_eq!(extra.row_data(0).unwrap().footer, "Sermons \u{b7} Welcome");
  assert_eq!(extra.row_data(1).unwrap().footer, "Deck");
  let counts: Vec<String> = extra.iter().map(|deck| deck.count.to_string()).collect();
  assert_eq!(counts, ["1", "3", ""]); // the list's SLIDES column, empty for a corrupt deck
  assert_eq!(
    window.get_decks().row_data(2).unwrap().slides_count,
    "Corrupt"
  );

  bridge.invoke_sidebar_clicked(1);
  assert_eq!(titles(&window), ["Zulu Welcome"]);
  bridge.invoke_sidebar_clicked(1);
  assert_eq!(titles(&window).len(), 3);
  bridge.invoke_tag_clicked(1);
  assert_eq!(titles(&window), ["Zulu Welcome"]);
  assert_eq!(bridge.get_selected_tag(), 1);
}

#[test]
fn bindpres_search_and_empty_state() {
  let (backend, window, _studio) = open();
  let bridge = window.global::<PresBridge>();
  let none = json!({"query": "zz", "songSlugs": [], "presentationSlugs": [], "hits": []});
  backend.ok("searchLibrary", none);
  bridge.invoke_search_edited("zz".into());
  assert_eq!(
    backend.calls_to("searchLibrary"),
    [json!(["zz", "presentation"])]
  );
  assert!(titles(&window).is_empty());
  assert_eq!(
    bridge.get_empty_title(),
    "No presentations match this filter"
  );
  assert_eq!(bridge.get_empty_action(), "");
}

#[test]
fn bindpres_clicks_menu_and_delete_dialog() {
  let (backend, window, studio) = open();
  let bridge = window.global::<PresBridge>();
  let before = backend.call_names();
  bridge.invoke_deck_clicked(2); // the corrupt deck
  assert_eq!(backend.call_names(), before);
  bridge.invoke_deck_clicked(0);
  assert_eq!(
    backend.calls_to("readPresentation"),
    [json!(["zulu-welcome"])]
  );
  right_click(&window, "Zulu Welcome"); // the footer title
  let items: Vec<String> = window
    .get_context_menu_items()
    .iter()
    .filter(|item| !item.is_separator)
    .map(|item| item.label.to_string())
    .collect();
  assert_eq!(
    items,
    [
      "Present",
      "Add to Service",
      "Open in Slide Editor",
      "Collections",
      "Duplicate",
      "Reveal in File Manager",
      "Delete\u{2026}"
    ]
  );
  window.invoke_menu_action("delete".into());
  assert!(
    bridge
      .get_delete_text()
      .starts_with("Permanently delete \"Zulu Welcome\"")
  );
  bridge.invoke_delete_confirmed();
  assert_eq!(
    backend.calls_to("deletePresentation"),
    [json!(["zulu-welcome"])]
  );
  assert_eq!(bridge.get_delete_text(), "");

  bridge.invoke_new_clicked();
  bridge.invoke_quick_slide_clicked();
  assert!(studio.state().new_presentation_modal_open && studio.state().quick_slide_open);
}
