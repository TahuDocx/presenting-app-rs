//! presenting_ui::state::control::shortcut_dispatch -- Runs a keyboard shortcut action.
//! Layer: ui  Rank: 3 (pure state; `core` types and `core::ports` only; no Slint, services, or std::fs)
//! Invariant: matches React `control-store.ts` `dispatchShortcutAction` (lines 1109-1183).

use presenting_core::group_colors::{TransportDirection, build_flat_deck_slides};
use presenting_core::ports::Backend;
use presenting_core::shortcuts::ShortcutActionId;
use presenting_core::types::{ShowState, TimerKind, TimerState};
use presenting_core::workspace::WindowKind;

use super::ControlState;
use super::timers::TimerConfigPatch;
use crate::state::output::{ClearLayerTarget, PresentSlideOptions, ScreenTarget};

/// True for countdown-like timers (`countdown` or `countdownTo`).
fn is_countdown(timer: &TimerState) -> bool {
  matches!(timer.kind, TimerKind::Countdown | TimerKind::CountdownTo)
}

/// Section number (1 to 9) of a `JumpSectionN` action, else `None`.
fn jump_section_number(action_id: ShortcutActionId) -> Option<usize> {
  use ShortcutActionId as A;
  match action_id {
    A::JumpSection1 => Some(1),
    A::JumpSection2 => Some(2),
    A::JumpSection3 => Some(3),
    A::JumpSection4 => Some(4),
    A::JumpSection5 => Some(5),
    A::JumpSection6 => Some(6),
    A::JumpSection7 => Some(7),
    A::JumpSection8 => Some(8),
    A::JumpSection9 => Some(9),
    _ => None,
  }
}

impl ControlState {
  /// Runs the Control action bound to `action_id` (React `dispatchShortcutAction`).
  pub fn dispatch_shortcut_action(&mut self, be: &dyn Backend, action_id: ShortcutActionId) {
    use ShortcutActionId as A;
    match action_id {
      A::NextSlide => self.step_slide(be, TransportDirection::Next),
      A::PrevSlide => self.step_slide(be, TransportDirection::Prev),
      A::NextGroup => self.step_slide(be, TransportDirection::NextGroup),
      A::PrevGroup => self.step_slide(be, TransportDirection::PrevGroup),
      A::ToggleBlack => self.output.toggle_screen_override(be, ScreenTarget::Black),
      A::ToggleLogo => self.output.toggle_screen_override(be, ScreenTarget::Logo),
      A::ToggleClear => self.output.toggle_clear_hold(be),
      A::ClearAll => {
        // Clear All also releases Black/Logo/Clear holds so the next slide goes straight to program.
        let prev = &self.output.output_state;
        if prev.show_state != ShowState::Program || prev.clear_held == Some(true) {
          self.output.set_output(be, |s| {
            s.show_state = ShowState::Program;
            s.clear_held = Some(false);
          });
        }
        self.output.clear_layer(be, ClearLayerTarget::All);
      }
      A::ToggleBottomBin => self.toggle_bottom_bin(be),
      A::NewSong => self.open_new_song_modal(None),
      A::ToggleOutputWindow => self.toggle_output_window(be, WindowKind::Output),
      A::ToggleStageWindow => self.toggle_output_window(be, WindowKind::Stage),
      A::ToggleConfidenceWindow => self.toggle_output_window(be, WindowKind::Confidence),
      A::ToggleCountdownOverlay => {
        let target = self
          .timers
          .iter()
          .find(|t| t.id == self.selected_timer_id && is_countdown(t))
          .or_else(|| self.timers.iter().find(|t| is_countdown(t)))
          .map(|t| (t.id.clone(), t.show_on_output));
        if let Some((id, show)) = target {
          let patch = TimerConfigPatch {
            show_on_output: Some(!show),
            ..TimerConfigPatch::default()
          };
          self.update_timer_config(be, &id, &patch, self.now_ms);
        }
      }
      A::CountdownStartPause => self.toggle_timer_start_pause(be, None, self.now_ms),
      A::CountdownReset => self.reset_timer_by_id(be, None),
      A::QuickTextSlide => self.open_quick_slide_modal(),
      _ => {
        // jumpSection1..9: Nth section start in deck order; a missing section is a no-op.
        let Some(number) = jump_section_number(action_id) else {
          return;
        };
        let flat_index = build_flat_deck_slides(self.active_deck.as_ref())
          .into_iter()
          .filter(|s| s.is_section_start)
          .nth(number - 1)
          .map(|s| s.flat_index);
        if let Some(index) = flat_index {
          self.present_slide_at(be, index, &PresentSlideOptions::default());
        }
      }
    }
  }
}
