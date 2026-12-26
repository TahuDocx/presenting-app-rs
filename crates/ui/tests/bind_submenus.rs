//! Submenus of the context menu and the menubar: opened and clicked with the pointer, then what
//! each row does.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::rc::Rc;
use std::sync::Arc;

use presenting_core::content::Song;
use presenting_core::displays::DisplayInfo;
use presenting_core::media::MediaItem;
use presenting_ui::bind::Studio;
use presenting_ui::{ControlWindow, UiMenuMark};
use serde_json::{from_value, json};
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, LogicalSize, Model};
use support::FakeBackend;

fn open() -> (Arc<FakeBackend>, ControlWindow, Rc<Studio>) {
  i_slint_backend_testing::init_no_event_loop();
  let backend = Arc::new(FakeBackend::new());
  let window = ControlWindow::new().unwrap();
  window.window().set_size(LogicalSize::new(1440.0, 900.0));
  let studio = Studio::new(&window, backend.clone());
  studio.dispatch(|_, _| {});
  (backend, window, studio)
}

fn click(window: &ControlWindow, x: f32, y: f32, button: PointerEventButton) {
  let position = LogicalPosition::new(x, y);
  let window = window.window();
  window.dispatch_event(WindowEvent::PointerMoved { position });
  window.dispatch_event(WindowEvent::PointerPressed { position, button });
  window.dispatch_event(WindowEvent::PointerReleased { position, button });
}

fn left(window: &ControlWindow, x: f32, y: f32) {
  click(window, x, y, PointerEventButton::Left);
}

/// Rows of the submenu of entry `id`: `label`, `*` in front when marked, `!` when disabled, and
/// `-` before a row with a separator above.
fn submenu(window: &ControlWindow, id: &str) -> Vec<String> {
  let items = window.get_context_menu_items();
  let item = items.iter().find(|item| item.id == id).expect(id);
  assert!(item.has_submenu);
  let mut lines = Vec::new();
  for row in item.submenu.iter() {
    if row.separator_above {
      lines.push("-".to_string());
    }
    let marked = matches!(row.mark, UiMenuMark::Check | UiMenuMark::Dot);
    let mark = if marked { "*" } else { "" };
    let off = if row.disabled { "!" } else { "" };
    lines.push(format!("{off}{mark}{}", row.label));
  }
  lines
}

/// Choose the submenu row `label` of entry `id`.
fn choose(window: &ControlWindow, id: &str, label: &str) {
  let items = window.get_context_menu_items();
  let item = items.iter().find(|item| item.id == id).expect(id);
  let row = item.submenu.iter().find(|row| row.label == label);
  window.invoke_menu_action(row.expect(label).id);
}

fn section_type(studio: &Studio) -> String {
  let state = studio.state();
  state.active_deck.as_ref().unwrap().sections[0]
    .section_type
    .clone()
}

fn media(id: &str, kind: &str, missing: bool) -> MediaItem {
  from_value(json!({
    "id": id, "name": format!("{id}.x"), "filePath": format!("C:/m/{id}.x"), "kind": kind,
    "collections": [], "sizeBytes": 1, "codecStatus": "native", "addedAt": "",
    "mediaUrl": format!("media:///{id}"), "isOutsideMediaFolder": false, "missingOnDisk": missing,
  }))
  .unwrap()
}

// The slide menu opened at (330, 190): rows start at y 195, "Section Type" is the third one.
const SECTION_TYPE: (f32, f32) = (400.0, 265.0);

#[test]
fn submenu_opens_beside_its_row_and_runs_the_row_clicked() {
  let (_backend, window, studio) = open();
  assert_eq!(section_type(&studio), "verse");
  click(&window, 330.0, 190.0, PointerEventButton::Right);
  left(&window, SECTION_TYPE.0, SECTION_TYPE.1);
  assert!(window.get_context_menu_open());
  // First row of the submenu is level with the row that opened it; the second is 28 px lower.
  left(&window, 620.0, SECTION_TYPE.1 + 5.0 + 28.0);
  assert!(!window.get_context_menu_open());
  let second = studio.state().section_types[1].id.clone();
  assert_ne!(second, "verse");
  assert_eq!(section_type(&studio), second);
}

#[test]
fn submenu_opens_on_hover_after_a_moment() {
  let (_backend, window, studio) = open();
  click(&window, 330.0, 190.0, PointerEventButton::Right);
  let position = LogicalPosition::new(SECTION_TYPE.0, SECTION_TYPE.1);
  window
    .window()
    .dispatch_event(WindowEvent::PointerMoved { position });
  i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(150));
  left(&window, 620.0, SECTION_TYPE.1 + 5.0 + 28.0);
  assert!(!window.get_context_menu_open());
  assert_ne!(section_type(&studio), "verse");
}

#[test]
fn clicks_on_a_separator_keep_the_menu_and_outside_close_it() {
  let (_backend, window, _studio) = open();
  click(&window, 330.0, 190.0, PointerEventButton::Right);
  left(&window, 400.0, 195.0 + 3.0 * 28.0 + 4.0);
  assert!(window.get_context_menu_open());
  left(&window, 900.0, 600.0);
  assert!(!window.get_context_menu_open());
}

#[test]
fn slide_background_submenu_lists_the_visual_media() {
  let (backend, window, studio) = open();
  studio.dispatch(|state, _| {
    state.active_song = Some(Song {
      slug: "grace".to_string(),
      ..Song::default()
    });
  });
  window.invoke_context_menu_opening("slide".into(), 0);
  assert_eq!(
    submenu(&window, "slide-set-bg"),
    ["!Import media in Media Bin first"]
  );
  studio.dispatch(|state, _| {
    state.media_items = vec![
      media("still", "image", false),
      media("song", "audio", false),
      media("gone", "image", true),
      media("loop", "video", false),
    ];
  });
  click(&window, 330.0, 190.0, PointerEventButton::Right);
  assert_eq!(submenu(&window, "slide-set-bg"), ["still.x", "loop.x"]);
  choose(&window, "slide-set-bg", "still.x");
  choose(&window, "slide-set-bg", "loop.x");
  assert_eq!(
    backend.calls_to("setSongSlideBackground"),
    [
      json!(["grace", "Verse 1#1", {"kind": "image", "src": "media:///still", "fit": "cover"}]),
      json!(["grace", "Verse 1#1", {"kind": "video", "src": "media:///loop", "fit": "cover",
        "muted": true, "loop": true}]),
    ]
  );
}

#[test]
fn window_menu_chooses_the_display_of_each_window() {
  let (backend, window, studio) = open();
  let display: DisplayInfo = from_value(json!({
    "id": "d2", "label": "Projector",
    "bounds": {"x": 0, "y": 0, "width": 1920, "height": 1080},
    "workArea": {"x": 0, "y": 0, "width": 1920, "height": 1080}, "isPrimary": false,
  }))
  .unwrap();
  studio.dispatch(move |state, _| {
    state.displays = vec![display];
    state.settings.machine.stage_monitor = Some("d2".to_string());
  });
  let items = window.get_menubar_menus().row_data(4).unwrap().items;
  let labels: Vec<String> = items.iter().map(|item| item.label.to_string()).collect();
  assert_eq!(
    labels,
    [
      "Toggle Output",
      "Output Display",
      "",
      "Toggle Stage",
      "Stage Display",
      "",
      "Toggle Confidence",
      "Confidence Display",
      "",
      "Wireless Phone Remote…"
    ]
  );
  let rows = |index: usize| -> Vec<(String, bool)> {
    let submenu = items.row_data(index).unwrap().submenu;
    let rows = submenu.iter();
    rows
      .map(|row| (row.label.to_string(), row.mark == UiMenuMark::Dot))
      .collect()
  };
  let named = |auto: bool| {
    vec![
      ("Automatic".to_string(), auto),
      ("Projector".to_string(), !auto),
    ]
  };
  assert_eq!(
    [rows(1), rows(4), rows(7)],
    [named(true), named(false), named(true)]
  );
  let id = |index: usize, row: usize| {
    let submenu = items.row_data(index).unwrap().submenu;
    submenu.row_data(row).unwrap().id
  };
  window.invoke_menubar_command(id(1, 1));
  window.invoke_menubar_command(id(4, 0));
  window.invoke_menubar_command(id(7, 1));
  assert_eq!(backend.calls_to("setOutputDisplay"), [json!(["d2"])]);
  assert_eq!(backend.calls_to("setStageDisplay"), [json!([null])]);
  assert_eq!(backend.calls_to("setConfidenceDisplay"), [json!(["d2"])]);
}

#[test]
fn window_menu_submenu_works_with_the_pointer() {
  let (backend, window, _studio) = open();
  left(&window, 290.0, 18.0); // "Window"
  // Menu top is y 35: "Output Display" is the second row, its submenu starts level with it.
  left(&window, 320.0, 35.0 + 5.0 + 28.0 + 14.0);
  assert!(backend.calls_to("setOutputDisplay").is_empty());
  left(&window, 560.0, 35.0 + 5.0 + 28.0 + 5.0 + 14.0);
  assert_eq!(backend.calls_to("setOutputDisplay"), [json!([null])]);
}
