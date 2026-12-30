//! remote_server::protocol -- Strict parsing of everything a phone sends.
//! Layer: remote-server  Rank: 1 (messages, core types)
//! Invariant: nothing a phone sends reaches the app unless it passed `parse_remote_command` or
//! `parse_remote_query`.

use presenting_core::js_text::js_trim;
use presenting_core::remote_model::RemoteCommand;
use serde_json::Value;

use crate::messages::RemoteQuery;

const MAX_ID_LENGTH: usize = 200;
const MAX_TEXT_LENGTH: usize = 80;
const MAX_ARRANGEMENT_LENGTH: usize = 100;
const MAX_SLIDE_INDEX: i64 = 10_000;
const MAX_SAFE_INTEGER: i64 = 9_007_199_254_740_991;

/// JS `Number.isSafeInteger` as an `i64` (`3.0` counts as 3).
#[must_use]
pub fn read_safe_integer(value: Option<&Value>) -> Option<i64> {
  let value = value?;
  let number = value.as_i64().or_else(|| {
    #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
    value
      .as_f64()
      .filter(|n| n.fract() == 0.0 && n.abs() <= MAX_SAFE_INTEGER as f64)
      .map(|n| n as i64)
  })?;
  (-MAX_SAFE_INTEGER..=MAX_SAFE_INTEGER)
    .contains(&number)
    .then_some(number)
}

/// Non-empty text of at most `max_length` UTF-16 units without control characters.
fn bounded(text: &str, max_length: usize) -> Option<String> {
  let is_valid = !text.is_empty()
    && text.encode_utf16().count() <= max_length
    && !text.chars().any(|c| c <= '\u{1f}' || c == '\u{7f}');
  is_valid.then(|| text.to_string())
}

fn read_id(value: Option<&Value>) -> Option<String> {
  bounded(value?.as_str()?, MAX_ID_LENGTH)
}

fn read_reference(value: Option<&Value>) -> Option<String> {
  bounded(js_trim(value?.as_str()?), MAX_TEXT_LENGTH)
}

fn read_translation_id(value: Option<&Value>) -> Option<String> {
  let text = value?.as_str()?;
  let is_valid = (1..=32).contains(&text.len())
    && text
      .bytes()
      .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
  is_valid.then(|| text.to_string())
}

fn read_slide_index(value: Option<&Value>) -> Option<i64> {
  read_safe_integer(value).filter(|index| (0..MAX_SLIDE_INDEX).contains(index))
}

/// Validate an untrusted `command` payload; `None` for anything unknown or malformed.
#[must_use]
pub fn parse_remote_command(raw: &Value) -> Option<RemoteCommand> {
  match raw.get("type")?.as_str()? {
    "nextSlide" => Some(RemoteCommand::NextSlide),
    "prevSlide" => Some(RemoteCommand::PrevSlide),
    "nextGroup" => Some(RemoteCommand::NextGroup),
    "clearAll" => Some(RemoteCommand::ClearAll),
    "jumpToSection" => Some(RemoteCommand::JumpToSection {
      index: read_slide_index(raw.get("index"))?,
    }),
    "presentSlide" => Some(RemoteCommand::PresentSlide {
      index: read_slide_index(raw.get("index"))?,
    }),
    "setShowState" => Some(RemoteCommand::SetShowState {
      show_state: serde_json::from_value(raw.get("showState")?.clone()).ok()?,
    }),
    "clearLayer" => Some(RemoteCommand::ClearLayer {
      layer: serde_json::from_value(raw.get("layer")?.clone()).ok()?,
    }),
    "triggerServiceItem" => Some(RemoteCommand::TriggerServiceItem {
      item_id: read_id(raw.get("itemId"))?,
    }),
    "addSong" => Some(RemoteCommand::AddSong {
      slug: read_id(raw.get("slug"))?,
    }),
    "addPassage" => Some(RemoteCommand::AddPassage {
      translation_id: read_translation_id(raw.get("translationId"))?,
      reference: read_reference(raw.get("reference"))?,
    }),
    "timerStartPause" => Some(RemoteCommand::TimerStartPause {
      timer_id: read_id(raw.get("timerId"))?,
    }),
    "timerReset" => Some(RemoteCommand::TimerReset {
      timer_id: read_id(raw.get("timerId"))?,
    }),
    "messageToggle" => Some(RemoteCommand::MessageToggle),
    "setSongArrangement" => {
      let slug = read_id(raw.get("slug"))?;
      let arrangement = match raw.get("arrangement")? {
        Value::Null => None,
        Value::Array(items) if (1..=MAX_ARRANGEMENT_LENGTH).contains(&items.len()) => Some(
          items
            .iter()
            .map(|item| read_reference(Some(item)))
            .collect::<Option<Vec<_>>>()?,
        ),
        _ => return None,
      };
      Some(RemoteCommand::SetSongArrangement { slug, arrangement })
    }
    _ => None,
  }
}

/// Validate an untrusted `query` payload; `None` for anything unknown or malformed.
#[must_use]
pub fn parse_remote_query(raw: &Value) -> Option<RemoteQuery> {
  match raw.get("kind")?.as_str()? {
    "searchSongs" => {
      let text = js_trim(raw.get("text")?.as_str()?);
      let text = if text.is_empty() {
        String::new()
      } else {
        bounded(text, MAX_TEXT_LENGTH)?
      };
      Some(RemoteQuery::SearchSongs { text })
    }
    "listTranslations" => Some(RemoteQuery::ListTranslations),
    "lookupPassage" => Some(RemoteQuery::LookupPassage {
      translation_id: read_translation_id(raw.get("translationId"))?,
      reference: read_reference(raw.get("reference"))?,
    }),
    _ => None,
  }
}
