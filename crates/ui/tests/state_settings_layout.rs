//! state_settings_layout -- Contract tests for `SettingsState` workspace layout, theme toggle, and reset.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use presenting_core::error::AppErrorCode;
use presenting_core::settings::{LibrarySettings, MachineSettings, Theme, WorkspaceLayout};
use presenting_ui::resize::WorkspaceLimits;
use presenting_ui::state::settings::SettingsState;
use serde_json::json;
use support::FakeBackend;

#[test]
fn state_settings_layout_clamp() {
  let be = FakeBackend::new();
  be.ok(
    "saveMachineSettings",
    serde_json::to_value(MachineSettings::default()).unwrap(),
  );
  let mut state = SettingsState::new();

  let patch = json!({
    "leftColumnWidthPx": 50,
    "bottomBinCollapsed": true,
    "activeBottomTab": "timers"
  });
  let res = state.update_workspace_layout(&be, &patch);
  assert!(res.is_ok());

  assert_eq!(
    state.machine.workspace_layout.left_column_width_px,
    WorkspaceLimits::LEFT_MIN_PX as u32
  );
  assert!(state.machine.workspace_layout.bottom_bin_collapsed);
  assert_eq!(state.machine.workspace_layout.active_bottom_tab, "timers");

  let calls = be.calls_to("saveMachineSettings");
  assert_eq!(calls.len(), 1);
  let args = calls[0].as_array().unwrap();
  assert_eq!(args.len(), 1);
  let obj = args[0].as_object().unwrap();
  assert_eq!(obj.len(), 1);
  let sent_layout: WorkspaceLayout =
    serde_json::from_value(obj["workspaceLayout"].clone()).unwrap();
  assert_eq!(
    sent_layout,
    WorkspaceLayout {
      left_column_width_px: 180,
      right_column_width_px: 340,
      library_top_pct: 50.0,
      preview_top_pct: 52.0,
      bottom_bin_height_px: 256,
      media_preview_width_px: Some(220),
      bottom_bin_collapsed: true,
      active_bottom_tab: "timers".to_string(),
    }
  );
}

#[test]
fn state_settings_layout_theme() {
  let be = FakeBackend::new();
  be.ok(
    "saveLibrarySettings",
    serde_json::to_value(LibrarySettings::default()).unwrap(),
  )
  .fail("saveLibrarySettings", "IO_ERROR", "Read-only filesystem");
  let mut state = SettingsState::new();

  let ok_res = state.toggle_theme(&be);
  assert!(ok_res.is_ok());
  assert_eq!(state.library.theme, Theme::Light);
  assert_eq!(
    be.calls_to("saveLibrarySettings"),
    vec![json!([{"theme": "light"}])]
  );

  let fail_res = state.toggle_theme(&be);
  let err = fail_res.unwrap_err();
  assert_eq!(err.code, AppErrorCode::IoError);
  assert_eq!(err.message, "Read-only filesystem");
  assert_eq!(state.last_error, Some(err));
  assert_eq!(state.library.theme, Theme::Dark);
}

#[test]
fn state_settings_layout_reset() {
  let be = FakeBackend::new();
  be.ok(
    "getSettings",
    json!({
      "machine": MachineSettings::default(),
      "library": LibrarySettings::default(),
    }),
  )
  .ok(
    "saveMachineSettings",
    serde_json::to_value(MachineSettings::default()).unwrap(),
  )
  .fail("saveLibrarySettings", "IO_ERROR", "Read-only filesystem");

  let mut state = SettingsState::new();
  state.load_settings(&be).unwrap();
  state
    .update_workspace_layout(
      &be,
      &json!({"leftColumnWidthPx": 240, "bottomBinCollapsed": true}),
    )
    .unwrap();
  let _ = state.toggle_theme(&be);
  assert!(state.loaded);
  assert!(state.last_error.is_some());
  assert_eq!(state.library.theme, Theme::Light);
  assert_eq!(state.machine.workspace_layout.left_column_width_px, 240);

  state.reset();

  assert_eq!(state.machine, MachineSettings::default());
  assert_eq!(state.library, LibrarySettings::default());
  assert!(!state.loaded);
  assert!(!state.loading);
  assert_eq!(state.last_error, None);
}
