//! presenting_ui::state::control::windows -- Output, stage, and confidence window toggles and display assignment.
//! Layer: ui  Rank: 3 (pure state; `core` types and `core::ports` only; no Slint, services, or std::fs)
//! Invariant: matches React `control-store.ts` lines 2997-3024, 3035-3060.

use presenting_core::error::AppResult;
use presenting_core::ports::Backend;
use presenting_core::screens::second_screen;
use presenting_core::settings::MachineSettings;
use presenting_core::workspace::{WindowKind, WindowsOpenPatch};

use super::ControlState;

impl ControlState {
  /// Toggles the requested output, stage, or confidence window via `be`, reporting errors as toasts.
  pub fn toggle_output_window(&mut self, be: &dyn Backend, kind: WindowKind) {
    let label = match kind {
      WindowKind::Output => "Output",
      WindowKind::Second => second_screen(&self.settings.machine).map_or("second", |s| &s.name),
      WindowKind::Stage => "Stage",
      WindowKind::Confidence => "Confidence",
    };
    let fallback = format!("Failed to toggle the {label} window");
    match be.toggle_window(kind) {
      Ok(patch) => self.handle_windows_state(patch),
      Err(err) => {
        self
          .toasts
          .report_app_error(be, &err, Some(&fallback), self.now_ms);
      }
    }
  }

  /// Merges non-empty flags from `patch` into `outputs_open`.
  pub fn handle_windows_state(&mut self, patch: WindowsOpenPatch) {
    if let Some(output) = patch.output {
      self.outputs_open.output = output;
    }
    if let Some(second) = patch.second {
      self.outputs_open.second = second;
    }
    if let Some(stage) = patch.stage {
      self.outputs_open.stage = stage;
    }
    if let Some(confidence) = patch.confidence {
      self.outputs_open.confidence = confidence;
    }
  }

  /// Assigns the audience output display via `be` and replaces machine settings on success.
  pub fn set_output_display(&mut self, be: &dyn Backend, display_id: Option<&str>) {
    let result = be.set_output_display(display_id);
    self.apply_display_result(be, result, "Failed to set the Output display");
  }

  /// Assigns the stage display via `be` and replaces machine settings on success.
  pub fn set_stage_display(&mut self, be: &dyn Backend, display_id: Option<&str>) {
    let result = be.set_stage_display(display_id);
    self.apply_display_result(be, result, "Failed to set the Stage display");
  }

  /// Assigns the confidence display via `be` and replaces machine settings on success.
  pub fn set_confidence_display(&mut self, be: &dyn Backend, display_id: Option<&str>) {
    let result = be.set_confidence_display(display_id);
    self.apply_display_result(be, result, "Failed to set the Confidence display");
  }

  fn apply_display_result(
    &mut self,
    be: &dyn Backend,
    result: AppResult<MachineSettings>,
    fallback: &str,
  ) {
    match result {
      Ok(machine) => self.settings.machine = machine,
      Err(err) => {
        self
          .toasts
          .report_app_error(be, &err, Some(fallback), self.now_ms);
      }
    }
  }
}
