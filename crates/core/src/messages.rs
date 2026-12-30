//! presenting_core::messages -- Saved messages for the message bar (`messages.json`, M14).
//! Layer: core  Rank: 1 (imports core::types only)
//! Invariant: pure; ids are unique in a list.

use serde::{Deserialize, Serialize};

use crate::types::{TickerMode, TickerPosition, TickerState};

/// Longest text of a message, in Unicode scalar values.
pub const MESSAGE_TEXT_MAX_LENGTH: usize = 500;

/// Longest title of a message, in Unicode scalar values.
pub const MESSAGE_TITLE_MAX_LENGTH: usize = 40;

/// `title` cut to its longest length. Spaces stay, so it can be used while the title is typed.
#[must_use]
pub fn limit_title(title: &str) -> String {
  title.chars().take(MESSAGE_TITLE_MAX_LENGTH).collect()
}

/// How fast a running message goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MessageSpeed {
  /// 100 px a second.
  Slow,
  /// 180 px a second.
  Normal,
  /// 300 px a second.
  Fast,
}

impl MessageSpeed {
  /// Every speed, slowest first.
  pub const ALL: [Self; 3] = [Self::Slow, Self::Normal, Self::Fast];

  /// Pixels a second on the 1920 px stage.
  #[must_use]
  pub const fn px_per_sec(self) -> f64 {
    match self {
      Self::Slow => 100.0,
      Self::Normal => 180.0,
      Self::Fast => 300.0,
    }
  }

  /// The speed closest to `px_per_sec`, for a file that was edited by hand.
  #[must_use]
  pub fn nearest(px_per_sec: f64) -> Self {
    let off = |speed: &Self| (speed.px_per_sec() - px_per_sec).abs();
    let found = Self::ALL
      .into_iter()
      .min_by(|a, b| off(a).total_cmp(&off(b)));
    found.unwrap_or(Self::Normal)
  }
}

fn bottom() -> TickerPosition {
  TickerPosition::Bottom
}

fn scroll() -> TickerMode {
  TickerMode::Scroll
}

fn normal_speed() -> f64 {
  MessageSpeed::Normal.px_per_sec()
}

/// One saved message.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedMessage {
  /// Id, unique in the list.
  pub id: String,
  /// Name for the operator, seen only in Control; may be empty.
  #[serde(default)]
  pub title: String,
  /// Text; a running one shows its line breaks as spaces. Empty until it is written: then it cannot be shown.
  pub text: String,
  /// Edge of the screen.
  #[serde(default = "bottom")]
  pub position: TickerPosition,
  /// Running or standing still.
  #[serde(default = "scroll")]
  pub mode: TickerMode,
  /// Speed of a running one, in pixels a second.
  #[serde(default = "normal_speed")]
  pub speed_px_per_sec: f64,
}

impl SavedMessage {
  /// A running message at the bottom without a title and text.
  #[must_use]
  pub fn new(id: &str) -> Self {
    Self {
      id: id.to_string(),
      title: String::new(),
      text: String::new(),
      position: bottom(),
      mode: scroll(),
      speed_px_per_sec: normal_speed(),
    }
  }

  /// What names the message in Control: its title, else its text.
  #[must_use]
  pub fn name(&self) -> &str {
    let names = [self.title.as_str(), &self.text, "New message"];
    names
      .into_iter()
      .find(|name| !name.is_empty())
      .unwrap_or_default()
  }

  /// What the output shows for this message; the title stays in Control.
  #[must_use]
  pub fn to_ticker(&self) -> TickerState {
    TickerState {
      text: self.text.clone(),
      position: self.position,
      mode: self.mode,
      speed_px_per_sec: Some(self.speed_px_per_sec),
      visible: true,
    }
  }
}

/// The first of `msg-1`, `msg-2`, ... that `messages` does not use.
#[must_use]
pub fn free_message_id(messages: &[SavedMessage]) -> String {
  let is_free = |id: &String| messages.iter().all(|message| message.id != *id);
  let mut ids = (1..=messages.len() + 1).map(|number| format!("msg-{number}"));
  ids.find(is_free).unwrap_or_default()
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
  use super::*;

  #[test]
  fn new_ids_fill_the_gaps() {
    let list = |ids: &[&str]| {
      ids
        .iter()
        .map(|id| SavedMessage::new(id))
        .collect::<Vec<_>>()
    };
    assert_eq!(free_message_id(&[]), "msg-1");
    assert_eq!(free_message_id(&list(&["msg-1", "msg-3"])), "msg-2");
    assert_eq!(free_message_id(&list(&["msg-2", "msg-1"])), "msg-3");
    assert_eq!(free_message_id(&list(&["own"])), "msg-1");
  }

  #[test]
  fn a_long_title_is_cut_and_keeps_its_spaces_while_it_is_typed() {
    assert_eq!(limit_title("After the "), "After the ");
    let long = "\u{e9}".repeat(MESSAGE_TITLE_MAX_LENGTH + 5);
    assert_eq!(limit_title(&long).chars().count(), MESSAGE_TITLE_MAX_LENGTH);
  }

  #[test]
  fn a_speed_from_a_file_finds_its_button() {
    for (px, want) in [
      (100.0, MessageSpeed::Slow),
      (1.0, MessageSpeed::Slow),
      (200.0, MessageSpeed::Normal),
      (300.0, MessageSpeed::Fast),
      (9_000.0, MessageSpeed::Fast),
    ] {
      assert_eq!(MessageSpeed::nearest(px), want, "{px}");
    }
  }

  #[test]
  fn the_output_gets_the_message_as_it_was_saved() {
    let message = SavedMessage {
      position: TickerPosition::Top,
      ..SavedMessage::new("a")
    };
    let shown = message.to_ticker();
    assert_eq!(shown.text, "", "nothing is written yet");
    assert_eq!(message.name(), "New message", "in Control");
    assert_eq!(shown.position, TickerPosition::Top);
    assert_eq!(shown.mode, TickerMode::Scroll);
    assert_eq!(shown.speed_px_per_sec, Some(180.0));
    assert!(shown.visible);
  }
}
