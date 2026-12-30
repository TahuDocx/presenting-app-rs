//! presenting_ui::state::control::outputs -- The second audience output beside the main one (M12).
//! Layer: ui  Rank: 3 (pure state; `core` types and `core::ports` only; no Slint, services, or std::fs)
//! Invariant: the look in the output state follows the settings, the templates and the media list.

use presenting_core::media::MediaItem;
use presenting_core::ports::Backend;
use presenting_core::screens::{MAIN_SCREEN_ID, SECOND_SCREEN_ID, look_of_screen, second_screen};
use presenting_core::settings::{ScreenBackground, ScreenSettings};
use presenting_core::workspace::WindowKind;
use serde_json::json;

use super::ControlState;
use crate::state::toasts::ToastTone;

/// Whether a background from Media is not in the list any more, or its file is gone.
fn is_background_missing(screen: &ScreenSettings, items: &[MediaItem]) -> bool {
  let Some(ScreenBackground::Media { media }) = &screen.background else {
    return false;
  };
  let src = media.get("src").and_then(serde_json::Value::as_str);
  let item = items
    .iter()
    .find(|item| Some(item.media_url.as_str()) == src);
  item.is_none_or(|item| item.missing_on_disk)
}

impl ControlState {
  /// The second output, while it is switched on.
  #[must_use]
  pub fn second_output(&self) -> Option<&ScreenSettings> {
    second_screen(&self.settings.machine).filter(|screen| screen.enabled)
  }

  /// True while an audience output is open: the state of the `Output` button.
  #[must_use]
  pub fn is_output_open(&self) -> bool {
    self.outputs_open.output || self.outputs_open.second
  }

  /// Close all audience outputs, or open every one that is switched on when none is open.
  pub fn toggle_outputs(&mut self, be: &dyn Backend) {
    let open = self.outputs_open;
    let (toggles_second, toggles_main) = if self.is_output_open() {
      (open.second, open.output)
    } else {
      (self.second_output().is_some(), true)
    };
    // The second one first: the main one keeps off the display chosen for it.
    if toggles_second {
      self.toggle_output_window(be, WindowKind::Second);
    }
    if toggles_main {
      self.toggle_output_window(be, WindowKind::Output);
    }
  }

  /// After the settings changed: close the second output when it is off now, and open it beside the main one
  /// when it has just been switched on. `was_on` is how it was before.
  pub(super) fn follow_second_output(&mut self, be: &dyn Backend, was_on: bool) {
    let is_on = self.second_output().is_some();
    let open = self.outputs_open;
    let opens = is_on && !was_on && open.output && !open.second;
    if opens || !is_on && open.second {
      self.toggle_output_window(be, WindowKind::Second);
    }
  }

  /// Save the display of the second output; `None` makes it a window.
  pub fn set_second_display(&mut self, be: &dyn Backend, display_id: Option<&str>) {
    let mut screens = self.settings.machine.screens.clone();
    for screen in &mut screens {
      if screen.id == SECOND_SCREEN_ID {
        screen.monitor = display_id.map(str::to_string);
      }
    }
    self.apply_settings_update(be, &json!({ "screens": screens }), &json!({}));
  }

  /// Id of the output that the Live Preview shows.
  #[must_use]
  pub fn preview_screen(&self) -> &'static str {
    if self.preview_shows_second && self.second_output().is_some() {
      SECOND_SCREEN_ID
    } else {
      MAIN_SCREEN_ID
    }
  }

  /// Bring the look of the second output in the output state up to date. A template or a background that no
  /// longer exists counts as the one of the main output, with one warning.
  pub fn sync_screen_look(&mut self, be: &dyn Backend) {
    let mut missing = Vec::new();
    let looks = self.second_output().cloned().map(|mut screen| {
      let mut look = look_of_screen(&screen, &self.templates);
      if screen.template_id.is_some() && look.template.is_none() {
        missing.push("template");
      }
      if is_background_missing(&screen, &self.media_items) {
        missing.push("background");
        look.background = None;
      }
      if !missing.is_empty() && missing != self.missing_look {
        let title = format!("{} looks like the main output", screen.name);
        let detail = match missing[..] {
          [part] => format!("Its {part} no longer exists."),
          _ => "Its template and its background no longer exist.".to_string(),
        };
        self
          .toasts
          .push_toast(ToastTone::Warning, &title, Some(&detail));
      }
      [(std::mem::take(&mut screen.id), look)].into()
    });
    self.missing_look = missing;
    if self.output.output_state.screen_overrides != looks {
      self
        .output
        .set_output(be, |state| state.screen_overrides = looks);
    }
  }
}
