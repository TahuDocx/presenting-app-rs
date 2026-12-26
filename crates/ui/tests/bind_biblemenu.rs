//! Bible verse menu on `ControlState`: React's items, present, add to service, copy.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::sync::Arc;

use i_slint_backend_testing::ElementHandle;
use presenting_core::settings::MachineSettings;
use presenting_ui::bind::Studio;
use presenting_ui::{BibleBridge, ControlWindow, UiMenuMark};
use serde_json::json;
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, LogicalSize, Model};
use support::FakeBackend;

/// KJV, books Genesis and John, chapter verses 1 to 3; the Bible tab stays chosen over redraws.
fn scripted() -> Arc<FakeBackend> {
  let be = Arc::new(FakeBackend::new());
  let translation = json!({"id": "kjv", "name": "kjv", "abbreviation": "KJV", "language": "en",
    "bookCount": 2});
  be.ok("listBibleTranslations", json!([translation]));
  let book = |id: u32, name: &str| json!({"id": id, "name": name, "shortName": name, "aliases": [], "chapterCount": 50});
  be.ok(
    "getBibleBooks",
    json!([book(1, "Genesis"), book(43, "John")]),
  );
  let verse = |number: u32| {
    json!({"bookId": 1, "bookName": "Genesis", "chapter": 1, "verse": number,
      "text": format!("text {number}")})
  };
  be.ok("getBibleChapter", json!([verse(1), verse(2), verse(3)]));
  let mut machine = serde_json::to_value(MachineSettings::default()).unwrap();
  machine["workspaceLayout"]["activeBottomTab"] = json!("bible");
  machine["workspaceLayout"]["bottomBinHeightPx"] = json!(320);
  be.ok("saveMachineSettings", machine);
  be
}

/// Right-click the verse row labelled `label` in the shown window.
fn right_click(window: &ControlWindow, label: &str) {
  let found = ElementHandle::find_by_accessible_label(window, label)
    .next()
    .expect(label);
  let (at, size) = (found.absolute_position(), found.size());
  let position = LogicalPosition::new(at.x + size.width / 2.0, at.y + size.height / 2.0);
  let button = PointerEventButton::Right;
  let window = window.window();
  window.dispatch_event(WindowEvent::PointerMoved { position });
  window.dispatch_event(WindowEvent::PointerPressed { position, button });
  window.dispatch_event(WindowEvent::PointerReleased { position, button });
}

#[test]
fn bind_biblemenu_lists_reacts_items_and_runs_them() {
  i_slint_backend_testing::init_no_event_loop();
  let window = ControlWindow::new().unwrap();
  window.window().set_size(LogicalSize::new(1440.0, 900.0));
  let backend = scripted();
  let studio = Studio::new(&window, backend.clone());
  window.global::<BibleBridge>().invoke_opened();
  window.set_active_bottom_tab(3);
  window.invoke_layout_changed();
  right_click(&window, "v. 2");
  assert_eq!(window.get_context_menu_kind(), "bible");
  let items = window.get_context_menu_items();
  let labels: Vec<String> = items.iter().map(|item| item.label.into()).collect();
  assert_eq!(
    labels,
    [
      "Present Verse(s)",
      "Add to Service",
      "Copy Reference & Text",
      "",
      "Verses per Slide"
    ]
  );
  let entry = items.row_data(4).unwrap();
  assert!(entry.has_submenu && !entry.disabled);
  let rows: Vec<(String, bool)> = entry
    .submenu
    .iter()
    .map(|row| (row.label.into(), row.mark == UiMenuMark::Dot))
    .collect();
  let row = |label: &str, chosen| (label.to_string(), chosen);
  assert_eq!(
    rows,
    [
      row("1 verse", true),
      row("2 verses", false),
      row("3 verses", false),
      row("4 verses", false),
      row("5 verses", false)
    ]
  );
  window.invoke_menu_action("copy-ref".into());
  let bridge = window.global::<BibleBridge>();
  assert_eq!(bridge.get_copy_text(), "Genesis 1:2 (KJV)\n2 text 2");
  assert_eq!(bridge.get_copy_count(), 1);
  let toast = studio.state().toasts.toasts[0].clone();
  assert_eq!(toast.title, "Copied scripture");
  assert_eq!(toast.detail.as_deref(), Some("Genesis 1:2 (KJV)"));
  window.invoke_menu_action("present-verses".into());
  assert_eq!(
    studio.state().output.output_state.content.lines,
    ["2 text 2"]
  );
  window.invoke_menu_action(entry.submenu.row_data(3).unwrap().id);
  assert_eq!(
    backend.calls_to("saveLibrarySettings"),
    [json!([{"versesPerSlide": 4}])]
  );
}

#[test]
fn bind_biblemenu_is_disabled_without_verses() {
  i_slint_backend_testing::init_no_event_loop();
  let window = ControlWindow::new().unwrap();
  let _studio = Studio::new(&window, Arc::new(FakeBackend::new()));
  window.global::<BibleBridge>().invoke_opened();
  window.invoke_context_menu_opening("bible".into(), -1);
  let items = window.get_context_menu_items();
  let first: Vec<bool> = items.iter().take(3).map(|item| item.disabled).collect();
  assert_eq!(first, [true, true, true]);
}
