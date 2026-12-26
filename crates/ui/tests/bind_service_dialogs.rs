//! Service Plan dialogs: new plan, rename, operator notes; the empty texts, and moving a row by key.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use i_slint_backend_testing::ElementHandle;
use presenting_ui::bind::Studio;
use presenting_ui::{ControlWindow, NameDialog, NoteDialog, ServiceBridge};
use serde_json::{Value, json};
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, LogicalSize, Model, SharedString};
use support::FakeBackend;

fn plan(items: Value) -> Value {
  json!({"schemaVersion": 1, "id": "p1", "name": "Sunday", "createdAt": "", "updatedAt": "",
    "items": items})
}

fn settle() {
  i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(20));
}

/// A window with the plan `items` open, or without a plan.
fn open(items: Option<Value>) -> (Arc<FakeBackend>, ControlWindow, Rc<Studio>) {
  i_slint_backend_testing::init_no_event_loop();
  let backend = Arc::new(FakeBackend::new());
  let window = ControlWindow::new().unwrap();
  window.window().set_size(LogicalSize::new(1440.0, 900.0));
  let studio = Studio::new(&window, backend.clone());
  if let Some(items) = items {
    backend.ok("readPlaylist", plan(items));
    studio.dispatch(|state, be| state.open_playlist(be, "p1"));
  }
  let events = window.window();
  events.dispatch_event(WindowEvent::WindowActiveChanged(true));
  settle();
  (backend, window, studio)
}

fn two_rows() -> Value {
  json!([
    {"id": "a", "kind": "song", "title": "Grace", "subtitle": "Key: G", "songSlug": "grace"},
    {"id": "b", "kind": "note", "title": "Cue", "note": "Lights\ndown"}
  ])
}

fn tap(window: &ControlWindow, key: impl Into<SharedString>) {
  let text = key.into();
  let window = window.window();
  window.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
  window.dispatch_event(WindowEvent::KeyReleased { text });
  settle();
}

/// Title and note of every row.
fn rows(window: &ControlWindow) -> Vec<String> {
  let rows = window.get_service_items();
  let text = rows.iter().map(|row| format!("{}|{}", row.title, row.note));
  text.collect()
}

fn click(window: &ControlWindow, x: f32, y: f32, button: PointerEventButton) {
  let position = LogicalPosition::new(x, y);
  let events = window.window();
  events.dispatch_event(WindowEvent::PointerMoved { position });
  events.dispatch_event(WindowEvent::PointerPressed { position, button });
  events.dispatch_event(WindowEvent::PointerReleased { position, button });
  settle();
}

/// Right-click a row of the plan and choose the second entry, "Edit Note…".
fn choose_edit_note(window: &ControlWindow, row: u8) {
  let y = 122.0 + 48.0 * f32::from(row);
  click(window, 120.0, y, PointerEventButton::Right);
  let (x, y) = (window.get_context_menu_x(), window.get_context_menu_y());
  click(window, x + 40.0, y + 47.0, PointerEventButton::Left);
}

#[test]
fn a_new_plan_gets_its_name_in_a_dialog() {
  let (backend, window, studio) = open(None);
  let bridge = window.global::<ServiceBridge>();
  let dialog = window.global::<NameDialog>();
  bridge.invoke_new_playlist_clicked();
  settle();
  assert!(dialog.get_open());
  assert_eq!(dialog.get_title(), "New Service Plan");
  assert_eq!(dialog.get_text(), "Sunday Morning Service");
  assert_eq!(dialog.get_confirm_label(), "Create Service");
  dialog.invoke_confirmed("   ".into());
  assert!(dialog.get_open(), "a blank name does nothing");
  backend.ok("createPlaylist", plan(json!([])));
  dialog.invoke_confirmed(" Easter ".into());
  assert_eq!(backend.calls_to("createPlaylist"), [json!(["Easter", []])]);
  assert!(!dialog.get_open());
  assert!(studio.state().active_playlist.is_some());

  settle(); // the closed dialog gives the keyboard back
  bridge.invoke_new_playlist_clicked();
  settle();
  tap(&window, "X");
  assert_eq!(dialog.get_text(), "X", "typing replaces the suggested name");
  dialog.invoke_cancelled();
  assert_eq!(backend.calls_to("createPlaylist").len(), 1);
}

#[test]
fn a_rename_can_be_undone() {
  let (_backend, window, studio) = open(Some(two_rows()));
  let dialog = window.global::<NameDialog>();
  let name = || {
    studio
      .state()
      .active_playlist
      .as_ref()
      .unwrap()
      .name
      .clone()
  };
  window
    .global::<ServiceBridge>()
    .invoke_rename_playlist_clicked();
  assert_eq!(dialog.get_title(), "Rename Service Plan");
  assert_eq!(dialog.get_text(), "Sunday");
  dialog.invoke_confirmed("Easter".into());
  assert_eq!(name(), "Easter");
  studio.dispatch(|state, be| {
    state.undo(be);
  });
  assert_eq!(name(), "Sunday");
}

#[test]
fn an_operator_note_is_added_once() {
  let (_backend, window, studio) = open(Some(two_rows()));
  let dialog = window.global::<NoteDialog>();
  window.global::<ServiceBridge>().invoke_add_note_clicked();
  settle();
  assert!(dialog.get_open());
  assert_eq!(dialog.get_title(), "Add Operator Note");
  assert!(dialog.get_has_line());
  dialog.invoke_confirmed();
  assert!(dialog.get_open(), "both fields are empty");
  assert_eq!(rows(&window).len(), 2);

  // The title has the focus; Enter adds the note.
  for letter in "Offering".chars() {
    tap(&window, letter);
  }
  dialog.set_area("  Ushers ready ".into());
  tap(&window, Key::Return);
  assert!(!dialog.get_open());
  assert_eq!(
    rows(&window),
    ["Grace|", "Cue|Lights down", "Offering|Ushers ready"]
  );

  // Only a cue: React calls the row "Service Note". The fields are empty again.
  window.global::<ServiceBridge>().invoke_add_note_clicked();
  assert_eq!(
    (dialog.get_line(), dialog.get_area()),
    ("".into(), "".into())
  );
  dialog.set_area("Mute".into());
  dialog.invoke_confirmed();
  assert_eq!(rows(&window)[3], "Service Note|Mute");
  studio.dispatch(|state, be| {
    state.undo(be);
  });
  assert_eq!(rows(&window).len(), 3);
}

#[test]
fn a_note_is_edited_and_removed() {
  let (_backend, window, _studio) = open(Some(two_rows()));
  let dialog = window.global::<NoteDialog>();
  choose_edit_note(&window, 1);
  assert!(dialog.get_open());
  assert_eq!(dialog.get_title(), "Edit Note: Cue");
  assert!(!dialog.get_has_line());
  assert_eq!(dialog.get_area(), "Lights\ndown", "with its line break");
  dialog.set_area("Lights up".into());
  dialog.invoke_confirmed();
  assert_eq!(rows(&window), ["Grace|", "Cue|Lights up"]);

  choose_edit_note(&window, 0);
  assert_eq!(dialog.get_area(), "", "a song without a note");
  dialog.set_area("Acoustic".into());
  dialog.invoke_confirmed();
  assert_eq!(rows(&window)[0], "Grace|Acoustic");
  choose_edit_note(&window, 0);
  dialog.set_area(" ".into());
  dialog.invoke_confirmed();
  assert_eq!(rows(&window)[0], "Grace|", "an empty note is removed");
  assert!(!dialog.get_open());

  choose_edit_note(&window, 1);
  dialog.set_area("not saved".into());
  tap(&window, Key::Escape);
  assert!(!dialog.get_open());
  assert_eq!(rows(&window)[1], "Cue|Lights up");
}

#[test]
fn an_empty_panel_says_what_to_do() {
  let (_backend, window, studio) = open(None);
  let bridge = window.global::<ServiceBridge>();
  assert_eq!(bridge.get_empty_title(), "No service plan selected");
  assert_eq!(bridge.get_empty_action(), "+ New Service Plan");
  let (_backend, window, _studio) = {
    drop((window, studio));
    open_again(json!([]))
  };
  let bridge = window.global::<ServiceBridge>();
  assert_eq!(bridge.get_empty_title(), "Sunday is empty");
  assert_eq!(
    bridge.get_empty_text(),
    "Right-click any Song, Bible verse, or Media card to Add to Service."
  );
  assert_eq!(bridge.get_empty_action(), "");
}

/// Like `open`, for a second window in one test.
fn open_again(items: Value) -> (Arc<FakeBackend>, ControlWindow, Rc<Studio>) {
  let backend = Arc::new(FakeBackend::new());
  let window = ControlWindow::new().unwrap();
  let studio = Studio::new(&window, backend.clone());
  backend.ok("readPlaylist", plan(items));
  studio.dispatch(|state, be| state.open_playlist(be, "p1"));
  (backend, window, studio)
}

#[test]
fn alt_and_an_arrow_move_the_row() {
  let (_backend, window, studio) = open(Some(json!([
    {"id": "a", "kind": "note", "title": "A"},
    {"id": "b", "kind": "note", "title": "B"},
    {"id": "c", "kind": "note", "title": "C"}
  ])));
  let is_on_a_row = || {
    let ring = ElementHandle::find_by_element_type_name(&window, "FocusRing").next();
    let at = ring.map(|ring| (ring.absolute_position().x, ring.absolute_position().y));
    at.is_some_and(|(x, y)| x < 20.0 && (90.0..600.0).contains(&y))
  };
  for _ in 0..40 {
    tap(&window, Key::Tab);
    if is_on_a_row() {
      break;
    }
  }
  assert!(is_on_a_row());
  let alt = |key: Key| {
    let alt: SharedString = Key::Alt.into();
    let events = window.window();
    events.dispatch_event(WindowEvent::KeyPressed { text: alt.clone() });
    tap(&window, key);
    events.dispatch_event(WindowEvent::KeyReleased { text: alt });
  };
  let titles = || {
    let rows = window.get_service_items();
    rows
      .iter()
      .map(|row| row.title.to_string())
      .collect::<String>()
  };
  alt(Key::DownArrow);
  assert_eq!(titles(), "BAC");
  alt(Key::DownArrow);
  assert_eq!(titles(), "BCA", "the focus goes with the row");
  alt(Key::DownArrow);
  assert_eq!(titles(), "BCA", "the last row stays");
  alt(Key::UpArrow);
  assert_eq!(titles(), "BAC");
  studio.dispatch(|state, be| {
    state.undo(be);
  });
  assert_eq!(titles(), "BCA");
}
