//! presenting_core::ports::app -- App info, error log, window chrome and display assignment.
//! Layer: core  Rank: 1
//! Invariant: defaults return `not_wired("<camelName>")`.

use super::not_wired;
use crate::displays::DisplayInfo;
use crate::error::AppResult;
use crate::settings::MachineSettings;
use crate::workspace::{AppInfo, WindowKind, WindowsOpenPatch};

/// App and window calls (`getAppInfo` .. `setConfidenceDisplay`).
pub trait AppPort {
  /// `getAppInfo`.
  fn get_app_info(&self) -> AppResult<AppInfo> {
    not_wired("getAppInfo")
  }
  /// `logError`.
  fn log_error(&self, _message: &str, _detail: Option<&str>) -> AppResult<()> {
    not_wired("logError")
  }
  /// `forceTestError`.
  fn force_test_error(&self) -> AppResult<()> {
    not_wired("forceTestError")
  }
  /// `minimizeWindow`.
  fn minimize_window(&self) -> AppResult<()> {
    not_wired("minimizeWindow")
  }
  /// `maximizeWindow`.
  fn maximize_window(&self) -> AppResult<()> {
    not_wired("maximizeWindow")
  }
  /// `closeWindow`.
  fn close_window(&self) -> AppResult<()> {
    not_wired("closeWindow")
  }
  /// `confirmWindowClose`.
  fn confirm_window_close(&self) -> AppResult<()> {
    not_wired("confirmWindowClose")
  }
  /// `toggleWindow`.
  fn toggle_window(&self, _kind: WindowKind) -> AppResult<WindowsOpenPatch> {
    not_wired("toggleWindow")
  }
  /// `listDisplays`.
  fn list_displays(&self) -> AppResult<Vec<DisplayInfo>> {
    not_wired("listDisplays")
  }
  /// `setOutputDisplay`.
  fn set_output_display(&self, _display_id: Option<&str>) -> AppResult<MachineSettings> {
    not_wired("setOutputDisplay")
  }
  /// `setStageDisplay`.
  fn set_stage_display(&self, _display_id: Option<&str>) -> AppResult<MachineSettings> {
    not_wired("setStageDisplay")
  }
  /// `setConfidenceDisplay`.
  fn set_confidence_display(&self, _display_id: Option<&str>) -> AppResult<MachineSettings> {
    not_wired("setConfidenceDisplay")
  }
}
