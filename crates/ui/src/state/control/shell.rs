//! presenting_ui::state::control::shell -- Studio mode, view mode, tabs, bottom bin and theme actions.
//! Layer: ui  Rank: 3 (pure state; `core` types and `core::ports` only; no Slint, services, or std::fs)
//! Invariant: matches React `control-store.ts` lines 2927-2996; layout/theme errors report via toasts.

use presenting_core::content::DeckItemKind;
use presenting_core::group_colors::build_flat_deck_slides;
use presenting_core::ports::Backend;
use presenting_core::workspace::{BottomBinTabId, EditModeTarget, InspectorTabId, StudioMode};

use super::{ControlState, ViewMode};

impl ControlState {
  /// Switches top-level studio mode, resolving `edit_mode_target` and `editing_slide_id` for `Edit`.
  pub fn set_mode(&mut self, mode: StudioMode) {
    if mode == StudioMode::Edit {
      let is_presentation = self
        .active_deck
        .as_ref()
        .is_some_and(|deck| deck.kind == DeckItemKind::Presentation);
      if is_presentation && self.active_presentation.is_some() {
        let flat_slides = build_flat_deck_slides(self.active_deck.as_ref());
        let has_existing = self
          .editing_slide_id
          .as_deref()
          .is_some_and(|id| flat_slides.iter().any(|item| item.slide.id == id));
        let selected_slide_id = self
          .selected_slide_index
          .and_then(|idx| flat_slides.get(idx))
          .map(|item| item.slide.id.clone());
        self.mode = mode;
        self.edit_mode_target = EditModeTarget::Slide;
        self.editing_slide_id = if has_existing {
          self.editing_slide_id.clone()
        } else {
          selected_slide_id.or_else(|| flat_slides.first().map(|item| item.slide.id.clone()))
        };
        return;
      }
      self.mode = mode;
      self.edit_mode_target = EditModeTarget::Template;
      return;
    }
    self.mode = mode;
  }

  /// Sets the slides panel layout (`Grid` or `List`).
  pub fn set_view_mode(&mut self, view_mode: ViewMode) {
    self.view_mode = view_mode;
  }

  /// Sets the active inspector tab.
  pub fn set_inspector_tab(&mut self, tab: InspectorTabId) {
    self.inspector_tab = tab;
  }

  /// Sets the library search query string as given without trimming.
  pub fn set_library_search(&mut self, query: &str) {
    self.library_search = query.to_string();
  }

  fn save_workspace_layout(&mut self, be: &dyn Backend, patch: &serde_json::Value) {
    if let Err(err) = self.settings.update_workspace_layout(be, patch) {
      self.toasts.report_app_error(
        be,
        &err,
        Some("Failed to save workspace layout"),
        self.now_ms,
      );
    }
  }

  /// Selects a bottom-bin tab, expands the bottom bin, and persists the layout via `be`.
  pub fn set_bottom_tab(&mut self, be: &dyn Backend, tab: BottomBinTabId) {
    self.save_workspace_layout(
      be,
      &serde_json::json!({ "activeBottomTab": tab, "bottomBinCollapsed": false }),
    );
  }

  /// Toggles whether the bottom bin is collapsed and persists the layout via `be`.
  pub fn toggle_bottom_bin(&mut self, be: &dyn Backend) {
    let current_collapsed = self.settings.machine.workspace_layout.bottom_bin_collapsed;
    self.set_bottom_bin_collapsed(be, !current_collapsed);
  }

  /// Sets whether the bottom bin is collapsed and persists the layout via `be`.
  pub fn set_bottom_bin_collapsed(&mut self, be: &dyn Backend, collapsed: bool) {
    self.save_workspace_layout(be, &serde_json::json!({ "bottomBinCollapsed": collapsed }));
  }

  /// Toggles the library theme (`Dark` / `Light`) and reports save errors via toasts.
  pub fn toggle_theme(&mut self, be: &dyn Backend) {
    if let Err(err) = self.settings.toggle_theme(be) {
      self
        .toasts
        .report_app_error(be, &err, Some("Failed to save theme"), self.now_ms);
    }
  }
}
