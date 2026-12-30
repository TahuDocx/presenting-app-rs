//! presenting_ui::state::control::init_shortcuts -- Shortcuts, section types, logo media, and last shortcut.
//! Layer: ui  Rank: 3 (pure state; `core` types and `core::ports` only; no Slint, services, or std::fs)
//! Invariant: matches React `control-store.ts` lines 1068-1101, 1185-1214, 3532-3535; errors report via toasts.

use presenting_core::group_colors::SectionTypeDef;
use presenting_core::ports::Backend;
use presenting_core::settings;
use presenting_core::shortcuts::{
  ShortcutArrowPreset, ShortcutsConfig, apply_arrow_preset_to_shortcuts,
};
use presenting_core::timer_names::apply_timer_names;
use presenting_core::timers::create_default_timers;
use presenting_core::types::{self, resolve_empty_background, resolve_logo_media};
use serde_json::json;

use super::ControlState;

impl ControlState {
  /// Runs React `initializeStudio`: settings, output defaults, every loader in order, timer names,
  /// remote status, the crash-recovery session (reopening its playlist) and `has_checked_recovery`.
  ///
  /// # Side Effects
  /// Calls every loader port on `be`, updates the output store, and reports load errors as toasts.
  pub fn initialize_studio(&mut self, be: &dyn Backend) {
    if let Err(err) = self.settings.load_settings(be) {
      self
        .toasts
        .report_app_error(be, &err, Some("Failed to load settings"), self.now_ms);
    }

    let library = self.settings.library.clone();
    let machine = self.settings.machine.clone();
    self.output.set_empty_background(
      be,
      resolve_empty_background(&library.empty_background, library.logo_media.as_deref()),
    );
    self
      .output
      .set_logo_media(be, resolve_logo_media(library.logo_media.as_deref()));
    let priority = match library.background_priority {
      settings::BackgroundPriority::Slide => types::BackgroundPriority::Slide,
      settings::BackgroundPriority::Media => types::BackgroundPriority::Media,
    };
    self.output.set_background_priority(be, priority);
    self.output.set_safe_area_pct(be, machine.safe_area_pct);
    if self.output.output_state.idle_output != Some(None) {
      let mode = match library.initial_output {
        settings::InitialOutputMode::Black => types::InitialOutputMode::Black,
        settings::InitialOutputMode::Logo => types::InitialOutputMode::Logo,
      };
      self.output.set_idle_output(be, Some(mode));
    }

    self.load_shortcuts(be);
    self.load_section_types(be);
    self.load_songs(be);
    self.load_presentations(be);
    self.load_media(be);
    self.load_templates(be);
    // Read the crash snapshot first so `load_playlists` opens its playlist.
    if let Ok(Some(snapshot)) = be.get_recovery_session() {
      self.recovery_snapshot = Some(snapshot);
    }
    self.load_playlists(be);
    self.load_displays(be);
    self.timers = apply_timer_names(&self.timers, &create_default_timers(), &library.timer_names);
    if self.output.output_state.timers.is_empty() {
      self.output.set_timers(be, self.timers.clone());
    }
    self.load_stage_layouts(be);
    self.load_messages(be);
    self.load_library_lock_status(be);
    self.load_remote_status(be);
    self.load_font_catalog(be);

    // Recovery opens its playlist even when reopen-last-on-startup is off.
    let wanted = self
      .recovery_snapshot
      .as_ref()
      .and_then(|snapshot| snapshot.active_playlist_id.clone())
      .filter(|id| !id.is_empty());
    if let Some(id) = wanted {
      let listed = self
        .playlists
        .iter()
        .any(|summary| summary.id == id && summary.corrupt != Some(true));
      let active = self
        .active_playlist
        .as_ref()
        .is_some_and(|playlist| playlist.id == id);
      if listed && !active {
        self.open_playlist(be, &id);
      }
    }
    self.has_checked_recovery = true;
  }

  /// Loads keyboard shortcuts from `be`; errors report via toast.
  pub fn load_shortcuts(&mut self, be: &dyn Backend) {
    match be.get_shortcuts() {
      Err(err) => {
        self.toasts.report_app_error(
          be,
          &err,
          Some("Failed to load keyboard shortcuts"),
          self.now_ms,
        );
      }
      Ok(config) => self.shortcuts = config,
    }
  }

  /// Saves `config` keyboard shortcuts via `be`; errors report via toast.
  pub fn save_shortcuts(&mut self, be: &dyn Backend, config: &ShortcutsConfig) {
    match be.save_shortcuts(config) {
      Err(err) => {
        self.toasts.report_app_error(
          be,
          &err,
          Some("Failed to save keyboard shortcuts"),
          self.now_ms,
        );
      }
      Ok(saved) => self.shortcuts = saved,
    }
  }

  /// Applies `preset` to the current shortcuts and saves via `be`.
  pub fn set_shortcut_arrow_preset(&mut self, be: &dyn Backend, preset: ShortcutArrowPreset) {
    let next = apply_arrow_preset_to_shortcuts(&self.shortcuts, preset);
    self.save_shortcuts(be, &next);
  }

  /// Resets keyboard shortcuts to defaults (`LeftRight` arrow preset) via `be`; errors report via toast.
  pub fn reset_shortcuts(&mut self, be: &dyn Backend) {
    match be.reset_shortcuts(Some(ShortcutArrowPreset::LeftRight)) {
      Err(err) => {
        self.toasts.report_app_error(
          be,
          &err,
          Some("Failed to reset keyboard shortcuts"),
          self.now_ms,
        );
      }
      Ok(config) => self.shortcuts = config,
    }
  }

  /// Opens or closes the keyboard shortcuts modal.
  pub fn set_shortcuts_modal_open(&mut self, open: bool) {
    self.shortcuts_modal_open = open;
  }

  /// Records the most recently triggered shortcut string for display.
  pub fn set_last_shortcut(&mut self, shortcut: &str) {
    self.last_shortcut = shortcut.to_string();
  }

  /// Loads section type definitions from `be`; errors report via toast.
  pub fn load_section_types(&mut self, be: &dyn Backend) {
    match be.get_section_types() {
      Err(err) => {
        self
          .toasts
          .report_app_error(be, &err, Some("Failed to load section types"), self.now_ms);
      }
      Ok(types) => self.section_types = types,
    }
  }

  /// Saves `types` section type definitions via `be`; errors report via toast.
  pub fn save_section_types(&mut self, be: &dyn Backend, types: &[SectionTypeDef]) {
    match be.save_section_types(types) {
      Err(err) => {
        self
          .toasts
          .report_app_error(be, &err, Some("Failed to save section types"), self.now_ms);
      }
      Ok(saved) => self.section_types = saved,
    }
  }

  /// Persists `logo_media` to library settings and updates output `logo_media` and `empty_background`.
  pub fn set_logo_media(&mut self, be: &dyn Backend, logo_media: Option<&str>) {
    let patch = json!({ "logoMedia": logo_media });
    if let Err(err) = self.settings.update_library_settings(be, &patch) {
      self
        .toasts
        .report_app_error(be, &err, Some("Failed to save logo media"), self.now_ms);
      return;
    }
    self
      .output
      .set_logo_media(be, resolve_logo_media(logo_media));
    self.output.set_empty_background(
      be,
      resolve_empty_background(&self.settings.library.empty_background, logo_media),
    );
    self.status_message = if logo_media.is_some_and(|value| !value.is_empty()) {
      "Logo media set"
    } else {
      "Logo media cleared"
    }
    .to_string();
  }
}
