//! presenting_core::ports::settings -- Settings, section types and shortcuts.
//! Layer: core  Rank: 1
//! Invariant: patches are JSON objects (`Partial<T>` in React), merged by the backend.

use super::not_wired;
use crate::error::AppResult;
use crate::group_colors::SectionTypeDef;
use crate::settings::{LibrarySettings, MachineSettings};
use crate::shortcuts::{ShortcutArrowPreset, ShortcutsConfig};
use crate::workspace::Settings;

/// Settings calls (`getSettings` .. `resetShortcuts`).
pub trait SettingsPort {
  /// `getSettings`.
  fn get_settings(&self) -> AppResult<Settings> {
    not_wired("getSettings")
  }
  /// `saveMachineSettings` (patch = `Partial<MachineSettings>` JSON object).
  fn save_machine_settings(&self, _patch: &serde_json::Value) -> AppResult<MachineSettings> {
    not_wired("saveMachineSettings")
  }
  /// `saveLibrarySettings` (patch = `Partial<LibrarySettings>` JSON object).
  fn save_library_settings(&self, _patch: &serde_json::Value) -> AppResult<LibrarySettings> {
    not_wired("saveLibrarySettings")
  }
  /// `getSectionTypes`.
  fn get_section_types(&self) -> AppResult<Vec<SectionTypeDef>> {
    not_wired("getSectionTypes")
  }
  /// `saveSectionTypes`.
  fn save_section_types(&self, _types: &[SectionTypeDef]) -> AppResult<Vec<SectionTypeDef>> {
    not_wired("saveSectionTypes")
  }
  /// `getShortcuts`.
  fn get_shortcuts(&self) -> AppResult<ShortcutsConfig> {
    not_wired("getShortcuts")
  }
  /// `saveShortcuts`.
  fn save_shortcuts(&self, _config: &ShortcutsConfig) -> AppResult<ShortcutsConfig> {
    not_wired("saveShortcuts")
  }
  /// `resetShortcuts`.
  fn reset_shortcuts(&self, _preset: Option<ShortcutArrowPreset>) -> AppResult<ShortcutsConfig> {
    not_wired("resetShortcuts")
  }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
  use super::super::app::AppPort;
  use super::super::not_wired;
  use super::*;
  use crate::error::AppErrorCode;
  use crate::workspace::WindowKind;

  struct Fake;
  impl AppPort for Fake {
    fn close_window(&self) -> AppResult<()> {
      Ok(())
    }
  }
  impl SettingsPort for Fake {}

  #[test]
  fn ports_app_settings_defaults() {
    let err = Fake.get_settings().unwrap_err();
    assert_eq!(err.code, AppErrorCode::Internal);
    assert_eq!(err.message, "Port not wired: getSettings");
    assert_eq!(
      Fake.reset_shortcuts(None).unwrap_err().message,
      "Port not wired: resetShortcuts"
    );
    assert_eq!(
      Fake.toggle_window(WindowKind::Stage).unwrap_err().message,
      "Port not wired: toggleWindow"
    );
    assert!(Fake.close_window().is_ok());
    assert_eq!(
      not_wired::<u8>("x").unwrap_err().message,
      "Port not wired: x"
    );
  }

  #[test]
  fn ports_app_settings_dyn() {
    fn f(p: &dyn SettingsPort) -> String {
      p.get_shortcuts().unwrap_err().message
    }
    assert_eq!(f(&Fake), "Port not wired: getShortcuts");
  }
}
