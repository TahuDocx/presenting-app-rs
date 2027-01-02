//! presenting_ui::state::control::settings_lock -- apply a settings modal save (React `applySettingsUpdate`).
//! Layer: ui  Rank: 3 (pure state; `core` types and `core::ports` only; no Slint, services, or std::fs)
//! Invariant: matches React `control-store.ts` lines 3811-3900; machine patch first, then library patch.

use presenting_core::group_colors::build_flat_deck_slides;
use presenting_core::lock::LibraryLockStatus;
use presenting_core::lyrics::{SongToDeckOptions, song_to_deck_item};
use presenting_core::ports::Backend;
use presenting_core::service_plan::find_next_presentable_service_item;
use presenting_core::settings::{
  BackgroundPriority as SettingsPriority, InitialOutputMode as SettingsMode,
};
use presenting_core::types::{
  BackgroundPriority, InitialOutputMode, resolve_empty_background, resolve_logo_media,
};

use super::ControlState;
use super::live_deck::build_cross_item_next_preview;

/// A patch is "present" when it is a non-empty JSON object.
fn has_keys(patch: &serde_json::Value) -> bool {
  patch.as_object().is_some_and(|o| !o.is_empty())
}

/// React `patch.key !== undefined`: the key exists, even as JSON `null`.
fn has_key(patch: &serde_json::Value, key: &str) -> bool {
  patch.get(key).is_some()
}

impl ControlState {
  /// React `applySettingsUpdate`; patches are JSON objects keyed like the React `Partial<..>` (camelCase).
  pub fn apply_settings_update(
    &mut self,
    be: &dyn Backend,
    machine_patch: &serde_json::Value,
    library_patch: &serde_json::Value,
  ) -> bool {
    if has_keys(machine_patch) {
      let was_second_on = self.second_output().is_some();
      let saved = match self.settings.update_machine_settings(be, machine_patch) {
        Ok(saved) => saved,
        Err(e) => {
          self.toasts.report_app_error(
            be,
            &e,
            Some("Failed to save computer settings"),
            self.now_ms,
          );
          return false;
        }
      };
      if has_key(machine_patch, "safeAreaPct") {
        self.output.set_safe_area_pct(be, saved.safe_area_pct);
      }
      if has_key(machine_patch, "screens") {
        self.follow_second_output(be, was_second_on);
      }
      if has_key(machine_patch, "outputMonitor") {
        let id = machine_patch["outputMonitor"].as_str();
        self.set_output_display(be, id);
      }
      if has_key(machine_patch, "stageMonitor") {
        let id = machine_patch["stageMonitor"].as_str();
        self.set_stage_display(be, id);
      }
      if has_key(machine_patch, "confidenceMonitor") {
        let id = machine_patch["confidenceMonitor"].as_str();
        self.set_confidence_display(be, id);
      }
      if has_key(machine_patch, "remote") || has_key(machine_patch, "pinLength") {
        self.load_remote_status(be);
      }
    }

    if has_keys(library_patch) {
      if let Err(e) = self.settings.update_library_settings(be, library_patch) {
        self
          .toasts
          .report_app_error(be, &e, Some("Failed to save library settings"), self.now_ms);
        return false;
      }
      let lib = self.settings.library.clone();
      if has_key(library_patch, "backgroundPriority") {
        let priority = match lib.background_priority {
          SettingsPriority::Slide => BackgroundPriority::Slide,
          SettingsPriority::Media => BackgroundPriority::Media,
        };
        self.output.set_background_priority(be, priority);
      }
      if has_key(library_patch, "emptyBackground") || has_key(library_patch, "logoMedia") {
        self.output.set_empty_background(
          be,
          resolve_empty_background(&lib.empty_background, lib.logo_media.as_deref()),
        );
        self
          .output
          .set_logo_media(be, resolve_logo_media(lib.logo_media.as_deref()));
      }
      if has_key(library_patch, "initialOutput")
        && self.output.output_state.idle_output != Some(None)
      {
        let mode = match lib.initial_output {
          SettingsMode::Black => InitialOutputMode::Black,
          SettingsMode::Logo => InitialOutputMode::Logo,
        };
        self.output.set_idle_output(be, Some(mode));
      }
      if has_key(library_patch, "defaultSongEmptySlide")
        && let Some(song) = self.active_song.as_ref()
      {
        let options = SongToDeckOptions {
          empty_slide: Some(lib.default_song_empty_slide),
        };
        self.active_deck = Some(song_to_deck_item(song, &options));
      }
      if has_key(library_patch, "mediaFolder") {
        self.load_media(be);
      }
      if has_key(library_patch, "crossItemNext")
        && let Some(idx) = self.active_slide_index
      {
        let slides = build_flat_deck_slides(self.active_deck.as_ref());
        let next_item = self.active_playlist.as_ref().and_then(|p| {
          find_next_presentable_service_item(&p.items, self.active_service_item_id.as_deref())
        });
        let (next_preview, next_item_title) =
          build_cross_item_next_preview(&slides, idx, lib.cross_item_next, next_item);
        self.output.set_output(be, |s| {
          s.next_preview = next_preview;
          s.next_item_title = next_item_title;
        });
      }
    }

    self.status_message = "Settings saved".to_string();
    true
  }

  /// React `handleLibraryLockChanged`: stores the pushed lock status.
  pub fn handle_library_lock_changed(&mut self, status: LibraryLockStatus) {
    self.library_lock = status;
  }

  /// React `overrideLibraryLock`; returns `true` when the override succeeded.
  pub fn override_library_lock(&mut self, be: &dyn Backend) -> bool {
    match be.override_library_lock() {
      Ok(status) => {
        self.library_lock = status;
        self.status_message = "Library lock overridden \u{2014} editing enabled".to_string();
        true
      }
      Err(e) => {
        self
          .toasts
          .report_app_error(be, &e, Some("Failed to override library lock"), self.now_ms);
        false
      }
    }
  }

  /// Relocates the active library folder, resets the live song/deck, and reloads every library list
  /// (`control-store.ts` `relocateLibraryFolder`); returns `true` on success.
  pub fn relocate_library_folder(
    &mut self,
    be: &dyn Backend,
    library_folder: Option<&str>,
  ) -> bool {
    let result = match be.relocate_library_folder(library_folder) {
      Ok(result) => result,
      Err(err) => {
        self.toasts.report_app_error(
          be,
          &err,
          Some("Failed to relocate library folder"),
          self.now_ms,
        );
        return false;
      }
    };
    self.settings.machine = result.machine;
    self.settings.library = result.library;
    self.library_lock = result.lock_status;
    self.active_song = None;
    self.active_song_slug = None;
    self.active_deck = None;
    self.active_slide_index = None;
    self.selected_slide_index = None;
    self.status_message = format!("Library folder set to {}", result.library_dir);
    self.load_shortcuts(be);
    self.load_section_types(be);
    self.load_songs(be);
    self.load_media(be);
    self.load_playlists(be);
    self.load_templates(be);
    self.load_messages(be);
    true
  }

  /// React `loadFontCatalog`; failures are silent.
  pub fn load_font_catalog(&mut self, be: &dyn Backend) {
    if let Ok(catalog) = be.list_fonts() {
      self.font_catalog = catalog;
    }
  }

  /// Shows the "clicker key ignored" badge and arms its 1800 ms timeout (`clicker_flash_until_ms = Some(now_ms + CLICKER_FLASH_MS)`).
  pub fn flash_clicker_ignored(&mut self, now_ms: i64) {
    self.clicker_ignored_visible = true;
    self.clicker_ignored_count += 1;
    self.clicker_flash_until_ms = Some(now_ms + CLICKER_FLASH_MS);
  }

  /// Hides the badge once `now_ms >= clicker_flash_until_ms`; no-op when no timeout is armed.
  pub fn tick_clicker_flash(&mut self, now_ms: i64) {
    if let Some(until) = self.clicker_flash_until_ms
      && now_ms >= until
    {
      self.clicker_ignored_visible = false;
      self.clicker_flash_until_ms = None;
    }
  }

  /// React `setClickerDetectActive`.
  pub fn set_clicker_detect_active(&mut self, active: bool) {
    self.clicker_detect_active = active;
  }
}

/// Duration the clicker "ignored" badge stays visible (React `setTimeout` literal).
pub const CLICKER_FLASH_MS: i64 = 1800;
