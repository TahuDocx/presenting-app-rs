//! Keyboard Shortcuts dialog: record, move and remove shortcuts, the arrow choice, reset, and the keys while
//! it is open. Every key and click goes through the window.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use i_slint_backend_testing::ElementHandle;
use presenting_core::shortcuts::{
  ShortcutActionId, ShortcutArrowPreset, ShortcutsConfig, create_default_shortcuts_config,
};
use presenting_core::types::ShowState;
use presenting_ui::bind::Studio;
use presenting_ui::{ControlWindow, ShortcutsBridge};
use serde_json::json;
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, LogicalSize, Model, SharedString};
use support::FakeBackend;

use ShortcutActionId::{JumpSection1, NextGroup, NextSlide, ToggleBlack, ToggleLogo};

struct Bench {
  backend: Arc<FakeBackend>,
  window: ControlWindow,
  studio: Rc<Studio>,
  has_reply: Cell<bool>,
}

/// The window with the dialog open, reached through its menu entry.
fn open() -> Bench {
  i_slint_backend_testing::init_no_event_loop();
  let backend = Arc::new(FakeBackend::new());
  let window = ControlWindow::new().unwrap();
  window.window().set_size(LogicalSize::new(1440.0, 900.0));
  let studio = Studio::new(&window, backend.clone());
  let events = window.window();
  events.dispatch_event(WindowEvent::WindowActiveChanged(true));
  settle();
  assert!(!window.global::<ShortcutsBridge>().get_open());
  studio.dispatch(|state, _| state.set_shortcuts_modal_open(true));
  settle();
  Bench {
    backend,
    window,
    studio,
    has_reply: Cell::new(false),
  }
}

fn settle() {
  i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(20));
}

impl Bench {
  fn bridge(&self) -> ShortcutsBridge<'_> {
    self.window.global::<ShortcutsBridge>()
  }

  /// Press and release the keys of a combination, the modifiers first.
  fn keys(&self, held: &[Key], key: impl Into<SharedString>) {
    let events = self.window.window();
    let held: Vec<SharedString> = held.iter().map(|key| (*key).into()).collect();
    let text = key.into();
    for text in held.iter().chain([&text]) {
      let text = text.clone();
      events.dispatch_event(WindowEvent::KeyPressed { text });
    }
    for text in [&text].into_iter().chain(held.iter().rev()) {
      let text = text.clone();
      events.dispatch_event(WindowEvent::KeyReleased { text });
    }
    settle();
  }

  /// Click the `nth` element with this label.
  fn click(&self, label: &str, nth: usize) {
    let found = ElementHandle::find_by_accessible_label(&self.window, label).nth(nth);
    let element = found.expect(label);
    let (at, size) = (element.absolute_position(), element.size());
    let position = LogicalPosition::new(at.x + size.width / 2.0, at.y + size.height / 2.0);
    let button = PointerEventButton::Left;
    let events = self.window.window();
    events.dispatch_event(WindowEvent::PointerMoved { position });
    events.dispatch_event(WindowEvent::PointerPressed { position, button });
    events.dispatch_event(WindowEvent::PointerReleased { position, button });
    settle();
  }

  /// Row with this label: its index and its shortcuts as shown.
  fn row(&self, label: &str) -> (i32, Vec<String>) {
    let rows = self.bridge().get_rows();
    let index = rows.iter().position(|row| row.label == label).expect(label);
    let bindings = rows.row_data(index).unwrap().bindings;
    let shown = bindings.iter().map(|text| text.to_string()).collect();
    (i32::try_from(index).unwrap(), shown)
  }

  fn shown(&self, label: &str) -> Vec<String> {
    self.row(label).1
  }

  /// The next save answers with `change` applied to the current shortcuts.
  fn will_save(&self, change: impl FnOnce(&mut ShortcutsConfig)) {
    let mut config = self.studio.state().shortcuts.clone();
    change(&mut config);
    self.next_save(json!({"ok": true, "data": config}));
  }

  /// The next save fails.
  fn will_reject(&self) {
    let error = json!({"code": "LIBRARY_LOCKED", "message": "locked"});
    self.next_save(json!({"ok": false, "error": error}));
  }

  /// `reply` answers the next save. The fake repeats its last answer until that is used up, so a call uses
  /// up the one before.
  fn next_save(&self, reply: serde_json::Value) {
    self.backend.reply("saveShortcuts", reply);
    if self.has_reply.replace(true) {
      let config = self.studio.state().shortcuts.clone();
      let _ = self.studio.backend().save_shortcuts(&config);
    }
  }

  /// The shortcuts of the last save.
  fn saved(&self, action: ShortcutActionId) -> Vec<String> {
    let calls = self.backend.calls_to("saveShortcuts");
    let last = calls.last().expect("a save")[0].clone();
    let config: ShortcutsConfig = serde_json::from_value(last).unwrap();
    config.bindings[&action].clone()
  }

  fn saves(&self) -> usize {
    self.backend.calls_to("saveShortcuts").len()
  }
}

#[test]
fn shortcuts_dialog_lists_every_action_in_its_group() {
  let b = open();
  assert!(b.bridge().get_open());
  let rows: Vec<_> = b.bridge().get_rows().iter().collect();
  assert_eq!(rows.len(), 26);
  let headings: Vec<_> = rows
    .iter()
    .filter(|row| !row.heading.is_empty())
    .map(|row| (row.heading.to_string(), row.label.to_string()))
    .collect();
  let expected = [
    ("NAVIGATION", "Next Slide"),
    ("SHOW STATES", "Toggle Black"),
    ("WORKSPACE", "Toggle Bottom Bin"),
    ("COUNTDOWN", "Countdown Overlay"),
    ("SECTIONS", "Jump to Section 1"),
  ];
  assert_eq!(headings, expected.map(|(a, b)| (a.into(), b.into())));
  assert_eq!(b.shown("Next Slide"), ["Space", "\u{2192}"]);
  assert_eq!(b.shown("Toggle Black"), ["Ctrl+B"]);
  assert_eq!(
    (b.bridge().get_preset(), b.bridge().get_recording()),
    (0, -1)
  );
}

#[test]
fn shortcuts_dialog_records_a_second_shortcut_and_runs_nothing_meanwhile() {
  let b = open();
  let (row, _) = b.row("Next Slide");
  b.click("+ Add", 0);
  assert_eq!(b.bridge().get_recording(), row);
  assert_eq!(
    ElementHandle::find_by_accessible_label(&b.window, "Press keys…").count(),
    1
  );
  b.will_save(|config| {
    let list = config.bindings.get_mut(&NextSlide).unwrap();
    list.push("Mod+Shift+M".into());
  });
  // Only the modifiers are down: it still waits.
  let events = b.window.window();
  let control: SharedString = Key::Control.into();
  events.dispatch_event(WindowEvent::KeyPressed {
    text: control.clone(),
  });
  events.dispatch_event(WindowEvent::KeyReleased { text: control });
  assert_eq!(b.bridge().get_recording(), row);
  b.keys(&[Key::Control, Key::Shift], "M");
  assert_eq!(b.bridge().get_recording(), -1);
  assert_eq!(b.saved(NextSlide), ["Space", "ArrowRight", "Mod+Shift+M"]);
  let shown = ["Space", "\u{2192}", "Ctrl+Shift+M"];
  assert_eq!(b.shown("Next Slide"), shown);

  // A shortcut of another action moves here, and its action does not run.
  let (row, _) = b.row("Toggle Logo");
  b.bridge().invoke_record_clicked(row);
  b.will_save(|config| {
    config.bindings.get_mut(&ToggleBlack).unwrap().clear();
    let list = config.bindings.get_mut(&ToggleLogo).unwrap();
    list.push("Mod+B".into());
  });
  b.keys(&[Key::Control], "b");
  assert_eq!(b.saved(ToggleBlack), [""; 0]);
  assert_eq!(b.shown("Toggle Black"), [""; 0]);
  assert_eq!(b.shown("Toggle Logo"), ["Ctrl+L", "Ctrl+B"]);
  let show_state = b.studio.state().output.output_state.show_state;
  assert_eq!(show_state, ShowState::Program);
  // Nor do shortcuts run behind the open dialog.
  b.keys(&[Key::Control], "l");
  let show_state = b.studio.state().output.output_state.show_state;
  assert_eq!(show_state, ShowState::Program);
}

#[test]
fn shortcuts_dialog_escape_stops_recording_first() {
  let b = open();
  b.click("+ Add", 1);
  b.keys(&[], Key::Escape);
  assert_eq!(b.bridge().get_recording(), -1);
  assert!(b.bridge().get_open(), "the dialog stays");
  b.click("+ Add", 1);
  b.click("Press keys…", 0);
  assert_eq!(b.bridge().get_recording(), -1, "a second click stops too");
  assert_eq!(b.saves(), 0);

  // Closing while it waits forgets it.
  b.click("+ Add", 1);
  b.click("Done", 0);
  assert!(!b.bridge().get_open());
  assert!(!b.studio.state().shortcuts_modal_open);
  b.studio
    .dispatch(|state, _| state.set_shortcuts_modal_open(true));
  settle();
  assert_eq!(b.bridge().get_recording(), -1);
  b.keys(&[], Key::Escape);
  assert!(!b.bridge().get_open());
  // The keyboard belongs to the window again.
  b.keys(&[Key::Control], "b");
  let show_state = b.studio.state().output.output_state.show_state;
  assert_eq!(show_state, ShowState::Black);
}

#[test]
fn shortcuts_dialog_records_keys_the_window_names_differently() {
  let b = open();
  let (row, _) = b.row("Next Group");
  for (held, key, binding) in [
    (&[][..], SharedString::from(Key::Home), "Home"),
    (&[][..], Key::End.into(), "End"),
    (&[][..], Key::Insert.into(), "Insert"),
    (&[][..], " ".into(), "Space"),
    (&[Key::Shift][..], "!".into(), "Shift+1"),
    (&[Key::Control, Key::Shift][..], ")".into(), "Mod+Shift+0"),
  ] {
    b.bridge().invoke_record_clicked(row);
    b.backend.fail("saveShortcuts", "INTERNAL", "no");
    b.keys(held, key);
    assert_eq!(b.saved(NextGroup).last().unwrap(), binding);
    assert_eq!(b.bridge().get_recording(), -1, "{binding}");
  }
  let saves = b.saves();
  // Tab always moves the focus, and `!` alone is no key of its own: neither can be a shortcut.
  b.bridge().invoke_record_clicked(row);
  b.keys(&[], Key::Tab);
  b.keys(&[], "\u{e9}");
  assert_eq!((b.saves(), b.bridge().get_recording()), (saves, row));
}

#[test]
fn shortcuts_dialog_recorded_shift_and_number_runs_its_action() {
  let b = open();
  b.studio.dispatch(|state, _| {
    let list = state.shortcuts.bindings.get_mut(&ToggleBlack).unwrap();
    list.push("Shift+1".into());
    state.set_shortcuts_modal_open(false);
  });
  settle();
  b.keys(&[Key::Shift], "!");
  let show_state = b.studio.state().output.output_state.show_state;
  assert_eq!(show_state, ShowState::Black);
}

#[test]
fn shortcuts_dialog_removes_a_shortcut_with_the_mouse_and_the_keyboard() {
  let b = open();
  b.will_save(|config| {
    config.bindings.get_mut(&NextSlide).unwrap().remove(0);
  });
  b.click("Remove Space from Next Slide", 0);
  assert_eq!(b.saved(NextSlide), ["ArrowRight"]);
  assert_eq!(b.shown("Next Slide"), ["\u{2192}"]);
  // The focus went to the row's button: Return records there, Escape still works.
  let (row, _) = b.row("Next Slide");
  let saves = b.saves();
  let events = b.window.window();
  let text: SharedString = Key::Return.into();
  events.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
  assert_eq!(b.bridge().get_recording(), row);
  // Return is still down: it is not the new shortcut.
  events.dispatch_event(WindowEvent::KeyPressRepeated { text: text.clone() });
  events.dispatch_event(WindowEvent::KeyReleased { text });
  assert_eq!((b.saves(), b.bridge().get_recording()), (saves, row));
  b.keys(&[], Key::Escape);

  // A rejected change leaves everything as it is.
  b.will_reject();
  b.click("Remove \u{2192} from Next Slide", 0);
  assert_eq!(b.shown("Next Slide"), ["\u{2192}"]);
  assert_eq!(b.studio.state().toasts.toasts.len(), 1);
}

#[test]
fn shortcuts_dialog_switches_the_arrows() {
  let b = open();
  let up_down = create_default_shortcuts_config(ShortcutArrowPreset::UpDown);
  b.will_save(|config| *config = up_down);
  b.bridge().invoke_preset_clicked(1);
  assert_eq!(b.saved(NextSlide), ["Space", "ArrowDown"]);
  assert_eq!(b.bridge().get_preset(), 1);
  assert_eq!(b.shown("Next Slide"), ["Space", "\u{2193}"]);
  b.will_reject();
  b.bridge().invoke_preset_clicked(0);
  assert_eq!(b.bridge().get_preset(), 1, "a rejected change is not shown");
}

#[test]
fn shortcuts_dialog_asks_before_a_reset() {
  let b = open();
  b.studio.dispatch(|state, _| {
    state
      .shortcuts
      .bindings
      .get_mut(&JumpSection1)
      .unwrap()
      .clear();
  });
  assert_eq!(b.shown("Jump to Section 1"), [""; 0]);
  b.click("Reset Defaults", 0);
  assert!(b.window.get_danger_open());
  assert_eq!(b.window.get_danger_title(), "Reset Keyboard Shortcuts");
  b.keys(&[], Key::Escape);
  assert!(!b.window.get_danger_open());
  assert!(b.bridge().get_open(), "only the question closes");
  assert!(b.backend.calls_to("resetShortcuts").is_empty());

  b.click("Reset Defaults", 0);
  let defaults = create_default_shortcuts_config(ShortcutArrowPreset::LeftRight);
  let reply = serde_json::to_value(defaults).unwrap();
  b.backend.ok("resetShortcuts", reply);
  b.window.invoke_danger_confirmed();
  settle();
  assert_eq!(b.shown("Jump to Section 1"), ["1"]);
  // The dialog has the keyboard again.
  b.keys(&[], Key::Escape);
  assert!(!b.bridge().get_open());
}
