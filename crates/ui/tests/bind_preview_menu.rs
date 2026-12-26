//! The menu of the Live Preview stage.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::rc::Rc;
use std::sync::Arc;

use presenting_ui::bind::Studio;
use presenting_ui::{ControlWindow, PreviewBridge};
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, LogicalSize, Model};
use support::FakeBackend;

fn open() -> (ControlWindow, Rc<Studio>) {
  i_slint_backend_testing::init_no_event_loop();
  let window = ControlWindow::new().unwrap();
  window.window().set_size(LogicalSize::new(1440.0, 900.0));
  let studio = Studio::new(&window, Arc::new(FakeBackend::new()));
  studio.dispatch(|_, _| {});
  (window, studio)
}

/// `id|label` per entry, `!` when disabled, `+` when checked, `-` for a separator.
fn menu(window: &ControlWindow) -> Vec<String> {
  window.invoke_context_menu_opening("preview".into(), -1);
  let entries = window.get_context_menu_items();
  let lines = entries.iter().map(|entry| {
    if entry.is_separator {
      return "-".to_string();
    }
    let off = if entry.disabled { "!" } else { "" };
    let mark = if entry.icon.size().width > 0 { "+" } else { "" };
    format!("{off}{mark}{}|{}", entry.id, entry.label)
  });
  lines.collect()
}

#[test]
fn prevmenu_entries_match_react() {
  let (window, _studio) = open();
  window
    .global::<PreviewBridge>()
    .invoke_screen_toggled("black".into());
  assert_eq!(
    menu(&window),
    [
      "prev-clear-content|Clear Content",
      "prev-clear-bg|Clear Background",
      "prev-clear-all|Clear All",
      "-",
      "prev-program|Program",
      "+prev-black|Black",
      "prev-logo|Logo",
      "prev-clear|Clear",
      "!prev-clear-logo|Clear Logo Media",
      "-",
      "prev-lock|Lock Output"
    ]
  );
}

#[test]
fn prevmenu_entries_act_on_the_output() {
  let (window, _studio) = open();
  // Right-click the preview stage, as the operator does.
  let position = LogicalPosition::new(1250.0, 160.0);
  let button = PointerEventButton::Right;
  let slint_window = window.window();
  slint_window.dispatch_event(WindowEvent::PointerMoved { position });
  slint_window.dispatch_event(WindowEvent::PointerPressed { position, button });
  slint_window.dispatch_event(WindowEvent::PointerReleased { position, button });
  assert_eq!(window.get_context_menu_kind(), "preview");
  let bridge = window.global::<PreviewBridge>();
  window.invoke_menu_action("prev-logo".into());
  assert_eq!(bridge.get_show_state(), "logo");
  window.invoke_menu_action("prev-program".into());
  assert_eq!(bridge.get_show_state(), "program");
  window.invoke_menu_action("prev-clear".into());
  assert!(bridge.get_clear_active());
  window.invoke_menu_action("prev-lock".into());
  assert!(window.get_output_locked());
}
