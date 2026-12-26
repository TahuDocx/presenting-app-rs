//! presenting_ui::state::settings -- Control-window machine and library settings state.
//! Layer: ui  Rank: 3 (pure state; `core` types and `core::ports` only; no Slint, services, or std::fs)
//! Invariant: patches merge optimistically into local state before calling `SettingsPort`, and failures record `last_error` without reverting local state.

use presenting_core::error::{AppError, AppErrorCode, AppResult};
use presenting_core::ports::settings::SettingsPort;
use presenting_core::settings::{LibrarySettings, MachineSettings, Theme, WorkspaceLayout};
use presenting_core::workspace::Settings;

const MACHINE_NESTED_KEYS: &[&str] = &["remote", "workspaceLayout"];
const LIBRARY_NESTED_KEYS: &[&str] = &["defaultTemplates"];

/// Control-window state holding machine-local and portable library settings.
#[derive(Debug, Default)]
pub struct SettingsState {
  /// Machine-local settings.
  pub machine: MachineSettings,
  /// Portable library settings.
  pub library: LibrarySettings,
  /// Whether settings have been loaded at least once.
  pub loaded: bool,
  /// Whether a load operation is currently in progress.
  pub loading: bool,
  /// Most recent error from loading or saving settings, cleared on success.
  pub last_error: Option<AppError>,
}

impl SettingsState {
  /// Creates a new `SettingsState` initialized with default machine and library settings.
  #[must_use]
  pub fn new() -> Self {
    Self::default()
  }

  /// Loads machine and library settings from `be`.
  ///
  /// # Errors
  /// Returns an error if `SettingsPort::get_settings` fails; records it in `last_error`.
  pub fn load_settings(&mut self, be: &dyn SettingsPort) -> AppResult<Settings> {
    self.loading = true;
    match be.get_settings() {
      Ok(settings) => {
        self.machine = settings.machine.clone();
        self.library = settings.library.clone();
        self.loaded = true;
        self.loading = false;
        self.last_error = None;
        Ok(settings)
      }
      Err(err) => {
        self.loading = false;
        self.last_error = Some(err.clone());
        Err(err)
      }
    }
  }

  /// Optimistically merges `patch` into `machine` settings and saves via `be`.
  ///
  /// # Errors
  /// Returns an error if `SettingsPort::save_machine_settings` fails; records it in `last_error`.
  pub fn update_machine_settings(
    &mut self,
    be: &dyn SettingsPort,
    patch: &serde_json::Value,
  ) -> AppResult<MachineSettings> {
    if let Ok(base) = serde_json::to_value(&self.machine) {
      let merged = merge_json_object(base, patch, MACHINE_NESTED_KEYS);
      if let Ok(next) = serde_json::from_value::<MachineSettings>(merged) {
        self.machine = next;
      }
    }
    match be.save_machine_settings(patch) {
      Ok(saved) => {
        self.last_error = None;
        Ok(saved)
      }
      Err(err) => {
        self.last_error = Some(err.clone());
        Err(err)
      }
    }
  }

  /// Optimistically merges `patch` into `library` settings and saves via `be`.
  ///
  /// # Errors
  /// Returns an error if `SettingsPort::save_library_settings` fails; records it in `last_error`.
  pub fn update_library_settings(
    &mut self,
    be: &dyn SettingsPort,
    patch: &serde_json::Value,
  ) -> AppResult<LibrarySettings> {
    if let Ok(base) = serde_json::to_value(&self.library) {
      let merged = merge_json_object(base, patch, LIBRARY_NESTED_KEYS);
      if let Ok(next) = serde_json::from_value::<LibrarySettings>(merged) {
        self.library = next;
      }
    }
    match be.save_library_settings(patch) {
      Ok(saved) => {
        self.last_error = None;
        Ok(saved)
      }
      Err(err) => {
        self.last_error = Some(err.clone());
        Err(err)
      }
    }
  }

  /// Merges `patch` into `machine.workspace_layout`, clamps via `clamp_workspace_layout`, and saves via `be`.
  ///
  /// # Errors
  /// Returns an error if serialization fails or `SettingsPort::save_machine_settings` fails; records it in `last_error`.
  pub fn update_workspace_layout(
    &mut self,
    be: &dyn SettingsPort,
    patch: &serde_json::Value,
  ) -> AppResult<MachineSettings> {
    let layout = serde_json::to_value(&self.machine.workspace_layout)
      .ok()
      .map(|base| merge_json_object(base, patch, &[]))
      .and_then(|merged| serde_json::from_value::<WorkspaceLayout>(merged).ok())
      .unwrap_or_else(|| self.machine.workspace_layout.clone());
    let clamped = crate::resize::clamp_workspace_layout(&layout);
    let clamped_value = serde_json::to_value(&clamped).map_err(|err| {
      let app_err = AppError::new(
        AppErrorCode::Internal,
        format!("Failed to serialize workspace layout: {err}"),
      );
      self.last_error = Some(app_err.clone());
      app_err
    })?;
    let machine_patch = serde_json::json!({ "workspaceLayout": clamped_value });
    self.update_machine_settings(be, &machine_patch)
  }

  /// Toggles `library.theme` between `Dark` and `Light` and saves via `be`.
  ///
  /// # Errors
  /// Returns an error if `SettingsPort::save_library_settings` fails; records it in `last_error`.
  pub fn toggle_theme(&mut self, be: &dyn SettingsPort) -> AppResult<LibrarySettings> {
    let next_theme = match self.library.theme {
      Theme::Dark => Theme::Light,
      Theme::Light => Theme::Dark,
    };
    let patch = serde_json::json!({ "theme": next_theme });
    self.update_library_settings(be, &patch)
  }

  /// Resets settings state back to defaults with `loaded = false`, `loading = false`, and `last_error = None`.
  pub fn reset(&mut self) {
    *self = Self::default();
  }
}

fn merge_json_object(
  mut base: serde_json::Value,
  patch: &serde_json::Value,
  nested_keys: &[&str],
) -> serde_json::Value {
  let (Some(base_obj), Some(patch_obj)) = (base.as_object_mut(), patch.as_object()) else {
    return base;
  };

  for (key, val) in patch_obj {
    if nested_keys.contains(&key.as_str())
      && let (Some(sub_patch), Some(serde_json::Value::Object(sub_base))) =
        (val.as_object(), base_obj.get_mut(key))
    {
      for (sub_key, sub_val) in sub_patch {
        sub_base.insert(sub_key.clone(), sub_val.clone());
      }
      continue;
    }
    base_obj.insert(key.clone(), val.clone());
  }

  base
}
