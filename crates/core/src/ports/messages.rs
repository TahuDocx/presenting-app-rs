//! presenting_core::ports::messages -- Saved messages of the message bar.
//! Layer: core  Rank: 1
//! Invariant: defaults return `not_wired("<camelName>")`.

use super::not_wired;
use crate::error::AppResult;
use crate::messages::SavedMessage;

/// Message calls; React has none (M14 is not built there).
pub trait MessagesPort {
  /// `listMessages`.
  fn list_messages(&self) -> AppResult<Vec<SavedMessage>> {
    not_wired("listMessages")
  }
  /// `saveMessages`: replaces the whole list and returns it as saved.
  fn save_messages(&self, _messages: &[SavedMessage]) -> AppResult<Vec<SavedMessage>> {
    not_wired("saveMessages")
  }
}
