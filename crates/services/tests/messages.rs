//! `messages.json`: missing, saved, damaged and newer files, and the messages in a transfer (M14).
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;

use presenting_core::AppErrorCode;
use presenting_core::messages::{
  MESSAGE_TEXT_MAX_LENGTH, MESSAGE_TITLE_MAX_LENGTH, MessageSpeed, SavedMessage,
};
use presenting_core::transfer::{
  ExportLibraryTransferOptions, ImportTransferOptions, TransferConflictPolicy,
};
use presenting_core::types::{TickerMode, TickerPosition};
use presenting_infra::paths::{DataPaths, resolve_data_paths};
use presenting_services::backup::BackupClock;
use presenting_services::messages::{load_messages, save_messages};
use presenting_services::transfer::{export_library_transfer, import_transfer_archive};
use serde_json::{Value, json};
use tempfile::TempDir;

fn library() -> (TempDir, DataPaths) {
  let dir = tempfile::tempdir().unwrap();
  let paths = resolve_data_paths(dir.path(), None).unwrap();
  (dir, paths)
}

fn message(id: &str, text: &str) -> SavedMessage {
  SavedMessage {
    text: text.to_string(),
    ..SavedMessage::new(id)
  }
}

#[test]
fn messages_missing_file_is_an_empty_list_and_stays_missing() {
  let (_dir, paths) = library();
  assert_eq!(load_messages(&paths).unwrap(), []);
  assert!(!paths.messages_file.exists());
}

#[test]
fn messages_are_saved_trimmed_in_camel_case_and_read_again() {
  let (_dir, paths) = library();
  let list = [
    SavedMessage {
      title: "  Before the service ".to_string(),
      ..message("msg-1", "  Welcome\nto church  ")
    },
    SavedMessage {
      position: TickerPosition::Top,
      mode: TickerMode::Static,
      speed_px_per_sec: MessageSpeed::Fast.px_per_sec(),
      ..message("msg-2", "Coffee")
    },
  ];
  let saved = save_messages(&paths, &list).unwrap();
  assert_eq!(saved[0].text, "Welcome\nto church");
  assert_eq!(saved[0].title, "Before the service");
  assert_eq!(load_messages(&paths).unwrap(), saved);
  let raw: Value =
    serde_json::from_str(&fs::read_to_string(&paths.messages_file).unwrap()).unwrap();
  assert_eq!(
    raw,
    json!({
      "schemaVersion": 1,
      "messages": [
        {"id": "msg-1", "title": "Before the service", "text": "Welcome\nto church", "position": "bottom", "mode": "scroll",
         "speedPxPerSec": 180.0},
        {"id": "msg-2", "title": "", "text": "Coffee", "position": "top", "mode": "static",
         "speedPxPerSec": 300.0}
      ]
    })
  );
  assert_eq!(save_messages(&paths, &[]).unwrap(), []);
  assert_eq!(load_messages(&paths).unwrap(), []);
}

#[test]
fn messages_refuse_entries_that_make_no_sense() {
  let (_dir, paths) = library();
  save_messages(&paths, &[message("msg-1", "Welcome")]).unwrap();
  let long = "x".repeat(MESSAGE_TEXT_MAX_LENGTH + 1);
  let slow = SavedMessage {
    speed_px_per_sec: 0.0,
    ..message("a", "b")
  };
  for (list, what) in [
    (vec![message(" ", "text")], "no id"),
    (vec![message("a", &long)], "too long"),
    (vec![message("a", "one"), message("a", "two")], "same id"),
    (vec![slow], "no speed"),
  ] {
    let err = save_messages(&paths, &list).unwrap_err();
    assert_eq!(err.code, AppErrorCode::InvalidInput, "{what}");
  }
  assert_eq!(
    load_messages(&paths).unwrap(),
    [message("msg-1", "Welcome")]
  );
}

#[test]
fn messages_long_title_is_cut_also_when_it_is_read() {
  let (_dir, paths) = library();
  let title = format!("{} end", "x".repeat(MESSAGE_TITLE_MAX_LENGTH - 1));
  let text = json!({"schemaVersion": 1, "messages": [{"id": "a", "title": title, "text": "b"}]});
  fs::write(&paths.messages_file, text.to_string()).unwrap();
  let cut = "x".repeat(MESSAGE_TITLE_MAX_LENGTH - 1);
  assert_eq!(
    load_messages(&paths).unwrap()[0].title,
    cut,
    "no space is left at its end"
  );
  let long = SavedMessage {
    title,
    ..message("a", "b")
  };
  assert_eq!(save_messages(&paths, &[long]).unwrap()[0].title, cut);
}

#[test]
fn messages_without_a_text_yet_are_saved_too() {
  let (_dir, paths) = library();
  let saved = save_messages(&paths, &[message("a", " \n ")]).unwrap();
  assert_eq!(saved, [message("a", "")]);
  assert_eq!(load_messages(&paths).unwrap(), saved);
}

#[test]
fn messages_damaged_or_newer_file_is_reported_and_not_changed() {
  let (_dir, paths) = library();
  for (text, code) in [
    ("{ not json", AppErrorCode::CorruptData),
    (
      r#"{"schemaVersion":1,"messages":[{"id":"a"}]}"#,
      AppErrorCode::CorruptData,
    ),
    (
      r#"{"schemaVersion":99,"messages":[]}"#,
      AppErrorCode::SchemaTooNew,
    ),
  ] {
    fs::write(&paths.messages_file, text).unwrap();
    assert_eq!(load_messages(&paths).unwrap_err().code, code, "{text}");
    assert_eq!(fs::read_to_string(&paths.messages_file).unwrap(), text);
  }
}

#[test]
fn messages_without_the_later_fields_get_the_usual_ones() {
  let (_dir, paths) = library();
  let text = r#"{"schemaVersion":1,"messages":[{"id":"a","text":"Hello"}]}"#;
  fs::write(&paths.messages_file, text).unwrap();
  assert_eq!(load_messages(&paths).unwrap(), [message("a", "Hello")]);
}

#[test]
fn messages_travel_with_a_library_transfer() {
  let (_a, from) = library();
  let (_b, to) = library();
  let out = tempfile::tempdir().unwrap();
  let zip = out.path().join("all.zip").to_string_lossy().into_owned();
  let saved = save_messages(&from, &[message("msg-1", "Welcome")]).unwrap();
  let options = ExportLibraryTransferOptions {
    destination_path: zip.clone(),
    include_custom_bibles: false,
  };
  let clock = BackupClock::utc(1_798_000_000_000);
  export_library_transfer(&from, None, &options, clock).unwrap();
  let options = ImportTransferOptions {
    zip_path: zip,
    conflict_policy: TransferConflictPolicy::MergeKeepNewer,
  };
  import_transfer_archive(&to, &options).unwrap();
  assert_eq!(load_messages(&to).unwrap(), saved);
}
