//! Messages tab on `ControlState`: rows, fields, typed text, read-only library and row menu (M14).
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use i_slint_backend_testing::{ElementHandle, mock_elapsed_time};
use presenting_core::messages::{MESSAGE_TITLE_MAX_LENGTH, SavedMessage};
use presenting_core::settings::MachineSettings;
use presenting_core::types::{TickerMode, TickerPosition};
use presenting_ui::bind::Studio;
use presenting_ui::state::output::ClearLayerTarget;
use presenting_ui::{ControlWindow, InspectorBridge, MessagesBridge};
use serde_json::json;
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, LogicalSize, Model};
use support::FakeBackend;

fn message(id: &str, text: &str) -> SavedMessage {
  SavedMessage {
    text: text.to_string(),
    ..SavedMessage::new(id)
  }
}

/// The window on the Messages tab with "Welcome" and "Coffee".
fn open() -> (ControlWindow, Rc<Studio>, Arc<FakeBackend>) {
  i_slint_backend_testing::init_no_event_loop();
  let window = ControlWindow::new().unwrap();
  window.window().set_size(LogicalSize::new(1440.0, 900.0));
  let be = Arc::new(FakeBackend::new());
  let mut machine = MachineSettings::default();
  machine.workspace_layout.active_bottom_tab = "messages".to_string();
  be.ok(
    "saveMachineSettings",
    serde_json::to_value(&machine).unwrap(),
  );
  let list = [message("msg-1", "Welcome"), message("msg-2", "Coffee")];
  be.ok("listMessages", json!(list));
  let studio = Studio::new(&window, be.clone());
  studio.dispatch(move |state, be| {
    state.settings.machine = machine;
    state.load_messages(be);
  });
  window
    .window()
    .dispatch_event(WindowEvent::WindowActiveChanged(true));
  settle();
  (window, studio, be)
}

fn settle() {
  mock_elapsed_time(Duration::from_millis(50));
}

/// The fake answers the next saves, one after the other, with these changes made to the list.
/// Call it once per test: the fake repeats its last answer until a later one is queued.
fn answers(studio: &Studio, be: &FakeBackend, changes: &[fn(&mut Vec<SavedMessage>)]) {
  let mut list = studio.state().messages.clone();
  for change in changes {
    change(&mut list);
    be.ok("saveMessages", json!(list));
  }
}

fn rows(window: &ControlWindow) -> Vec<(String, String, bool, bool)> {
  let rows = window.global::<MessagesBridge>().get_rows();
  let row = |row: presenting_ui::MessageRowData| {
    (
      row.text.to_string(),
      row.place.to_string(),
      row.is_live,
      row.is_selected,
    )
  };
  rows.iter().map(row).collect()
}

fn click(window: &ControlWindow, label: &str, button: PointerEventButton) {
  let found = ElementHandle::find_by_accessible_label(window, label)
    .next()
    .expect(label);
  let (at, size) = (found.absolute_position(), found.size());
  let position = LogicalPosition::new(at.x + size.width / 2.0, at.y + size.height / 2.0);
  let events = window.window();
  events.dispatch_event(WindowEvent::PointerMoved { position });
  events.dispatch_event(WindowEvent::PointerPressed { position, button });
  events.dispatch_event(WindowEvent::PointerReleased { position, button });
  settle();
}

fn type_text(window: &ControlWindow, text: &str) {
  for letter in text.chars() {
    let text = slint::SharedString::from(letter);
    let events = window.window();
    events.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
    events.dispatch_event(WindowEvent::KeyReleased { text });
  }
  settle();
}

#[test]
fn bind_messages_rows_and_fields_show_the_state() {
  let (window, studio, _be) = open();
  assert_eq!(window.get_active_bottom_tab(), 7);
  assert_eq!(
    rows(&window),
    [
      ("Welcome".into(), "Bottom · Scroll".into(), false, true),
      ("Coffee".into(), "Bottom · Scroll".into(), false, false),
    ]
  );
  let bridge = window.global::<MessagesBridge>();
  assert_eq!(bridge.get_text_draft(), "Welcome");
  assert_eq!((bridge.get_place_index(), bridge.get_mode_index()), (0, 0));
  assert!(!bridge.get_live());
  assert_eq!(bridge.get_speed_index(), 1);
  studio.dispatch(|state, _| {
    state.messages[1].position = TickerPosition::Top;
    state.messages[1].mode = TickerMode::Static;
    state.messages[1].speed_px_per_sec = 290.0;
  });
  bridge.invoke_row_clicked(1);
  assert_eq!(rows(&window)[1].1, "Top · Static");
  assert_eq!(bridge.get_text_draft(), "Coffee");
  assert_eq!((bridge.get_place_index(), bridge.get_mode_index()), (1, 1));
  assert_eq!(bridge.get_speed_index(), 2, "the nearest speed");
}

#[test]
fn bind_messages_show_and_clear_agree_everywhere() {
  let (window, studio, _be) = open();
  let bridge = window.global::<MessagesBridge>();
  let inspector = window.global::<InspectorBridge>();
  let lit = || {
    let live = rows(&window).iter().map(|row| row.2).collect::<Vec<_>>();
    (
      live,
      bridge.get_live(),
      window.get_layer_message(),
      inspector.get_ticker_live(),
    )
  };
  bridge.invoke_show_clicked();
  assert_eq!(lit(), (vec![true, false], true, true, true));
  bridge.invoke_row_show_clicked(1);
  assert_eq!(lit(), (vec![false, true], false, true, true));
  assert!(rows(&window)[0].3, "the selection stays");
  studio.dispatch(|state, be| state.output.clear_layer(be, ClearLayerTarget::Message));
  assert_eq!(lit(), (vec![false, false], false, false, false));
  bridge.invoke_show_clicked();
  assert_eq!(lit(), (vec![true, false], true, true, true));
  bridge.invoke_show_clicked();
  assert_eq!(lit(), (vec![false, false], false, false, false));
}

#[test]
fn bind_messages_typed_text_counts_on_enter_and_with_the_next_click() {
  let (window, studio, be) = open();
  let bridge = window.global::<MessagesBridge>();
  bridge.set_text_draft("  Hello  ".into());
  answers(
    &studio,
    &be,
    &[
      |list| list[0].text = "Hello".to_string(),
      |list| list[0].text = "Good morning".to_string(),
    ],
  );
  bridge.invoke_text_accepted();
  assert_eq!(studio.state().messages[0].text, "Hello");
  assert_eq!(bridge.get_text_draft(), "Hello", "as it was saved");

  bridge.set_text_draft("Good morning".into());
  bridge.invoke_show_clicked();
  let shown = studio.state().output.output_state.message.clone();
  assert_eq!(shown.unwrap().text, "Good morning");
  let saves = be.calls_to("saveMessages").len();
  bridge.invoke_show_clicked();
  assert_eq!(be.calls_to("saveMessages").len(), saves, "nothing new");
}

#[test]
fn bind_messages_title_names_the_row_and_never_reaches_the_output() {
  let (window, studio, be) = open();
  let bridge = window.global::<MessagesBridge>();
  answers(
    &studio,
    &be,
    &[|list| {
      list[0].title = "Before the service".to_string();
      list[0].text = "Good morning".to_string();
    }],
  );
  bridge.set_title_draft(" Before the service ".into());
  bridge.set_text_draft("Good morning".into());
  bridge.invoke_show_clicked();
  assert_eq!(be.calls_to("saveMessages").len(), 1, "both at once");
  let row = bridge.get_rows().row_data(0).unwrap();
  assert_eq!(
    (row.title.as_str(), row.text.as_str()),
    ("Before the service", "Good morning")
  );
  assert_eq!(bridge.get_title_draft(), "Before the service");
  let output = json!(studio.state().output.output_state).to_string();
  assert!(output.contains("Good morning") && !output.contains("Before the service"));
  settle();
  let is_seen = |label| ElementHandle::find_by_accessible_label(&window, label).count() > 0;
  assert!(is_seen("Before the service") && is_seen("Good morning"));
  bridge.invoke_row_clicked(1);
  assert_eq!(bridge.get_title_draft(), "", "the second one has no title");
}

#[test]
fn bind_messages_refused_text_goes_back_to_the_saved_one() {
  let (window, studio, be) = open();
  let bridge = window.global::<MessagesBridge>();
  be.fail("saveMessages", "IO_ERROR", "The disk is full.");
  bridge.set_text_draft("Changed".into());
  bridge.invoke_text_accepted();
  assert_eq!(bridge.get_text_draft(), "Welcome");
  assert_eq!(studio.state().messages[0].text, "Welcome");
}

#[test]
fn bind_messages_place_can_be_chosen_before_the_text_is_written() {
  let (window, studio, be) = open();
  answers(
    &studio,
    &be,
    &[
      |list| list.push(SavedMessage::new("msg-3")),
      |list| list[2].position = TickerPosition::Top,
      |list| list[2].text = "Welcome back".to_string(),
    ],
  );
  let bridge = window.global::<MessagesBridge>();
  bridge.invoke_new_clicked();
  bridge.invoke_place_chosen(1);
  assert_eq!(bridge.get_place_index(), 1);
  bridge.invoke_show_clicked();
  assert!(!bridge.get_live(), "there is nothing to show yet");
  assert!(studio.state().toasts.toasts.is_empty(), "and no error");
  settle();
  let named = ElementHandle::find_by_accessible_label(&window, "New message");
  assert_eq!(named.count(), 1, "the row has a name all the same");
  bridge.set_text_draft("Welcome back".into());
  bridge.invoke_show_clicked();
  assert!(bridge.get_live());
}

#[test]
fn bind_messages_save_button_saves_and_tells_when_there_is_something_to_save() {
  let (window, studio, be) = open();
  let bridge = window.global::<MessagesBridge>();
  answers(&studio, &be, &[|list| list[0].text = "Hello".to_string()]);
  let is_open = || bridge.get_text_draft() != bridge.get_saved_text();
  assert!(!is_open());
  click(&window, "Save", PointerEventButton::Left);
  assert!(be.calls_to("saveMessages").is_empty(), "nothing to save");
  bridge.set_text_draft("Hello".into());
  settle();
  assert!(is_open());
  click(&window, "Save", PointerEventButton::Left);
  assert_eq!(studio.state().messages[0].text, "Hello");
  assert!(!is_open());
}

/// Choose the option `steps` rows below the current one in the list that shows `label`.
fn choose_below(window: &ControlWindow, label: &str, steps: usize) {
  click(window, label, PointerEventButton::Left);
  let keys = std::iter::repeat_n(Key::DownArrow, steps).chain([Key::Return]);
  for text in keys.map(slint::SharedString::from) {
    let events = window.window();
    events.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
    events.dispatch_event(WindowEvent::KeyReleased { text });
    settle();
  }
}

fn shown(window: &ControlWindow, label: &str) -> usize {
  ElementHandle::find_by_accessible_label(window, label).count()
}

#[test]
fn bind_messages_choices_stand_in_one_named_row() {
  let (window, _studio, _be) = open();
  let middle = |label: &str| {
    let found = ElementHandle::find_by_accessible_label(&window, label)
      .next()
      .expect(label);
    let (at, size) = (found.absolute_position(), found.size());
    (at.x, at.y + size.height / 2.0)
  };
  let row = ["Position", "Bottom", "Motion", "Scroll", "Speed", "Normal"].map(middle);
  for pair in row.windows(2) {
    assert!(pair[0].0 < pair[1].0, "from left to right: {row:?}");
    assert!((pair[0].1 - pair[1].1).abs() < 1.0, "one row: {row:?}");
  }
  for hidden in ["Top", "Static", "Slow", "Fast"] {
    assert_eq!(shown(&window, hidden), 0, "{hidden} waits in its list");
  }
}

#[test]
fn bind_messages_lists_change_the_message_and_follow_the_selected_one() {
  let (window, studio, be) = open();
  answers(
    &studio,
    &be,
    &[
      |list| list[0].position = TickerPosition::Top,
      |list| list[0].speed_px_per_sec = 300.0,
      |list| list[0].mode = TickerMode::Static,
    ],
  );
  choose_below(&window, "Bottom", 1);
  choose_below(&window, "Normal", 1);
  choose_below(&window, "Scroll", 1);
  let sent = be.calls_to("saveMessages");
  assert_eq!(sent.len(), 3);
  assert_eq!(sent[0][0][0]["position"], "top");
  assert_eq!(sent[1][0][0]["speedPxPerSec"], 300.0);
  assert_eq!(sent[2][0][0]["mode"], "static");
  assert_eq!(studio.state().messages[0].mode, TickerMode::Static);

  choose_below(&window, "Fast", 0);
  let count = be.calls_to("saveMessages").len();
  assert_eq!(count, 3, "a message that stands still has no speed");

  window.global::<MessagesBridge>().invoke_row_clicked(1);
  settle();
  for label in ["Bottom", "Normal", "Scroll"] {
    assert_eq!(shown(&window, label), 1, "the other message has {label}");
  }
}

#[test]
fn bind_messages_lists_open_above_their_field() {
  let (window, studio, be) = open();
  answers(&studio, &be, &[|list| list[0].speed_px_per_sec = 100.0]);
  let field = ElementHandle::find_by_element_type_name(&window, "ChoiceList")
    .last()
    .expect("the speed");
  let (at, size) = (field.absolute_position(), field.size());
  click(&window, "Normal", PointerEventButton::Left);
  // The second click of a double click hits the field, not an option.
  click(&window, "Normal", PointerEventButton::Left);
  assert!(be.calls_to("saveMessages").is_empty());

  click(&window, "Normal", PointerEventButton::Left);
  // "Slow": the first of three rows, in a list of 88 px that ends 4 px above the field.
  let position = LogicalPosition::new(at.x + size.width / 2.0, at.y - 4.0 - 88.0 + 17.0);
  let button = PointerEventButton::Left;
  let events = window.window();
  events.dispatch_event(WindowEvent::PointerMoved { position });
  events.dispatch_event(WindowEvent::PointerPressed { position, button });
  events.dispatch_event(WindowEvent::PointerReleased { position, button });
  settle();
  assert_eq!(studio.state().messages[0].speed_px_per_sec, 100.0);
}

#[test]
fn bind_messages_refused_choice_goes_back_in_its_list() {
  let (window, studio, be) = open();
  be.fail("saveMessages", "IO_ERROR", "The disk is full.");
  choose_below(&window, "Scroll", 1);
  assert_eq!(be.calls_to("saveMessages").len(), 1);
  assert_eq!(studio.state().messages[0].mode, TickerMode::Scroll);
  assert_eq!(shown(&window, "Scroll"), 1);
  assert_eq!(shown(&window, "Static"), 0);
}

#[test]
fn bind_messages_read_only_library_opens_no_list() {
  let (window, studio, be) = open();
  studio.dispatch(|state, _| state.library_lock.read_only = true);
  settle();
  for label in ["Bottom", "Scroll", "Normal"] {
    choose_below(&window, label, 1);
    assert_eq!(shown(&window, label), 1, "{label} stays");
  }
  assert!(be.calls_to("saveMessages").is_empty());
}

#[test]
fn bind_messages_new_one_is_ready_to_be_typed_over() {
  let (window, studio, be) = open();
  answers(
    &studio,
    &be,
    &[
      |list| list.push(SavedMessage::new("msg-3")),
      |list| list[2].title = "Doors".to_string(),
    ],
  );
  click(&window, "+ New Message", PointerEventButton::Left);
  assert_eq!(rows(&window).len(), 3);
  let bridge = window.global::<MessagesBridge>();
  assert_eq!(bridge.get_text_draft(), "", "nothing to delete first");
  type_text(&window, "Doors");
  assert_eq!(bridge.get_title_draft(), "Doors", "the title comes first");
  type_text(&window, "\n"); // Enter
  assert_eq!(studio.state().messages[2].title, "Doors");
  type_text(&window, "Hi");
  assert_eq!(bridge.get_text_draft(), "Hi", "then the text");
}

#[test]
fn bind_messages_title_stops_at_its_limit_while_typing() {
  let (window, _studio, be) = open();
  let bridge = window.global::<MessagesBridge>();
  bridge.set_title_wanted(true);
  settle(); // starts the timer that gives the focus
  settle();
  type_text(&window, &"ab cd ".repeat(10));
  let title = bridge.get_title_draft().to_string();
  assert_eq!(title, "ab cd ".repeat(10)[..MESSAGE_TITLE_MAX_LENGTH]);
  assert!(be.calls_to("saveMessages").is_empty());
}

#[test]
fn bind_messages_read_only_library_shows_but_does_not_change() {
  let (window, studio, be) = open();
  studio.dispatch(|state, _| state.library_lock.read_only = true);
  let bridge = window.global::<MessagesBridge>();
  assert!(bridge.get_read_only());
  bridge.invoke_new_clicked();
  bridge.invoke_place_chosen(1);
  bridge.invoke_mode_chosen(1);
  bridge.invoke_speed_chosen(0);
  bridge.set_text_draft("Changed".into());
  bridge.invoke_text_accepted();
  assert!(be.calls_to("saveMessages").is_empty());
  assert!(studio.state().pending_confirm.is_none());
  assert_eq!(bridge.get_text_draft(), "Welcome");
  bridge.invoke_show_clicked();
  assert!(bridge.get_live());
}

#[test]
fn bind_messages_row_menu_shows_hides_and_deletes() {
  let (window, studio, _be) = open();
  let labels = || {
    let items = window.get_context_menu_items();
    items
      .iter()
      .map(|item| item.label.to_string())
      .collect::<Vec<_>>()
  };
  click(&window, "Coffee", PointerEventButton::Right);
  assert_eq!(window.get_context_menu_kind(), "message");
  assert_eq!(labels(), ["Show on Output", "", "Delete…"]);
  window.invoke_menu_action("toggle-output".into());
  assert!(studio.state().is_message_on_output("msg-2"));
  window.window().dispatch_event(WindowEvent::KeyPressed {
    text: slint::platform::Key::Escape.into(),
  });
  click(&window, "Coffee", PointerEventButton::Right);
  assert_eq!(labels()[0], "Hide on Output");
  window.invoke_menu_action("delete".into());
  assert!(studio.state().pending_confirm.is_some());
}
