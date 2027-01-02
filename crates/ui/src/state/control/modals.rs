//! presenting_ui::state::control::modals -- Settings modal, danger confirmation, and app close prompt.
//! Layer: ui  Rank: 3 (pure state; `core` types and `core::ports` only; no Slint, services, or std::fs)
//! Invariant: matches React `control-store.ts` lines 3026-3034, 3730-3799, 3891-3899; closures return as `DangerAction`.

use presenting_core::ports::Backend;
use presenting_core::screens::second_screen;

use super::{
  BackupWork, ControlState, DangerAction, DangerConfirmRequest, SettingsTabId, TransferWork,
};
use crate::state::toasts::ToastTone;

impl ControlState {
  /// Opens the settings modal on `tab` (defaulting to `General`) and refreshes displays and library lock status.
  pub fn open_settings_modal(&mut self, be: &dyn Backend, tab: Option<SettingsTabId>) {
    self.settings_modal_open = true;
    self.settings_active_tab = tab.unwrap_or(SettingsTabId::General);
    self.load_displays(be);
    self.load_library_lock_status(be);
    if self.settings_active_tab == SettingsTabId::Remote {
      self.load_remote_status(be);
    }
  }

  /// Closes the settings modal and stops clicker detection.
  pub fn close_settings_modal(&mut self) {
    self.settings_modal_open = false;
    self.clicker_detect_active = false;
  }

  /// Sets the active tab inside the settings modal; clicker detection ends outside its own tab.
  pub fn set_settings_active_tab(&mut self, tab: SettingsTabId) {
    self.settings_active_tab = tab;
    if tab != SettingsTabId::Clicker {
      self.clicker_detect_active = false;
    }
  }

  /// Fetches connected displays via `be`, reporting errors as toasts.
  pub fn load_displays(&mut self, be: &dyn Backend) {
    match be.list_displays() {
      Ok(displays) => self.displays = displays,
      Err(err) => {
        self
          .toasts
          .report_app_error(be, &err, Some("Failed to list displays"), self.now_ms);
      }
    }
  }

  /// Fetches library lock status via `be`, reporting errors as toasts.
  pub fn load_library_lock_status(&mut self, be: &dyn Backend) {
    match be.get_library_lock_status() {
      Ok(status) => self.library_lock = status,
      Err(err) => {
        self
          .toasts
          .report_app_error(be, &err, Some("Failed to check library lock"), self.now_ms);
      }
    }
  }

  /// Queues a danger confirmation or returns `Some(action)` immediately when confirmation is disabled and `always_prompt` is false.
  #[must_use]
  pub fn request_danger_confirm(&mut self, request: DangerConfirmRequest) -> Option<DangerAction> {
    let confirm_enabled = self.settings.library.confirm_on_delete;
    if !request.always_prompt && !confirm_enabled {
      return Some(request.action);
    }
    self.pending_confirm = Some(request);
    None
  }

  /// Opens the app-close danger confirmation prompt listing any active output/remote surfaces.
  pub fn request_app_close_prompt(&mut self) {
    if self.backup_busy == Some(BackupWork::Restore)
      || self.transfer_busy == Some(TransferWork::Import)
    {
      // Leaving now would leave half of the archive in the library.
      let detail = Some("Presenting App can be closed when it is done.");
      let title = if self.backup_busy == Some(BackupWork::Restore) {
        "A backup is being restored"
      } else {
        "A transfer archive is being imported"
      };
      self.toasts.push_toast(ToastTone::Info, title, detail);
      return;
    }
    let mut active_surfaces = Vec::new();
    if self.outputs_open.output {
      active_surfaces.push("Audience Output");
    }
    if self.outputs_open.second {
      let screen = second_screen(&self.settings.machine);
      active_surfaces.push(screen.map_or("Audience Output 2", |screen| &screen.name));
    }
    if self.outputs_open.stage {
      active_surfaces.push("Stage Display");
    }
    if self.outputs_open.confidence {
      active_surfaces.push("Confidence Display");
    }
    if self
      .remote_status
      .as_ref()
      .is_some_and(|status| status.running)
    {
      active_surfaces.push("Wireless Remote");
    }
    let description = if active_surfaces.is_empty() {
      "Are you sure you want to close Presenting App?".to_string()
    } else {
      let verb = if active_surfaces.len() == 1 {
        "is"
      } else {
        "are"
      };
      format!(
        "{} {verb} currently active. Closing will end the live session.",
        active_surfaces.join(", ")
      )
    };

    let _ = self.request_danger_confirm(DangerConfirmRequest {
      title: "Close Presenting App?".to_string(),
      description,
      detail: Some(
        "Confirming saves your service plan, creates an automatic backup, and exits cleanly."
          .to_string(),
      ),
      confirm_label: "Close App".to_string(),
      cancel_label: Some("Stay Open".to_string()),
      always_prompt: true,
      action: DangerAction::CloseApp,
    });
  }

  /// Dismisses any pending danger confirmation without running its action.
  pub fn cancel_danger_confirm(&mut self) {
    self.pending_confirm = None;
  }

  /// Takes the pending danger confirmation and returns its action for the caller to execute.
  #[must_use]
  pub fn accept_danger_confirm(&mut self) -> Option<DangerAction> {
    self.pending_confirm.take().map(|request| request.action)
  }
}
