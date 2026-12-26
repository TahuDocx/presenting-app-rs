//! Songs tab on `ControlState`: rows, filters, search, row menu and delete dialog.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::rc::Rc;
use std::sync::Arc;

use i_slint_backend_testing::ElementHandle;
use presenting_ui::bind::Studio;
use presenting_ui::{ControlWindow, SongsBridge};
use serde_json::json;
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, LogicalSize, Model};
use support::FakeBackend;

fn open() -> (Arc<FakeBackend>, ControlWindow, Rc<Studio>) {
  i_slint_backend_testing::init_no_event_loop();
  let backend = Arc::new(FakeBackend::new());
  let songs = json!([
    {"slug": "amazing-grace", "title": "Zulu Grace", "author": "John Newton", "key": "G",
     "tags": ["Hymn", "Grace"], "collections": ["Hymnal"], "slideCount": 9},
    {"slug": "build-my-life", "title": "Build My Life", "tags": ["Modern"], "collections": [],
     "slideCount": 4},
    {"slug": "broken", "title": "Broken", "tags": [], "collections": [], "slideCount": 0,
     "corrupt": true},
  ]);
  backend.ok("listSongs", json!({"songs": songs, "corruptCount": 1}));
  let window = ControlWindow::new().unwrap();
  window.window().set_size(LogicalSize::new(1440.0, 900.0));
  let studio = Studio::new(&window, backend.clone());
  studio.dispatch(|state, be| state.load_songs(be));
  (backend, window, studio)
}

/// Titles of the rows shown.
fn titles(window: &ControlWindow) -> Vec<String> {
  let rows = window.get_songs();
  rows.iter().map(|row| row.title.to_string()).collect()
}

/// `label count` of each sidebar row, `*` in front of the selected one.
fn sidebar(window: &ControlWindow) -> Vec<String> {
  let rows = window.global::<SongsBridge>().get_sidebar();
  let lines = rows.iter().map(|row| {
    let mark = if row.selected { "*" } else { "" };
    format!("{mark}{} {}", row.label, row.count)
  });
  lines.collect()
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
fn bindsongs_rows_sidebar_and_tag_filters() {
  let (_backend, window, _studio) = open();
  let bridge = window.global::<SongsBridge>();
  assert_eq!(bridge.get_total(), 3);
  assert_eq!(titles(&window), ["Zulu Grace", "Build My Life", "Broken"]);
  assert_eq!(
    sidebar(&window),
    ["*All Songs 3", "Hymnal 1", "Recent ", "Flagged 1"]
  );
  let first = window.get_songs().row_data(0).unwrap();
  assert_eq!(
    (
      first.author.as_str(),
      first.tags.as_str(),
      first.slides_count.as_str()
    ),
    ("John Newton", "Hymn \u{b7} Grace", "9")
  );
  let broken = window.get_songs().row_data(2).unwrap();
  assert_eq!(broken.author, "Corrupt song file");
  assert!(broken.is_flagged && broken.slides_count.is_empty());

  let tags: Vec<String> = bridge.get_tags().iter().map(Into::into).collect();
  assert_eq!(tags, ["All", "Grace", "Hymn", "Modern"]);
  bridge.invoke_tag_clicked(3);
  assert_eq!(titles(&window), ["Build My Life"]);
  assert_eq!(bridge.get_selected_tag(), 3);

  bridge.invoke_tag_clicked(0);
  bridge.invoke_sidebar_clicked(1);
  assert_eq!(titles(&window), ["Zulu Grace"]);
  bridge.invoke_sidebar_clicked(1);
  assert_eq!(titles(&window).len(), 3);
  bridge.invoke_sidebar_clicked(3);
  assert_eq!(titles(&window), ["Broken"]);
  assert_eq!(bridge.get_selected_tag(), -1);
}

#[test]
fn bindsongs_search_and_empty_states() {
  let (backend, window, _studio) = open();
  let bridge = window.global::<SongsBridge>();
  let none = json!({"query": "zz", "songSlugs": [], "presentationSlugs": [], "hits": []});
  backend.ok("searchLibrary", none);
  bridge.set_query("zz".into());
  bridge.invoke_search_edited("zz".into());
  assert_eq!(backend.calls_to("searchLibrary"), [json!(["zz", "song"])]);
  assert!(titles(&window).is_empty());
  assert_eq!(bridge.get_empty_title(), "No search results for \"zz\"");
  assert_eq!(bridge.get_empty_action(), "Clear Search");
  bridge.invoke_empty_clicked();
  assert_eq!(bridge.get_query(), "");
  assert_eq!(titles(&window).len(), 3);
}

#[test]
fn bindsongs_clicks_menu_and_delete_dialog() {
  let (backend, window, _studio) = open();
  let bridge = window.global::<SongsBridge>();
  let before = backend.call_names();
  bridge.invoke_add_clicked(2); // the corrupt song
  assert_eq!(backend.call_names(), before);
  bridge.invoke_row_clicked(0);
  assert_eq!(backend.calls_to("readSong"), [json!(["amazing-grace"])]);

  right_click(&window, "Zulu Grace");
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
      "Quick Edit Lyrics\u{2026}",
      "Edit Properties\u{2026}",
      "Collections",
      "Duplicate",
      "Convert to Presentation\u{2026}",
      "Reveal in File Manager",
      "Delete\u{2026}"
    ]
  );
  window.invoke_menu_action("delete".into());
  assert!(
    bridge
      .get_delete_text()
      .starts_with("Permanently delete \"Zulu Grace\"")
  );
  assert!(backend.calls_to("deleteSong").is_empty());
  bridge.invoke_delete_confirmed();
  assert_eq!(backend.calls_to("deleteSong"), [json!(["amazing-grace"])]);
  assert_eq!(bridge.get_delete_text(), "");
}
