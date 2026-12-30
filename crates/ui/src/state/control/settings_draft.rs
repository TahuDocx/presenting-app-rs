//! presenting_ui::state::control::settings_draft -- Unsaved changes of the Settings dialog (React `SettingsModal.tsx`
//! `machine_draft`, `library_draft`, `commitChanges`).
//! Layer: ui  Rank: 3 (pure state; `core` types and `core::ports` only; no Slint, services, or std::fs)
//! Invariant: nothing is saved before Apply or OK; only settings that differ are sent.

use presenting_core::ports::Backend;
use presenting_core::screens::normalize_screen_name;
use presenting_core::settings::{LibrarySettings, MachineSettings};
use serde_json::{Map, Value, json};

use super::ControlState;

/// Machine settings the dialog can change (the others have their own actions).
const MACHINE_KEYS: [&str; 7] = [
  "outputMonitor",
  "stageMonitor",
  "confidenceMonitor",
  "screens",
  "safeAreaPct",
  "remote",
  "pinLength",
];

/// Library settings the dialog can change.
const LIBRARY_KEYS: [&str; 19] = [
  "theme",
  "mediaFolder",
  "logoMedia",
  "maxLinesPerSlide",
  "defaultSongEmptySlide",
  "endOfDeckAction",
  "initialOutput",
  "crossItemNext",
  "versesPerSlide",
  "showVerseNumbers",
  "autosaveIntervalMs",
  "backupKeepN",
  "confirmOnDelete",
  "reopenLastOnStartup",
  "autoShrinkMinPt",
  "mediaClickBehavior",
  "backgroundPriority",
  "emptyBackground",
  "clickerRejection",
];

/// The settings as the open dialog shows them.
#[derive(Debug, Clone, PartialEq)]
pub struct SettingsDraft {
  /// Settings of this computer.
  pub machine: MachineSettings,
  /// Settings of the library.
  pub library: LibrarySettings,
  /// What was stored when the draft began.
  stored: (MachineSettings, LibrarySettings),
}

/// The values of `keys` that differ between `old` and `new`, as a patch.
fn patch(old: &Value, new: &Value, keys: &[&str]) -> Value {
  let changed = keys.iter().filter(|key| old.get(**key) != new.get(**key));
  let fields = changed.map(|key| {
    let value = new.get(*key).cloned().unwrap_or(Value::Null);
    ((*key).to_string(), value)
  });
  Value::Object(fields.collect::<Map<_, _>>())
}

fn is_empty(patch: &Value) -> bool {
  patch.as_object().is_none_or(Map::is_empty)
}

impl ControlState {
  /// Begin a draft when the dialog opens or the stored settings change; drop it when the dialog closes
  /// (React's effect on `[open, machine, library]`).
  pub fn sync_settings_draft(&mut self) {
    if !self.settings_modal_open {
      self.settings_draft = None;
      return;
    }
    let (machine, library) = (&self.settings.machine, &self.settings.library);
    let is_current = self
      .settings_draft
      .as_ref()
      .is_some_and(|draft| draft.stored.0 == *machine && draft.stored.1 == *library);
    if !is_current {
      self.settings_draft = Some(SettingsDraft {
        machine: machine.clone(),
        library: library.clone(),
        stored: (machine.clone(), library.clone()),
      });
    }
  }

  /// Machine and library patch of the draft. A read-only library takes no changes.
  #[must_use]
  pub fn settings_patches(&self) -> (Value, Value) {
    let Some(draft) = &self.settings_draft else {
      return (json!({}), json!({}));
    };
    let library = if self.library_lock.read_only {
      json!({})
    } else {
      patch(&json!(draft.stored.1), &json!(draft.library), &LIBRARY_KEYS)
    };
    let mut machine = draft.machine.clone();
    for screen in &mut machine.screens {
      screen.name = normalize_screen_name(&screen.name);
      if screen.name.is_empty() {
        screen.name = screen.id.replacen("output-", "Output ", 1);
      }
    }
    let machine = patch(&json!(draft.stored.0), &json!(machine), &MACHINE_KEYS);
    (machine, library)
  }

  /// There is something to save.
  #[must_use]
  pub fn settings_have_changes(&self) -> bool {
    let (machine, library) = self.settings_patches();
    !is_empty(&machine) || !is_empty(&library)
  }

  /// Apply (`closes` false) or OK (`closes` true). A failed save keeps the dialog open.
  pub fn commit_settings(&mut self, be: &dyn Backend, closes: bool) {
    let (machine, library) = self.settings_patches();
    let has_changes = !is_empty(&machine) || !is_empty(&library);
    let is_saved = !has_changes || self.apply_settings_update(be, &machine, &library);
    if is_saved && closes {
      self.close_settings_modal();
    }
  }
}
