//! app::backend::settings -- Settings, section types, shortcuts, saved messages and the output state mirror.
//! Layer: app  Rank: 4 (services::{settings, section_types, shortcuts, messages})
//! Invariant: saved library defaults that change the output are pushed with `rev + 1`.

use std::borrow::Cow;

use presenting_core::error::AppResult;
use presenting_core::group_colors::SectionTypeDef;
use presenting_core::messages::SavedMessage;
use presenting_core::ports::messages::MessagesPort;
use presenting_core::ports::output::OutputPort;
use presenting_core::ports::settings::SettingsPort;
use presenting_core::settings::{LibrarySettings, MachineSettings};
use presenting_core::shortcuts::{ShortcutArrowPreset, ShortcutsConfig};
use presenting_core::types::{OutputState, resolve_empty_background};
use presenting_core::workspace::{Settings, WindowKind};
use presenting_services::settings::update_library_settings;
use presenting_services::{messages, section_types, shortcuts};

use super::{AppBackend, output_priority};

impl SettingsPort for AppBackend {
  fn get_settings(&self) -> AppResult<Settings> {
    let state = self.core.state();
    Ok(Settings {
      machine: state.machine.clone(),
      library: state.library.clone(),
    })
  }

  fn save_machine_settings(&self, patch: &serde_json::Value) -> AppResult<MachineSettings> {
    let before = self.monitor_of(WindowKind::Second);
    let machine = self.patch_machine(patch)?;
    self.sync_remote(&machine);
    if self.monitor_of(WindowKind::Second) != before {
      self.place_windows();
    }
    Ok(machine)
  }

  fn save_library_settings(&self, patch: &serde_json::Value) -> AppResult<LibrarySettings> {
    let paths = self.writable_paths()?;
    let current = self.core.state().library.clone();
    let library = update_library_settings(&paths, &current, patch)?;
    let empty = resolve_empty_background(&library.empty_background, library.logo_media.as_deref());
    let priority = output_priority(library.background_priority);

    let mut state = self.core.state();
    state.library = library.clone();
    let mut output = state.output.clone();
    drop(state);
    if output.empty_background != empty || output.background_priority != priority {
      output.empty_background = empty;
      output.background_priority = priority;
      output.rev += 1;
      self.broadcast_output(&output)?;
    }
    Ok(library)
  }

  fn get_section_types(&self) -> AppResult<Vec<SectionTypeDef>> {
    section_types::load_section_types(&self.paths())
  }

  fn save_section_types(&self, types: &[SectionTypeDef]) -> AppResult<Vec<SectionTypeDef>> {
    section_types::save_section_types(&self.writable_paths()?, types)
  }

  fn get_shortcuts(&self) -> AppResult<ShortcutsConfig> {
    shortcuts::load_shortcuts(&self.paths())
  }

  fn save_shortcuts(&self, config: &ShortcutsConfig) -> AppResult<ShortcutsConfig> {
    shortcuts::save_shortcuts(&self.writable_paths()?, config)
  }

  fn reset_shortcuts(&self, preset: Option<ShortcutArrowPreset>) -> AppResult<ShortcutsConfig> {
    shortcuts::reset_shortcuts(&self.writable_paths()?, preset.unwrap_or_default())
  }
}

impl MessagesPort for AppBackend {
  fn list_messages(&self) -> AppResult<Vec<SavedMessage>> {
    messages::load_messages(&self.paths())
  }

  fn save_messages(&self, list: &[SavedMessage]) -> AppResult<Vec<SavedMessage>> {
    messages::save_messages(&self.writable_paths()?, list)
  }
}

/// `state` without the looks of the outputs: phones show only the slide, and a look holds a whole template.
fn for_phones(state: &OutputState) -> Cow<'_, OutputState> {
  if state.screen_overrides.is_none() {
    return Cow::Borrowed(state);
  }
  Cow::Owned(OutputState {
    screen_overrides: None,
    ..state.clone()
  })
}

impl OutputPort for AppBackend {
  fn broadcast_output(&self, state: &OutputState) -> AppResult<OutputState> {
    self.core.state().output = state.clone();
    self.remote().broadcast_state(&for_phones(state));
    Ok(state.clone())
  }

  fn get_output_state(&self) -> AppResult<OutputState> {
    Ok(self.core.state().output.clone())
  }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
  use presenting_core::types::{BackgroundPriority, create_initial_output_state};

  use super::*;

  #[test]
  fn phones_get_no_looks_of_the_outputs() {
    let plain = create_initial_output_state(BackgroundPriority::Slide, None, None, None, 0.0);
    let state = OutputState {
      screen_overrides: Some([].into()),
      ..plain.clone()
    };
    assert_eq!(*for_phones(&state), plain);
    assert!(matches!(for_phones(&plain), Cow::Borrowed(_)));
  }
}
