#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use presenting_core::error::AppErrorCode;
use presenting_core::settings::{LibrarySettings, MachineSettings, Theme};
use presenting_ui::state::settings::SettingsState;
use serde_json::json;
use support::FakeBackend;

#[test]
fn state_settings_core_load_ok() {
  let mut machine_json = serde_json::to_value(MachineSettings::default()).unwrap();
  machine_json["pinLength"] = json!(6);
  let mut library_json = serde_json::to_value(LibrarySettings::default()).unwrap();
  library_json["theme"] = json!("light");

  let fake = FakeBackend::new();
  fake.ok(
    "getSettings",
    json!({
      "machine": machine_json,
      "library": library_json
    }),
  );

  let mut state = SettingsState::new();
  let res = state.load_settings(&fake);

  assert!(res.is_ok());
  assert!(state.loaded);
  assert!(!state.loading);
  assert_eq!(state.last_error, None);
  assert_eq!(state.machine.pin_length, 6);
  assert_eq!(state.library.theme, Theme::Light);
}

#[test]
fn state_settings_core_load_fail() {
  let fake = FakeBackend::new();
  fake.fail("getSettings", "IO_ERROR", "Cannot read settings");

  let mut state = SettingsState::new();
  let res = state.load_settings(&fake);

  let err = res.unwrap_err();
  assert_eq!(err.code, AppErrorCode::IoError);
  assert_eq!(err.message, "Cannot read settings");
  assert!(!state.loading);
  assert!(!state.loaded);
  let last = state.last_error.as_ref().unwrap();
  assert_eq!(last.code, AppErrorCode::IoError);
  assert_eq!(last.message, "Cannot read settings");
}

#[test]
fn state_settings_core_machine_merge() {
  let default_machine_json = serde_json::to_value(MachineSettings::default()).unwrap();
  let fake = FakeBackend::new();
  fake.ok("saveMachineSettings", default_machine_json);

  let mut state = SettingsState::new();
  let res1 =
    state.update_machine_settings(&fake, &json!({"remote": {"enabled": true, "port": 8080}}));
  assert!(res1.is_ok());
  assert!(state.machine.remote.enabled);
  assert_eq!(state.machine.remote.port, 8080);
  assert_eq!(
    fake.calls_to("saveMachineSettings"),
    vec![json!([{"remote": {"enabled": true, "port": 8080}}])]
  );

  let res2 = state.update_machine_settings(
    &fake,
    &json!({"workspaceLayout": {"bottomBinHeightPx": 300}, "pinLength": 6}),
  );
  assert!(res2.is_ok());
  assert_eq!(state.machine.workspace_layout.bottom_bin_height_px, 300);
  assert_eq!(state.machine.workspace_layout.left_column_width_px, 260);
  assert_eq!(state.machine.workspace_layout.right_column_width_px, 340);
  assert_eq!(state.machine.pin_length, 6);
  assert_eq!(state.last_error, None);
}

#[test]
fn state_settings_core_library_merge() {
  let fake = FakeBackend::new();
  fake.fail("saveLibrarySettings", "IO_ERROR", "Read-only filesystem");

  let mut state = SettingsState::new();
  let res1 = state.update_library_settings(
    &fake,
    &json!({"defaultTemplates": {"song": "my-song"}, "maxLinesPerSlide": 3}),
  );
  let err1 = res1.unwrap_err();
  assert_eq!(err1.code, AppErrorCode::IoError);
  assert_eq!(err1.message, "Read-only filesystem");
  assert!(state.last_error.is_some());
  assert_eq!(state.library.default_templates.song, "my-song");
  assert_eq!(
    state.library.default_templates.scripture,
    "default-scripture"
  );
  assert_eq!(state.library.default_templates.presentation, "title-card");
  assert_eq!(state.library.default_templates.media_text, "lower-third");
  assert_eq!(state.library.max_lines_per_slide, 3);
  assert!(!state.library.clicker_rejection.enabled);
  assert!(state.library.clicker_rejection.keys.is_empty());

  let res2 = state.update_library_settings(
    &fake,
    &json!({"clickerRejection": {"enabled": true, "keys": ["PageDown"]}}),
  );
  assert!(res2.is_err());
  assert!(state.library.clicker_rejection.enabled);
  assert_eq!(
    state.library.clicker_rejection.keys,
    vec!["PageDown".to_string()]
  );
}
