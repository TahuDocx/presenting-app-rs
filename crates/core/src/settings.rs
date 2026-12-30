//! core::settings -- Machine-local and portable library settings types with presenting-app defaults.
//! Layer: core  Rank: 0 (pure data; serde only)
//! Invariant: Serialized keys are camelCase and match presenting-app's settings.machine.json and settings.library.json.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Current on-disk schema version of `settings.machine.json`.
pub const CURRENT_MACHINE_SETTINGS_VERSION: u32 = 1;
/// Current on-disk schema version of `settings.library.json`.
pub const CURRENT_LIBRARY_SETTINGS_VERSION: u32 = 1;
/// Default LAN remote port (matches the TypeScript app).
pub const DEFAULT_REMOTE_PORT: u16 = 7777;
/// Default accent colour (matches the TypeScript app).
pub const DEFAULT_ACCENT: &str = "#EC9C14";

/// LAN remote server toggle and port, stored in `settings.machine.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct RemoteSettings {
  /// Whether the LAN remote server starts with the app.
  pub enabled: bool,
  /// TCP port the LAN remote server listens on.
  pub port: u16,
}

/// Last known window geometry, stored in `settings.machine.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowBounds {
  /// Left edge in screen pixels.
  pub x: i32,
  /// Top edge in screen pixels.
  pub y: i32,
  /// Width in pixels.
  pub width: u32,
  /// Height in pixels.
  pub height: u32,
  /// Whether the window was maximized; omitted from JSON when unset.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub is_maximized: Option<bool>,
}

/// Docked panel sizes and the active bottom-bin tab, stored in `settings.machine.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct WorkspaceLayout {
  /// Left column width in pixels.
  pub left_column_width_px: u32,
  /// Right column width in pixels.
  pub right_column_width_px: u32,
  /// Library panel height as a percentage of the column.
  pub library_top_pct: f64,
  /// Preview panel height as a percentage of the column.
  pub preview_top_pct: f64,
  /// Bottom bin height in pixels.
  pub bottom_bin_height_px: u32,
  /// Media preview width in pixels; omitted from JSON when unset.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub media_preview_width_px: Option<u32>,
  /// Whether the bottom bin is collapsed.
  pub bottom_bin_collapsed: bool,
  /// Active bottom-bin tab id (`songs`, `presentations`, `media`, ...).
  pub active_bottom_tab: String,
}

/// Background of an extra audience output (M12).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "lowercase")]
pub enum ScreenBackground {
  /// Plain black.
  Black,
  /// Plain green, for a mixer or OBS that cuts out this color.
  Green,
  /// A picture or video from Media.
  Media {
    /// Raw `BackgroundSpec` JSON, as in `EmptyBackground`.
    media: serde_json::Value,
  },
}

/// An extra audience output (M12), stored in `settings.machine.json` under `screens`. The main output keeps the
/// settings it always had. A part that is `None` is the same as on the main output.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScreenSettings {
  /// `output-2`, `output-3` and so on.
  pub id: String,
  /// Name for the operator, for example "Livestream".
  pub name: String,
  /// Whether the output opens and closes with the main one.
  pub enabled: bool,
  /// Id of its display; `None` keeps it a window.
  #[serde(default)]
  pub monitor: Option<String>,
  /// Id of its template.
  #[serde(default)]
  pub template_id: Option<String>,
  /// Its background.
  #[serde(default)]
  pub background: Option<ScreenBackground>,
  /// Its safe-area inset as a percentage.
  #[serde(default)]
  pub safe_area_pct: Option<f64>,
}

impl ScreenSettings {
  /// An output that is switched on, stays a window and looks like the main one.
  #[must_use]
  pub fn new(id: &str, name: &str) -> Self {
    Self {
      id: id.to_string(),
      name: name.to_string(),
      enabled: true,
      monitor: None,
      template_id: None,
      background: None,
      safe_area_pct: None,
    }
  }
}

/// Machine-local settings persisted to `appData/settings.machine.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct MachineSettings {
  /// On-disk schema version.
  pub schema_version: u32,
  /// Portable library folder; `None` means the library lives in appData.
  pub library_folder: Option<String>,
  /// Last opened playlist id; omitted from JSON when unset.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub last_playlist_id: Option<String>,
  /// Monitor id used for the audience output window.
  pub output_monitor: Option<String>,
  /// Monitor id used for the stage display.
  pub stage_monitor: Option<String>,
  /// Monitor id used for the confidence monitor.
  pub confidence_monitor: Option<String>,
  /// The extra audience outputs; omitted from JSON when there are none.
  #[serde(default, skip_serializing_if = "Vec::is_empty")]
  pub screens: Vec<ScreenSettings>,
  /// LAN remote settings.
  pub remote: RemoteSettings,
  /// Length of the remote PIN.
  pub pin_length: u32,
  /// Output safe-area inset as a percentage.
  pub safe_area_pct: f64,
  /// Last window geometry; omitted from JSON when unset.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub window_bounds: Option<WindowBounds>,
  /// Docked workspace layout.
  pub workspace_layout: WorkspaceLayout,
}

/// Template id per content type, stored in `settings.library.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct DefaultTemplates {
  /// Template used for new songs.
  pub song: String,
  /// Template used for scripture slides.
  pub scripture: String,
  /// Template used for presentation slides.
  pub presentation: String,
  /// Template used for media text overlays.
  pub media_text: String,
}

/// Song-empty-slide placement modes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SongEmptySlideMode {
  /// No empty slides.
  None,
  /// Empty slide at the start of the song.
  Start,
  /// Empty slide at the end of the song.
  End,
  /// Empty slides at both ends.
  Both,
}

/// What happens after the last slide of a deck.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum EndOfDeckAction {
  /// Clear the output.
  Clear,
  /// Advance to the next item.
  Advance,
  /// Stop on the last slide.
  Stop,
}

/// Output state shown when the app starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum InitialOutputMode {
  /// Black screen.
  Black,
  /// Logo screen.
  Logo,
}

/// Behaviour of "next" when a playlist item ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CrossItemNext {
  /// Jump to the next playlist item.
  NextItem,
  /// Blank the output first.
  Blank,
}

/// Media list click behaviour.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MediaClickBehavior {
  /// Single click previews, double click shows.
  SinglePreviewDoubleShow,
  /// Single click shows immediately.
  SingleClickShow,
}

/// Whether slide background or media background wins.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum BackgroundPriority {
  /// Slide background wins.
  Slide,
  /// Media background wins.
  Media,
}

/// Colour theme of the control UI.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Theme {
  /// Dark theme.
  Dark,
  /// Light theme.
  Light,
}

/// Background shown when no slide background applies.
///
/// `Media` carries a `BackgroundSpec` that is still a `serde_json::Value` until the
/// background type is ported into `core::types`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "lowercase")]
pub enum EmptyBackground {
  /// Plain black.
  Black,
  /// Logo from the library settings.
  Logo,
  /// A media background spec (kept as raw JSON for now).
  Media {
    /// Raw `BackgroundSpec` JSON.
    media: serde_json::Value,
  },
}

/// Clicker key rejection settings, stored in `settings.library.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ClickerRejection {
  /// Whether rejected clicker keys are filtered.
  pub enabled: bool,
  /// Key names to reject.
  pub keys: Vec<String>,
}

/// Portable library settings persisted to `<library>/settings.library.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LibrarySettings {
  /// On-disk schema version.
  pub schema_version: u32,
  /// Colour theme.
  pub theme: Theme,
  /// Accent colour as `#RRGGBB`.
  pub accent: String,
  /// Media folder override.
  pub media_folder: Option<String>,
  /// Logo media id.
  pub logo_media: Option<String>,
  /// Default template per content type.
  pub default_templates: DefaultTemplates,
  /// Maximum lyric lines per slide.
  pub max_lines_per_slide: u32,
  /// Empty-slide placement for songs.
  pub default_song_empty_slide: SongEmptySlideMode,
  /// Behaviour after the last slide.
  pub end_of_deck_action: EndOfDeckAction,
  /// Output state at startup.
  pub initial_output: InitialOutputMode,
  /// Behaviour of next across playlist items.
  pub cross_item_next: CrossItemNext,
  /// Verses shown per slide.
  pub verses_per_slide: u32,
  /// Whether verse numbers are shown.
  pub show_verse_numbers: bool,
  /// Autosave interval in milliseconds.
  pub autosave_interval_ms: u32,
  /// Number of backups kept.
  pub backup_keep_n: u32,
  /// Whether deleting asks for confirmation.
  pub confirm_on_delete: bool,
  /// Whether the last playlist reopens on startup.
  pub reopen_last_on_startup: bool,
  /// Smallest font size (pt) auto-shrink may reach.
  pub auto_shrink_min_pt: u32,
  /// Media list click behaviour.
  pub media_click_behavior: MediaClickBehavior,
  /// Slide vs media background priority.
  pub background_priority: BackgroundPriority,
  /// Background shown when nothing else applies.
  pub empty_background: EmptyBackground,
  /// Clicker key rejection settings.
  pub clicker_rejection: ClickerRejection,
  /// Optional user-chosen names for built-in timers (`timerId -> name`).
  #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
  pub timer_names: BTreeMap<String, String>,
}

impl Default for RemoteSettings {
  /// Disabled remote on the default port.
  fn default() -> Self {
    Self {
      enabled: false,
      port: DEFAULT_REMOTE_PORT,
    }
  }
}

impl Default for WorkspaceLayout {
  /// Layout matching `DEFAULT_WORKSPACE_LAYOUT` in the TypeScript app.
  fn default() -> Self {
    Self {
      left_column_width_px: 260,
      right_column_width_px: 340,
      library_top_pct: 50.0,
      preview_top_pct: 52.0,
      bottom_bin_height_px: 256,
      media_preview_width_px: Some(220),
      bottom_bin_collapsed: false,
      active_bottom_tab: "songs".to_string(),
    }
  }
}

impl Default for MachineSettings {
  /// Machine defaults matching `DEFAULT_MACHINE_SETTINGS` in the TypeScript app.
  fn default() -> Self {
    Self {
      schema_version: CURRENT_MACHINE_SETTINGS_VERSION,
      library_folder: None,
      last_playlist_id: None,
      output_monitor: None,
      stage_monitor: None,
      confidence_monitor: None,
      screens: Vec::new(),
      remote: RemoteSettings::default(),
      pin_length: 4,
      safe_area_pct: 5.0,
      window_bounds: None,
      workspace_layout: WorkspaceLayout::default(),
    }
  }
}

impl Default for DefaultTemplates {
  /// Template ids matching `DEFAULT_TEMPLATES_MAP` in the TypeScript app.
  fn default() -> Self {
    Self {
      song: "default-song".to_string(),
      scripture: "default-scripture".to_string(),
      presentation: "title-card".to_string(),
      media_text: "lower-third".to_string(),
    }
  }
}

impl Default for EmptyBackground {
  /// Plain black background.
  fn default() -> Self {
    Self::Black
  }
}

impl Default for ClickerRejection {
  /// Rejection disabled with no keys.
  fn default() -> Self {
    Self {
      enabled: false,
      keys: Vec::new(),
    }
  }
}

impl Default for LibrarySettings {
  /// Library defaults matching `DEFAULT_LIBRARY_SETTINGS` in the TypeScript app.
  fn default() -> Self {
    Self {
      schema_version: CURRENT_LIBRARY_SETTINGS_VERSION,
      theme: Theme::Dark,
      accent: DEFAULT_ACCENT.to_string(),
      media_folder: None,
      logo_media: None,
      default_templates: DefaultTemplates::default(),
      max_lines_per_slide: 2,
      default_song_empty_slide: SongEmptySlideMode::Start,
      end_of_deck_action: EndOfDeckAction::Stop,
      initial_output: InitialOutputMode::Black,
      cross_item_next: CrossItemNext::NextItem,
      verses_per_slide: 1,
      show_verse_numbers: true,
      autosave_interval_ms: 1500,
      backup_keep_n: 10,
      confirm_on_delete: true,
      reopen_last_on_startup: true,
      auto_shrink_min_pt: 16,
      media_click_behavior: MediaClickBehavior::SinglePreviewDoubleShow,
      background_priority: BackgroundPriority::Slide,
      empty_background: EmptyBackground::Black,
      clicker_rejection: ClickerRejection::default(),
      timer_names: BTreeMap::new(),
    }
  }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
  use super::*;

  fn sorted_keys(value: &serde_json::Value) -> Vec<String> {
    let mut keys: Vec<String> = value.as_object().unwrap().keys().cloned().collect();
    keys.sort();
    keys
  }

  #[test]
  fn machine_defaults_serialize_with_exact_camel_case_keys() {
    let value = serde_json::to_value(MachineSettings::default()).unwrap();
    assert_eq!(
      sorted_keys(&value),
      vec![
        "confidenceMonitor",
        "libraryFolder",
        "outputMonitor",
        "pinLength",
        "remote",
        "safeAreaPct",
        "schemaVersion",
        "stageMonitor",
        "workspaceLayout",
      ]
    );
    assert_eq!(value["remote"]["port"], 7777);
    assert_eq!(value["pinLength"], 4);
    assert!(value["libraryFolder"].is_null());
  }

  #[test]
  fn library_defaults_serialize_with_exact_camel_case_keys() {
    let value = serde_json::to_value(LibrarySettings::default()).unwrap();
    assert_eq!(
      sorted_keys(&value),
      vec![
        "accent",
        "autoShrinkMinPt",
        "autosaveIntervalMs",
        "backgroundPriority",
        "backupKeepN",
        "clickerRejection",
        "confirmOnDelete",
        "crossItemNext",
        "defaultSongEmptySlide",
        "defaultTemplates",
        "emptyBackground",
        "endOfDeckAction",
        "initialOutput",
        "logoMedia",
        "maxLinesPerSlide",
        "mediaClickBehavior",
        "mediaFolder",
        "reopenLastOnStartup",
        "schemaVersion",
        "showVerseNumbers",
        "theme",
        "versesPerSlide",
      ]
    );
    assert_eq!(value["maxLinesPerSlide"], 2);
    assert_eq!(value["defaultSongEmptySlide"], "start");
    assert_eq!(
      value["emptyBackground"],
      serde_json::json!({"mode": "black"})
    );
    assert_eq!(value["mediaClickBehavior"], "singlePreviewDoubleShow");
    assert_eq!(value["backgroundPriority"], "slide");
    assert_eq!(value["defaultTemplates"]["mediaText"], "lower-third");
    assert_eq!(
      value["clickerRejection"],
      serde_json::json!({"enabled": false, "keys": []})
    );
  }

  #[test]
  fn empty_json_object_deserializes_to_full_defaults() {
    let library: LibrarySettings = serde_json::from_str("{}").unwrap();
    assert_eq!(library, LibrarySettings::default());
    let machine: MachineSettings = serde_json::from_str("{}").unwrap();
    assert_eq!(machine, MachineSettings::default());
  }

  #[test]
  fn screens_are_read_and_written() {
    let text = r#"{"screens":[{"id":"output-2","name":"Livestream","enabled":true,"templateId":"lower-third",
      "background":{"mode":"green"},"safeAreaPct":2.5},{"id":"output-3","name":"Hall","enabled":false}]}"#;
    let machine: MachineSettings = serde_json::from_str(text).unwrap();
    let [stream, hall] = &machine.screens[..] else {
      panic!("{:?}", machine.screens);
    };
    let expected = ScreenSettings {
      template_id: Some("lower-third".to_string()),
      background: Some(ScreenBackground::Green),
      safe_area_pct: Some(2.5),
      ..ScreenSettings::new("output-2", "Livestream")
    };
    assert_eq!(*stream, expected);
    assert_eq!((hall.enabled, &hall.monitor), (false, &None));
    let again: MachineSettings =
      serde_json::from_value(serde_json::to_value(&machine).unwrap()).unwrap();
    assert_eq!(again, machine);
  }

  #[test]
  fn settings_safe_area_default() {
    assert_eq!(MachineSettings::default().safe_area_pct, 5.0);
    let fallback_json = r#"{"schemaVersion":1,"libraryFolder":null,"outputMonitor":null,"stageMonitor":null,"confidenceMonitor":null,"remote":{"enabled":false,"port":7777},"pinLength":4,"safeAreaPct":5,"workspaceLayout":{"leftColumnWidthPx":260,"rightColumnWidthPx":340,"libraryTopPct":50,"previewTopPct":52,"bottomBinHeightPx":256,"mediaPreviewWidthPx":220,"bottomBinCollapsed":false,"activeBottomTab":"songs"}}"#;
    let parsed: MachineSettings = serde_json::from_str(fallback_json).unwrap();
    assert_eq!(parsed, MachineSettings::default());
  }
}
