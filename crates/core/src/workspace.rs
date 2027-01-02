//! presenting_core::workspace -- Control workspace unions and app-level IPC shapes (types.ts).
//! Layer: core  Rank: 1 (serde, core::settings, core::lock)
//! Invariant: serde names equal the React string unions and camelCase field names.

use serde::{Deserialize, Serialize};

use crate::lock::LibraryLockStatus;
use crate::settings::{LibrarySettings, MachineSettings};

/// Top-level studio mode (`StudioMode`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum StudioMode {
  /// Show mode.
  Show,
  /// Edit mode.
  Edit,
  /// Stage mode.
  Stage,
}

/// What Edit mode edits (`EditModeTarget`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum EditModeTarget {
  /// A presentation slide.
  Slide,
  /// A template.
  Template,
}

/// Bottom bin tab (`BottomBinTabId`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum BottomBinTabId {
  /// Songs tab.
  Songs,
  /// Presentations tab.
  Presentations,
  /// Media tab.
  Media,
  /// Bible tab.
  Bible,
  /// Audio tab.
  Audio,
  /// Templates tab.
  Templates,
  /// Timers tab.
  Timers,
  /// Messages tab (M14; React shows an empty bin for it).
  Messages,
}

/// Inspector tab (`InspectorTabId`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum InspectorTabId {
  /// Groups tab.
  Groups,
  /// Arrangement tab.
  Arrangement,
  /// Metadata tab.
  Metadata,
  /// Overlays tab.
  Overlays,
}

/// Content type a default template applies to (`TemplateContentType`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TemplateContentType {
  /// Songs.
  Song,
  /// Scripture.
  Scripture,
  /// Presentations.
  Presentation,
  /// Text over media.
  MediaText,
}

/// One output window kind (`keyof WindowsOpenState`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum WindowKind {
  /// Main audience output.
  Output,
  /// Second audience output (M12).
  Second,
  /// Stage display.
  Stage,
  /// Confidence monitor.
  Confidence,
}

/// Which output windows are open (`WindowsOpenState`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowsOpenState {
  /// Main audience output open.
  pub output: bool,
  /// Second audience output open (M12).
  #[serde(default)]
  pub second: bool,
  /// Stage display open.
  pub stage: bool,
  /// Confidence monitor open.
  pub confidence: bool,
}

/// Partial window state (`Partial<WindowsOpenState>`); absent keys stay `None`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowsOpenPatch {
  /// Main audience output open, when reported. For phones: any audience output.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub output: Option<bool>,
  /// Second audience output open, when reported.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub second: Option<bool>,
  /// Stage display open, when reported.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub stage: Option<bool>,
  /// Confidence monitor open, when reported.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub confidence: Option<bool>,
}

/// App identity and folders (`AppInfo`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
  /// App name.
  pub name: String,
  /// App version.
  pub version: String,
  /// OS platform id (`win32`, `darwin`, `linux`).
  pub platform: String,
  /// Machine app-data folder.
  pub app_data_dir: String,
  /// Library folder.
  pub library_dir: String,
}

/// Machine + library settings pair (`Settings`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
  /// Per-machine settings.
  pub machine: MachineSettings,
  /// Per-library settings.
  pub library: LibrarySettings,
}

/// Result of moving the library folder (`RelocateLibraryResult`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RelocateLibraryResult {
  /// Machine settings after the move.
  pub machine: MachineSettings,
  /// Library settings read from the new folder.
  pub library: LibrarySettings,
  /// Lock status of the new folder.
  pub lock_status: LibraryLockStatus,
  /// New library folder.
  pub library_dir: String,
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
  use super::*;
  use serde_json::{from_value, json, to_value};

  #[test]
  fn workspace_types_unions() {
    assert_eq!(
      to_value(TemplateContentType::MediaText).unwrap(),
      json!("mediaText")
    );
    assert_eq!(to_value(TemplateContentType::Song).unwrap(), json!("song"));
    assert_eq!(
      to_value(BottomBinTabId::Presentations).unwrap(),
      json!("presentations")
    );
    assert_eq!(
      to_value(InspectorTabId::Overlays).unwrap(),
      json!("overlays")
    );
    assert_eq!(to_value(StudioMode::Stage).unwrap(), json!("stage"));
    assert_eq!(
      to_value(EditModeTarget::Template).unwrap(),
      json!("template")
    );
    assert_eq!(
      to_value(WindowKind::Confidence).unwrap(),
      json!("confidence")
    );
  }

  #[test]
  fn workspace_types_window_patch() {
    let patch: WindowsOpenPatch = from_value(json!({"stage": true})).unwrap();
    assert_eq!(
      patch,
      WindowsOpenPatch {
        stage: Some(true),
        ..WindowsOpenPatch::default()
      }
    );
    assert_eq!(to_value(patch).unwrap(), json!({"stage": true}));
    assert_eq!(
      WindowsOpenState::default(),
      WindowsOpenState {
        output: false,
        second: false,
        stage: false,
        confidence: false,
      }
    );
  }

  #[test]
  fn workspace_types_app_info() {
    let info: AppInfo = from_value(json!({
      "name": "Presenter",
      "version": "0.1.0",
      "platform": "win32",
      "appDataDir": "C:/a",
      "libraryDir": "C:/l"
    }))
    .unwrap();
    assert_eq!(info.library_dir, "C:/l");
    assert_eq!(info.app_data_dir, "C:/a");
  }
}
