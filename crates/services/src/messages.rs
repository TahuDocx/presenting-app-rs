//! presenting_services::messages -- Load, check and save `<library>/messages.json`.
//! Layer: services  Rank: 2  (imports presenting_core, presenting_infra, serde, serde_json)
//! Invariant: a missing file is an empty list; a damaged one is reported and never written over by a load.

use std::collections::HashSet;

use presenting_core::js_text::js_trim;
use presenting_core::messages::{MESSAGE_TEXT_MAX_LENGTH, SavedMessage, limit_title};
use presenting_core::migrate::migrate_json;
use presenting_core::{AppError, AppErrorCode, AppResult};
use presenting_infra::json::{SELF_WRITE_TTL, read_json, write_json_atomic};
use presenting_infra::paths::DataPaths;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// Current on-disk schema version for `messages.json`.
pub const CURRENT_MESSAGES_VERSION: u32 = 1;

/// On-disk shape of `messages.json`.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct MessagesFile {
  schema_version: u32,
  messages: Vec<SavedMessage>,
}

/// A file without a version has the shape of version 1.
fn migrate_v0(mut data: Value) -> AppResult<Value> {
  if let Some(object) = data.as_object_mut() {
    object.insert("schemaVersion".to_string(), json!(CURRENT_MESSAGES_VERSION));
  }
  Ok(data)
}

/// Trims ids, titles and texts and cuts long titles; an entry that makes no sense gives an error with `code`.
fn check(messages: Vec<SavedMessage>, code: AppErrorCode) -> AppResult<Vec<SavedMessage>> {
  let mut ids = HashSet::new();
  let mut checked = Vec::with_capacity(messages.len());
  for message in messages {
    let id = js_trim(&message.id).to_string();
    let title = limit_title(js_trim(&message.title));
    let title = js_trim(&title).to_string();
    let text = js_trim(&message.text).to_string();
    let fault = if id.is_empty() {
      Some("A message has no id.".to_string())
    } else if text.chars().count() > MESSAGE_TEXT_MAX_LENGTH {
      Some(format!(
        "A message can have at most {MESSAGE_TEXT_MAX_LENGTH} characters."
      ))
    } else if !(message.speed_px_per_sec.is_finite() && message.speed_px_per_sec > 0.0) {
      Some(format!(
        "Message \"{id}\" has a speed that is not above zero."
      ))
    } else if !ids.insert(id.clone()) {
      Some(format!("Two messages have the id \"{id}\"."))
    } else {
      None
    };
    if let Some(fault) = fault {
      return Err(AppError::new(code, fault));
    }
    checked.push(SavedMessage {
      id,
      title,
      text,
      ..message
    });
  }
  Ok(checked)
}

/// Load the saved messages.
///
/// # Errors
/// Returns `SchemaTooNew` for a newer file, `CorruptData` for invalid JSON or entries, or `IoError`.
pub fn load_messages(paths: &DataPaths) -> AppResult<Vec<SavedMessage>> {
  let loaded = read_json::<MessagesFile, _>(&paths.messages_file, |value| {
    migrate_json(value, CURRENT_MESSAGES_VERSION, &[migrate_v0]).map(|(next, _)| next)
  });
  match loaded {
    Ok(load) => check(load.data.messages, AppErrorCode::CorruptData),
    Err(err) if err.code == AppErrorCode::NotFound => Ok(Vec::new()),
    Err(err) => Err(err),
  }
}

/// Check, trim and save `messages`; returns the list as saved.
///
/// # Errors
/// Returns `InvalidInput` for a message without id, a text over the limit, an id used twice or a
/// speed that is not above zero, or `IoError` when writing fails.
///
/// # Side Effects
/// Atomically writes `messages.json`.
pub fn save_messages(paths: &DataPaths, messages: &[SavedMessage]) -> AppResult<Vec<SavedMessage>> {
  let file = MessagesFile {
    schema_version: CURRENT_MESSAGES_VERSION,
    messages: check(messages.to_vec(), AppErrorCode::InvalidInput)?,
  };
  write_json_atomic(&paths.messages_file, &file, SELF_WRITE_TTL)?;
  Ok(file.messages)
}
