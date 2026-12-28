//! ui::bind::keys -- keyboard shortcuts of the whole window (React `ControlRoot.tsx` keydown handlers).
//! Layer: ui  Rank: 4 (see `ui::bind`)
//! Invariant: clicker keys are rejected first; a text field, a held key or the dialog stops the rest.

use std::rc::Rc;

use presenting_core::ports::Backend;
use presenting_core::shortcuts::is_clicker_rejected_event;
use presenting_core::workspace::BottomBinTabId;
use slint::platform::Key;
use slint::{ComponentHandle, SharedString};

use super::{Studio, settings_dialog, shortcuts_dialog};
use crate::shortcuts::{
  KeyChord, ShortcutOutcome, chord_to_event, resolve_chord_action, route_key,
};
use crate::state::control::{ControlState, SettingsTabId};
use crate::{ControlWindow, RemoteBridge, SearchFocus, ShortcutsBridge};

/// Slint key characters and their DOM `KeyboardEvent.key` names.
const NAMED_KEYS: [(Key, &str); 27] = [
  (Key::Escape, "Escape"),
  (Key::Return, "Enter"),
  (Key::Tab, "Tab"),
  (Key::Backtab, "Backtab"), // Shift+Tab; the DOM has no own name for it
  (Key::Backspace, "Backspace"),
  (Key::Delete, "Delete"),
  (Key::LeftArrow, "ArrowLeft"),
  (Key::RightArrow, "ArrowRight"),
  (Key::UpArrow, "ArrowUp"),
  (Key::DownArrow, "ArrowDown"),
  (Key::PageUp, "PageUp"),
  (Key::PageDown, "PageDown"),
  (Key::Home, "Home"),
  (Key::End, "End"),
  (Key::Insert, "Insert"),
  (Key::F1, "F1"),
  (Key::F2, "F2"),
  (Key::F3, "F3"),
  (Key::F4, "F4"),
  (Key::F5, "F5"),
  (Key::F6, "F6"),
  (Key::F7, "F7"),
  (Key::F8, "F8"),
  (Key::F9, "F9"),
  (Key::F10, "F10"),
  (Key::F11, "F11"),
  (Key::F12, "F12"),
];

/// DOM name of the key text Slint delivers.
fn key_name(text: &str) -> String {
  let named = NAMED_KEYS
    .into_iter()
    .find(|(key, _)| SharedString::from(*key) == text);
  named.map_or_else(|| text.to_string(), |(_, name)| name.to_string())
}

/// Connect the window's key callbacks.
pub(super) fn wire(window: &ControlWindow, studio: &Rc<Studio>) {
  let is_mac = window.get_is_macos();
  let st = Rc::clone(studio);
  window.on_key_captured(move |text, ctrl, shift, alt, meta| {
    let chord = chord(&text, ctrl, shift, alt, meta);
    reject_clicker_key(&st, &chord, is_mac)
  });
  let st = Rc::clone(studio);
  let weak = window.as_weak();
  let dialog = window.global::<ShortcutsBridge>();
  dialog.on_key_captured(move |text, ctrl, shift, alt, meta, is_repeat| {
    let chord = chord(&text, ctrl, shift, alt, meta);
    settings_dialog::detect_clicker_key(&st, &chord, is_repeat, is_mac)
      || reject_clicker_key(&st, &chord, is_mac)
      || weak
        .upgrade()
        .is_some_and(|window| shortcuts_dialog::record(&window, &st, &chord, is_repeat, is_mac))
  });
  let st = Rc::clone(studio);
  let weak = window.as_weak();
  window.on_key_pressed(move |text, ctrl, shift, alt, meta| {
    let chord = chord(&text, ctrl, shift, alt, meta);
    weak
      .upgrade()
      .is_some_and(|window| press(&window, &st, chord, is_mac))
  });
}

fn chord(text: &str, ctrl: bool, shift: bool, alt: bool, meta: bool) -> KeyChord {
  KeyChord {
    key: key_name(text),
    ctrl,
    shift,
    alt,
    meta,
  }
}

/// True when a presenter-remote key was ignored, also inside text fields.
fn reject_clicker_key(studio: &Studio, chord: &KeyChord, is_mac: bool) -> bool {
  // During a file dialog the state is busy: let the key pass.
  let rejected = studio.state.try_borrow().is_ok_and(|state| {
    let config = Some(&state.settings.library.clicker_rejection);
    !state.clicker_detect_active
      && is_clicker_rejected_event(config, &chord_to_event(chord), is_mac)
  });
  if rejected {
    studio.dispatch(|state, _| state.flash_clicker_ignored(state.now_ms));
  }
  rejected
}

/// True when the window used the key.
fn press(window: &ControlWindow, studio: &Studio, chord: KeyChord, is_mac: bool) -> bool {
  if matches!(chord.key.as_str(), "Tab" | "Backtab") {
    return false; // Slint moves the focus
  }
  match route_key(&chord, is_mac) {
    ShortcutOutcome::Blocked => return true,
    ShortcutOutcome::Dispatched { label } => window.set_last_shortcut(label.into()),
    ShortcutOutcome::Unhandled => {}
  }
  if window.get_danger_open() {
    if chord.key == "Escape" {
      studio.dispatch(|state, _| state.cancel_danger_confirm());
    }
    return true;
  }
  if chord.key == "Escape" && window.global::<RemoteBridge>().get_popover_open() {
    studio.dispatch(|state, _| state.set_remote_popover_open(false));
    return true;
  }
  if window.get_key_repeat() || !window.get_keys_in_window() {
    return false;
  }
  if wants_search(&chord, is_mac) {
    focus_search(window, studio);
    return true;
  }
  studio.dispatch(move |state, be| run(state, be, &chord, is_mac));
  true
}

/// Cmd on macOS, Ctrl elsewhere, without the other one or Alt.
fn has_primary(chord: &KeyChord, is_mac: bool) -> bool {
  let (primary, other) = if is_mac {
    (chord.meta, chord.ctrl)
  } else {
    (chord.ctrl, chord.meta)
  };
  primary && !other && !chord.alt
}

fn wants_search(chord: &KeyChord, is_mac: bool) -> bool {
  let slash = chord.key == "/" && !chord.ctrl && !chord.meta && !chord.alt;
  slash || (has_primary(chord, is_mac) && !chord.shift && chord.key.eq_ignore_ascii_case("f"))
}

fn focus_search(window: &ControlWindow, studio: &Studio) {
  studio.dispatch(|state, be| {
    let layout = &state.settings.machine.workspace_layout;
    let (tab, name) = if layout.active_bottom_tab == "presentations" {
      (BottomBinTabId::Presentations, "presentations")
    } else {
      (BottomBinTabId::Songs, "songs")
    };
    if layout.bottom_bin_collapsed || layout.active_bottom_tab != name {
      state.set_bottom_tab(be, tab);
    }
  });
  // The search field takes the focus and clears the flag (cards of the two tabs).
  window.global::<SearchFocus>().set_wanted(true);
}

fn run(state: &mut ControlState, be: &dyn Backend, chord: &KeyChord, is_mac: bool) {
  let key = chord.key.to_lowercase();
  let primary = has_primary(chord, is_mac);
  match key.as_str() {
    "n" if primary && chord.shift => return state.open_new_presentation_modal(),
    "," if primary && !chord.shift => {
      return state.open_settings_modal(be, Some(SettingsTabId::General));
    }
    "z" if primary && chord.shift => {
      state.redo(be);
      return;
    }
    "z" if primary => {
      state.undo(be);
      return;
    }
    "y" if primary && !is_mac && !chord.shift => {
      state.redo(be);
      return;
    }
    _ => {}
  }
  let plain = !chord.ctrl && !chord.meta && !chord.alt && !chord.shift;
  if plain && state.handle_video_shortcut(be, &chord.key, "") {
    return;
  }
  if let Some(action) = resolve_chord_action(chord, &state.shortcuts, is_mac) {
    state.dispatch_shortcut_action(be, action);
  }
}
