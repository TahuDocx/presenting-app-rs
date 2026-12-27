//! ui::bind::shortcuts_dialog -- the Keyboard Shortcuts dialog (React `ShortcutsModal.tsx`,
//! `ShortcutEditorBody.tsx`).
//! Layer: ui  Rank: 4 (see `ui::bind`)
//! Invariant: while an action waits for its key, no key reaches a control or a shortcut.

use std::cell::RefCell;
use std::rc::Rc;

use presenting_core::shortcuts::{
  SHORTCUT_ACTION_IDS, ShortcutActionId, ShortcutArrowPreset, ShortcutGroup, ShortcutsConfig,
  assign_shortcut_binding, format_shortcut_label, parse_keyboard_event_to_shortcut,
  remove_shortcut_binding, shortcut_action_meta,
};
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};

use super::Studio;
use crate::shortcuts::{KeyChord, chord_to_event};
use crate::state::control::{ControlState, DangerAction, DangerConfirmRequest};
use crate::{ControlWindow, ShortcutRow, ShortcutsBridge};

/// The groups in display order, in the capitals the dialog shows.
const GROUPS: [(ShortcutGroup, &str); 5] = [
  (ShortcutGroup::Navigation, "NAVIGATION"),
  (ShortcutGroup::ShowStates, "SHOW STATES"),
  (ShortcutGroup::Workspace, "WORKSPACE"),
  (ShortcutGroup::Countdown, "COUNTDOWN"),
  (ShortcutGroup::Sections, "SECTIONS"),
];

thread_local! {
  /// The shortcuts in the rows; one Control window per UI thread, `wire` resets it.
  static SHOWN: RefCell<Option<ShortcutsConfig>> = const { RefCell::new(None) };
}

/// The actions in display order, each with the heading above it.
fn actions() -> impl Iterator<Item = (ShortcutActionId, &'static str)> {
  GROUPS.into_iter().flat_map(|(group, heading)| {
    let members = SHORTCUT_ACTION_IDS
      .into_iter()
      .filter(move |id| shortcut_action_meta(*id).group == group);
    let headings = std::iter::once(heading).chain(std::iter::repeat(""));
    members.zip(headings)
  })
}

/// The action of row `index`.
fn action_at(index: i32) -> Option<ShortcutActionId> {
  let index = usize::try_from(index).ok()?;
  actions().nth(index).map(|(id, _)| id)
}

/// Take the key as the new shortcut of the action that waits for one; true when one waits.
pub(super) fn record(
  window: &ControlWindow,
  studio: &Studio,
  chord: &KeyChord,
  is_repeat: bool,
  is_mac: bool,
) -> bool {
  let bridge = window.global::<ShortcutsBridge>();
  let Some(action) = action_at(bridge.get_recording()) else {
    return false;
  };
  if is_repeat {
    return true; // the Return that pressed the button is still down
  }
  let has_modifier = chord.ctrl || chord.shift || chord.alt || chord.meta;
  if chord.key == "Escape" && !has_modifier {
    bridge.set_recording(-1);
    return true;
  }
  let binding = parse_keyboard_event_to_shortcut(&chord_to_event(chord), is_mac);
  // Tab always moves the focus, so it would never run an action. React takes it, but it does nothing there.
  if let Some(binding) = binding.filter(|_| !matches!(chord.key.as_str(), "Tab" | "Backtab")) {
    bridge.set_recording(-1);
    studio.dispatch(move |state, be| {
      let next = assign_shortcut_binding(&state.shortcuts, action, &binding);
      state.save_shortcuts(be, &next);
    });
  }
  true
}

/// Connect the dialog's callbacks.
pub(super) fn wire(window: &ControlWindow, studio: &Rc<Studio>) {
  SHOWN.take();
  let bridge = window.global::<ShortcutsBridge>();
  let weak = window.as_weak();
  bridge.on_record_clicked(move |index| {
    if let Some(window) = weak.upgrade() {
      let bridge = window.global::<ShortcutsBridge>();
      let is_waiting = bridge.get_recording() == index;
      bridge.set_recording(if is_waiting { -1 } else { index });
    }
  });
  let st = Rc::clone(studio);
  bridge.on_binding_removed(move |row, binding| {
    let (Some(action), Ok(at)) = (action_at(row), usize::try_from(binding)) else {
      return;
    };
    st.dispatch(move |state, be| {
      let bindings = state.shortcuts.bindings.get(&action);
      if let Some(binding) = bindings.and_then(|list| list.get(at)) {
        let next = remove_shortcut_binding(&state.shortcuts, action, binding);
        state.save_shortcuts(be, &next);
      }
    });
  });
  let st = Rc::clone(studio);
  bridge.on_preset_clicked(move |index| {
    let preset = if index == 1 {
      ShortcutArrowPreset::UpDown
    } else {
      ShortcutArrowPreset::LeftRight
    };
    st.dispatch(move |state, be| state.set_shortcut_arrow_preset(be, preset));
  });
  let st = Rc::clone(studio);
  bridge.on_reset_clicked(move || {
    st.dispatch(|state, be| {
      let request = DangerConfirmRequest {
        title: "Reset Keyboard Shortcuts".to_string(),
        description: "Do you really want to reset all keyboard shortcuts to defaults?".to_string(),
        detail: Some("All custom key bindings you recorded will be replaced.".to_string()),
        confirm_label: "Reset Defaults".to_string(),
        cancel_label: None,
        always_prompt: false,
        action: DangerAction::ResetShortcuts,
      };
      state.request_danger_confirm_and_run(be, request);
    });
  });
  let st = Rc::clone(studio);
  bridge.on_closed(move || st.dispatch(|state, _| state.set_shortcuts_modal_open(false)));
}

fn row(
  config: &ShortcutsConfig,
  action: ShortcutActionId,
  heading: &str,
  is_mac: bool,
) -> ShortcutRow {
  let bindings = config.bindings.get(&action).into_iter().flatten();
  let labels: Vec<SharedString> = bindings
    .map(|binding| format_shortcut_label(binding, is_mac).into())
    .collect();
  ShortcutRow {
    heading: heading.into(),
    label: shortcut_action_meta(action).label.into(),
    bindings: ModelRc::new(VecModel::from(labels)),
  }
}

/// Copy the state to the dialog. Rows whose shortcuts did not change stay, with the focus in them.
pub(super) fn refresh(window: &ControlWindow, state: &ControlState) {
  let bridge = window.global::<ShortcutsBridge>();
  if bridge.get_open() != state.shortcuts_modal_open {
    bridge.set_recording(-1);
    bridge.set_open(state.shortcuts_modal_open);
  }
  let config = &state.shortcuts;
  let is_up_down = config.arrow_preset == ShortcutArrowPreset::UpDown;
  bridge.set_preset(i32::from(is_up_down));
  SHOWN.with_borrow_mut(|shown| {
    if shown.as_ref() == Some(config) {
      return;
    }
    let is_mac = window.get_is_macos();
    let rows = bridge.get_rows();
    match shown {
      Some(old) => {
        for (index, (action, heading)) in actions().enumerate() {
          if old.bindings.get(&action) != config.bindings.get(&action) {
            rows.set_row_data(index, row(config, action, heading, is_mac));
          }
        }
      }
      None => {
        let all: Vec<_> = actions()
          .map(|(action, heading)| row(config, action, heading, is_mac))
          .collect();
        bridge.set_rows(ModelRc::new(VecModel::from(all)));
      }
    }
    *shown = Some(config.clone());
  });
}
