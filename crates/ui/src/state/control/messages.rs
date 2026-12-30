//! presenting_ui::state::control::messages -- Saved messages and the message bar of the output (M14).
//! Layer: ui  Rank: 3 (pure state; `core` types and `core::ports` only; no Slint, services, or std::fs)
//! Invariant: a list that could not be read is never saved over; the output has at most one message.

use presenting_core::messages::{SavedMessage, free_message_id};
use presenting_core::ports::Backend;
use presenting_core::types::TickerState;

use super::{ControlState, DangerAction, DangerConfirmRequest};
use crate::state::toasts::ToastTone;

/// Longest part of a text in a question to the user.
const QUOTE_LENGTH: usize = 60;

impl ControlState {
  /// Reads the saved messages; the selected one stays selected when it is still there.
  ///
  /// # Side Effects
  /// Shows a toast when `messages.json` cannot be read; it is then not saved over.
  pub fn load_messages(&mut self, be: &dyn Backend) {
    match be.list_messages() {
      Ok(messages) => {
        self.messages = messages;
        self.messages_readable = true;
      }
      Err(err) => {
        self.messages.clear();
        self.messages_readable = false;
        self
          .toasts
          .report_app_error(be, &err, Some("Failed to load messages"), self.now_ms);
      }
    }
    if self.selected_message().is_none() {
      self.selected_message_id = self.messages.first().map(|message| message.id.clone());
    }
    // Another library can use the same id for another text.
    let sent = self.sent_message_id.as_ref();
    let sent = sent.and_then(|id| self.messages.iter().find(|message| message.id == *id));
    let is_same = |shown: &TickerState, saved: &SavedMessage| {
      TickerState {
        visible: true,
        ..shown.clone()
      } == saved.to_ticker()
    };
    let shown = self.output.output_state.message.as_ref();
    if !shown.zip(sent).is_some_and(|(a, b)| is_same(a, b)) {
      self.sent_message_id = None;
    }
  }

  /// The message that the Messages tab edits.
  #[must_use]
  pub fn selected_message(&self) -> Option<&SavedMessage> {
    let id = self.selected_message_id.as_ref()?;
    self.messages.iter().find(|message| message.id == *id)
  }

  /// Selects message `id` without showing it.
  pub fn select_message(&mut self, id: &str) {
    self.selected_message_id = Some(id.to_string());
  }

  /// True when the output has a message that can be seen: not hidden and not cleared.
  fn is_message_visible(&self) -> bool {
    let output = &self.output.output_state;
    !output.cleared.message && output.message.as_ref().is_some_and(|shown| shown.visible)
  }

  /// True when saved message `id` can be seen on the output.
  #[must_use]
  pub fn is_message_on_output(&self, id: &str) -> bool {
    self.sent_message_id.as_deref() == Some(id) && self.is_message_visible()
  }

  /// Saves `messages`; on failure the old list stays and a toast says why.
  fn save_message_list(&mut self, be: &dyn Backend, messages: &[SavedMessage]) -> bool {
    if !self.messages_readable {
      let detail =
        "messages.json could not be read. Repair or remove it, then start the app again.";
      self
        .toasts
        .push_toast(ToastTone::Error, "Messages cannot be saved", Some(detail));
      return false;
    }
    match be.save_messages(messages) {
      Ok(saved) => {
        self.messages = saved;
        true
      }
      Err(err) => {
        self
          .toasts
          .report_app_error(be, &err, Some("Failed to save the messages"), self.now_ms);
        false
      }
    }
  }

  /// Adds a message with a text to write over and selects it; false when it could not be saved.
  pub fn add_message(&mut self, be: &dyn Backend) -> bool {
    let id = free_message_id(&self.messages);
    let mut messages = self.messages.clone();
    messages.push(SavedMessage::new(&id));
    let is_saved = self.save_message_list(be, &messages);
    if is_saved {
      self.selected_message_id = Some(id);
    }
    is_saved
  }

  /// Changes and saves message `id`. The output follows when it has this message, but not for a title; a hidden one stays
  /// hidden. False when it could not be saved.
  pub fn update_message(
    &mut self,
    be: &dyn Backend,
    id: &str,
    change: impl FnOnce(&mut SavedMessage),
  ) -> bool {
    let mut messages = self.messages.clone();
    if let Some(message) = messages.iter_mut().find(|message| message.id == id) {
      change(message);
    }
    if messages == self.messages {
      return true;
    }
    if !self.save_message_list(be, &messages) {
      return false;
    }
    let saved = self.messages.iter().find(|message| message.id == id);
    let shown = self.output.output_state.message.as_ref();
    if self.sent_message_id.as_deref() == Some(id)
      && let Some((saved, shown)) = saved.zip(shown)
    {
      if saved.text.is_empty() {
        self.sent_message_id = None;
        self.output.set_message(be, None);
        return true;
      }
      let next = TickerState {
        visible: shown.visible,
        ..saved.to_ticker()
      };
      if next != *shown {
        self.output.set_message(be, Some(next));
      }
    }
    true
  }

  /// Deletes message `id` and takes it off the output; false when the list could not be saved.
  pub fn delete_message(&mut self, be: &dyn Backend, id: &str) -> bool {
    let Some(index) = self.messages.iter().position(|message| message.id == id) else {
      return false;
    };
    let mut messages = self.messages.clone();
    messages.remove(index);
    if !self.save_message_list(be, &messages) {
      return false;
    }
    if self.sent_message_id.as_deref() == Some(id) {
      self.sent_message_id = None;
      self.output.set_message(be, None);
    }
    if self.selected_message().is_none() {
      let next = self.messages.get(index).or_else(|| self.messages.last());
      self.selected_message_id = next.map(|message| message.id.clone());
    }
    self.status_message = "Message deleted".to_string();
    true
  }

  /// Asks before message `id` is deleted, unless `Confirm on delete` is off.
  pub fn request_message_delete(&mut self, be: &dyn Backend, id: &str) {
    let Some(message) = self.messages.iter().find(|message| message.id == id) else {
      return;
    };
    let name = message.name();
    let mut quote: String = name.chars().take(QUOTE_LENGTH).collect();
    if quote.len() < name.len() {
      quote.push('\u{2026}');
    }
    let request = DangerConfirmRequest {
      title: "Delete Message".to_string(),
      description: format!("Do you really want to delete \"{quote}\"?"),
      detail: None,
      confirm_label: "Delete Message".to_string(),
      cancel_label: None,
      always_prompt: false,
      action: DangerAction::DeleteMessage { id: id.to_string() },
    };
    self.request_danger_confirm_and_run(be, request);
  }

  /// Shows message `id` on the output, or hides it when it can be seen there. One without a text is not shown. Showing takes back a
  /// clear of the message layer only.
  pub fn toggle_message(&mut self, be: &dyn Backend, id: &str) {
    if self.is_message_on_output(id) {
      self.hide_message(be);
      return;
    }
    let Some(message) = self.messages.iter().find(|message| message.id == id) else {
      return;
    };
    if message.text.is_empty() {
      self.status_message = "This message has no text yet".to_string();
      return;
    }
    let ticker = message.to_ticker();
    self.sent_message_id = Some(id.to_string());
    self.status_message = "Message shown".to_string();
    self.output.show_message(be, ticker);
  }

  /// Hides the message that shows, or shows the last one again (phone). Does nothing before the first one.
  pub fn toggle_last_message(&mut self, be: &dyn Backend) {
    if self.is_message_visible() {
      self.hide_message(be);
    } else if let Some(last) = self.output.output_state.message.clone() {
      let ticker = TickerState {
        visible: true,
        ..last
      };
      self.status_message = "Message shown".to_string();
      self.output.show_message(be, ticker);
    }
  }

  fn hide_message(&mut self, be: &dyn Backend) {
    if let Some(shown) = self.output.output_state.message.clone() {
      let hidden = TickerState {
        visible: false,
        ..shown
      };
      self.status_message = "Message hidden".to_string();
      self.output.set_message(be, Some(hidden));
    }
  }
}
