//! Saved messages on `ControlState`: load, edit, show, hide, clear, delete, and the phone's switch (M14).
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use presenting_core::library_change::{LibraryChange, LibraryChangeKind};
use presenting_core::messages::SavedMessage;
use presenting_core::remote_model::RemoteCommand;
use presenting_core::types::{TickerPosition, TickerState};
use presenting_ui::state::control::ControlState;
use presenting_ui::state::output::ClearLayerTarget;
use presenting_ui::state::toasts::ToastTone;
use serde_json::json;
use support::FakeBackend;

fn message(id: &str, text: &str) -> SavedMessage {
  SavedMessage {
    text: text.to_string(),
    ..SavedMessage::new(id)
  }
}

/// A state with the messages `msg-1` "Welcome" and `msg-2` "Coffee", as read from the library.
fn loaded() -> ControlState {
  let be = FakeBackend::new();
  let list = [message("msg-1", "Welcome"), message("msg-2", "Coffee")];
  be.ok("listMessages", json!(list));
  let mut ctl = ControlState::new();
  ctl.load_messages(&be);
  assert_eq!(ctl.messages, list);
  ctl
}

/// Text of the message that the output shows.
fn seen(ctl: &ControlState) -> Option<&str> {
  let output = &ctl.output.output_state;
  let message = output.message.as_ref().filter(|message| message.visible);
  message
    .filter(|_| !output.cleared.message)
    .map(|message| message.text.as_str())
}

/// The fake answers the next save with `list`.
fn saving(list: &[SavedMessage]) -> FakeBackend {
  let be = FakeBackend::new();
  be.ok("saveMessages", json!(list));
  be
}

#[test]
fn control_messages_first_one_is_selected_and_the_choice_stays() {
  let mut ctl = loaded();
  assert_eq!(ctl.selected_message().unwrap().id, "msg-1");
  ctl.select_message("msg-2");
  let be = FakeBackend::new();
  be.ok("listMessages", json!([message("msg-2", "Tea")]));
  ctl.load_messages(&be);
  assert_eq!(ctl.selected_message().unwrap().text, "Tea");
  let be = FakeBackend::new();
  be.ok("listMessages", json!([]));
  ctl.load_messages(&be);
  assert_eq!(ctl.selected_message(), None);
}

#[test]
fn control_messages_show_replace_and_hide() {
  let be = FakeBackend::new();
  let mut ctl = loaded();
  ctl.toggle_message(&be, "msg-1");
  assert_eq!(seen(&ctl), Some("Welcome"));
  assert!(ctl.is_message_on_output("msg-1") && !ctl.is_message_on_output("msg-2"));
  ctl.toggle_message(&be, "msg-2");
  assert_eq!(seen(&ctl), Some("Coffee"));
  assert!(!ctl.is_message_on_output("msg-1") && ctl.is_message_on_output("msg-2"));
  ctl.toggle_message(&be, "msg-2");
  assert_eq!(seen(&ctl), None);
  assert!(!ctl.is_message_on_output("msg-2"));
  ctl.toggle_message(&be, "nothing");
  assert_eq!(seen(&ctl), None);
  assert!(be.calls_to("saveMessages").is_empty());
}

#[test]
fn control_messages_come_back_after_a_clear_and_leave_the_rest_cleared() {
  let be = FakeBackend::new();
  let mut ctl = loaded();
  ctl.toggle_message(&be, "msg-1");
  ctl.output.clear_layer(&be, ClearLayerTarget::All);
  assert!(!ctl.is_message_on_output("msg-1"));
  let rev = ctl.output.output_state.rev;
  ctl.toggle_message(&be, "msg-1");
  assert_eq!(seen(&ctl), Some("Welcome"));
  let output = &ctl.output.output_state;
  assert_eq!(output.rev, rev + 1, "one new picture");
  assert!(output.cleared.content && output.cleared.overlay);
}

#[test]
fn control_messages_add_makes_a_new_one_and_selects_it() {
  let mut ctl = loaded();
  let list = [
    message("msg-1", "Welcome"),
    message("msg-2", "Coffee"),
    SavedMessage::new("msg-3"),
  ];
  let be = saving(&list);
  assert!(ctl.add_message(&be));
  assert_eq!(be.calls_to("saveMessages"), [json!([list])]);
  assert_eq!(ctl.messages, list);
  assert_eq!(ctl.selected_message().unwrap().id, "msg-3");
  assert_eq!(seen(&ctl), None);
}

#[test]
fn control_messages_change_reaches_the_output_only_when_it_shows() {
  let mut ctl = loaded();
  let be = FakeBackend::new();
  ctl.toggle_message(&be, "msg-1");
  let mut list = ctl.messages.clone();
  list[1].text = "Tea".to_string();
  let be = saving(&list);
  assert!(ctl.update_message(&be, "msg-2", |m| m.text = "Tea".to_string()));
  assert_eq!(seen(&ctl), Some("Welcome"));

  list[0].position = TickerPosition::Top;
  let be = saving(&list);
  assert!(ctl.update_message(&be, "msg-1", |m| m.position = TickerPosition::Top));
  let shown = ctl.output.output_state.message.clone().unwrap();
  assert_eq!(shown.position, TickerPosition::Top);
  assert!(shown.visible);

  // A hidden one changes too, for the phone, but stays hidden.
  ctl.toggle_message(&be, "msg-1");
  list[0].text = "Hello".to_string();
  let be = saving(&list);
  assert!(ctl.update_message(&be, "msg-1", |m| m.text = "Hello".to_string()));
  let hidden = ctl.output.output_state.message.clone().unwrap();
  assert_eq!((hidden.text.as_str(), hidden.visible), ("Hello", false));

  let be = FakeBackend::new();
  assert!(ctl.update_message(&be, "msg-1", |_| {}), "nothing changed");
  assert!(be.calls().is_empty(), "so nothing is saved or sent");
}

#[test]
fn control_messages_title_stays_in_control() {
  let mut ctl = loaded();
  ctl.toggle_message(&FakeBackend::new(), "msg-1");
  let before = ctl.output.output_state.clone();
  let mut list = ctl.messages.clone();
  list[0].title = "Doors open".to_string();
  let be = saving(&list);
  assert!(ctl.update_message(&be, "msg-1", |m| m.title = "Doors open".to_string()));
  assert_eq!(ctl.messages[0].title, "Doors open");
  assert_eq!(
    ctl.output.output_state, before,
    "nothing new for the output"
  );
  assert!(!json!(before).to_string().contains("Doors open"));
  ctl.request_message_delete(&be, "msg-1");
  let question = ctl.pending_confirm.clone().unwrap().description;
  assert!(question.contains("Doors open"), "{question}");
}

#[test]
fn control_messages_refused_save_changes_nothing() {
  let mut ctl = loaded();
  let be = FakeBackend::new();
  be.fail("saveMessages", "IO_ERROR", "The disk is full.");
  ctl.toggle_message(&be, "msg-1");
  assert!(!ctl.update_message(&be, "msg-1", |m| m.text = String::new()));
  assert!(!ctl.add_message(&be));
  assert_eq!(ctl.messages.len(), 2);
  assert_eq!(ctl.messages[0].text, "Welcome");
  assert_eq!(seen(&ctl), Some("Welcome"));
  assert_eq!(ctl.toasts.toasts[0].tone, ToastTone::Error);
  assert_eq!(ctl.toasts.toasts[0].title, "The disk is full.");
}

#[test]
fn control_messages_without_a_text_never_show() {
  let mut ctl = loaded();
  ctl.messages[1].text = String::new();
  let be = FakeBackend::new();
  let before = ctl.output.output_state.clone();
  ctl.toggle_message(&be, "msg-2");
  assert_eq!(ctl.output.output_state, before);
  assert!(!ctl.is_message_on_output("msg-2") && ctl.toasts.toasts.is_empty());

  // The one that shows loses its text: it goes, and the phone has nothing to show again.
  ctl.toggle_message(&be, "msg-1");
  let mut list = ctl.messages.clone();
  list[0].text = String::new();
  let be = saving(&list);
  assert!(ctl.update_message(&be, "msg-1", |m| m.text = String::new()));
  assert_eq!(ctl.output.output_state.message, None);
  assert!(!ctl.is_message_on_output("msg-1") && ctl.toasts.toasts.is_empty());
}

#[test]
fn control_messages_unreadable_file_is_never_saved_over() {
  let be = FakeBackend::new();
  be.fail("listMessages", "CORRUPT_DATA", "messages.json is damaged");
  let mut ctl = ControlState::new();
  ctl.load_messages(&be);
  assert!(ctl.messages.is_empty());
  assert_eq!(ctl.toasts.toasts.len(), 1);
  assert!(!ctl.add_message(&be));
  assert!(be.calls_to("saveMessages").is_empty());
  assert_eq!(ctl.toasts.toasts.len(), 2);
}

#[test]
fn control_messages_delete_asks_first_and_takes_it_off_the_output() {
  let be = saving(&[message("msg-2", "Coffee")]);
  let mut ctl = loaded();
  ctl.toggle_message(&be, "msg-1");
  ctl.request_message_delete(&be, "msg-1");
  assert_eq!(ctl.messages.len(), 2, "it asks first");
  let request = ctl.pending_confirm.clone().unwrap();
  assert!(request.description.contains("Welcome"));
  assert!(ctl.confirm_pending_danger(&be));
  assert_eq!(ctl.messages, [message("msg-2", "Coffee")]);
  assert_eq!(ctl.selected_message().unwrap().id, "msg-2");
  assert_eq!(ctl.output.output_state.message, None);

  ctl.settings.library.confirm_on_delete = false;
  let be = saving(&[]);
  ctl.request_message_delete(&be, "msg-2");
  assert!(
    ctl.messages.is_empty(),
    "without the setting it goes at once"
  );
}

#[test]
fn control_messages_phone_hides_and_shows_the_last_one() {
  let be = FakeBackend::new();
  let mut ctl = loaded();
  let toggle = |ctl: &mut ControlState| {
    ctl.handle_remote_command(&be, &RemoteCommand::MessageToggle);
  };
  toggle(&mut ctl);
  assert_eq!(ctl.output.output_state.message, None, "none was shown yet");
  ctl.toggle_message(&be, "msg-2");
  toggle(&mut ctl);
  assert_eq!(seen(&ctl), None);
  toggle(&mut ctl);
  assert_eq!(seen(&ctl), Some("Coffee"));
  assert!(ctl.is_message_on_output("msg-2"));
  ctl.output.clear_layer(&be, ClearLayerTarget::Message);
  toggle(&mut ctl);
  assert_eq!(seen(&ctl), Some("Coffee"), "also after a clear");
}

#[test]
fn control_messages_another_list_does_not_claim_the_shown_text() {
  let be = FakeBackend::new();
  let mut ctl = loaded();
  ctl.toggle_message(&be, "msg-1");
  let be = FakeBackend::new();
  be.ok("listMessages", json!([message("msg-1", "From a backup")]));
  ctl.load_messages(&be);
  assert_eq!(seen(&ctl), Some("Welcome"), "it goes on");
  assert!(!ctl.is_message_on_output("msg-1"));
}

#[test]
fn control_messages_reload_when_the_file_was_changed_outside() {
  let mut ctl = loaded();
  let be = FakeBackend::new();
  be.ok("listMessages", json!([message("msg-9", "Edited")]));
  let change = |path: &str| LibraryChange {
    kinds: vec![LibraryChangeKind::Other],
    paths: vec![path.to_string()],
  };
  ctl.handle_library_changed(&be, &change("shortcuts.json"));
  assert_eq!(ctl.messages.len(), 2);
  ctl.handle_library_changed(&be, &change("messages.json"));
  assert_eq!(ctl.messages[0].text, "Edited");
}

#[test]
fn control_messages_are_sent_as_the_output_draws_them() {
  let be = FakeBackend::new();
  let mut ctl = loaded();
  ctl.toggle_message(&be, "msg-1");
  let expected: TickerState = message("msg-1", "Welcome").to_ticker();
  assert_eq!(ctl.output.output_state.message, Some(expected));
}
