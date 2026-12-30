//! Title bar on `ControlState`: menus, modes, toggles, theme and window buttons.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::rc::Rc;
use std::sync::Arc;

use i_slint_backend_testing::ElementHandle;
use presenting_core::screens::SECOND_SCREEN_ID;
use presenting_core::settings::{LibrarySettings, ScreenSettings, Theme};
use presenting_core::types::ShowState;
use presenting_core::workspace::StudioMode;
use presenting_ui::bind::Studio;
use presenting_ui::state::control::{BackupModalMode, SettingsTabId};
use presenting_ui::{ControlWindow, Tokens};
use serde_json::json;
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, Model};
use support::FakeBackend;

fn open() -> (Arc<FakeBackend>, ControlWindow, Rc<Studio>) {
  i_slint_backend_testing::init_no_event_loop();
  let backend = Arc::new(FakeBackend::new());
  let window = ControlWindow::new().unwrap();
  let studio = Studio::new(&window, backend.clone());
  (backend, window, studio)
}

/// `id|label|shortcut` per item, `-` for a separator, `!` when disabled, of one menu.
fn menu(window: &ControlWindow, index: usize) -> Vec<String> {
  let group = window.get_menubar_menus().row_data(index).unwrap();
  let lines = group.items.iter().map(|item| {
    if item.is_separator {
      return "-".to_string();
    }
    let off = if item.disabled { "!" } else { "" };
    format!("{off}{}|{}|{}", item.id, item.label, item.shortcut)
  });
  lines.collect()
}

#[test]
fn titlebar_menus_match_react() {
  let (_backend, window, _studio) = open();
  assert_eq!(
    menu(&window, 0),
    [
      "file-new-song|New Song|Ctrl+N",
      "file-new-presentation|New Presentation|Ctrl+Shift+N",
      "-",
      "file-backup-now|Backup Library Now…|",
      "file-restore-backup|Restore Backup…|",
      "-",
      "file-transfer-library|Transfer Library…|",
      "!file-export-service-bundle|Export Service Bundle…|",
      "file-import-service-bundle|Import Service Bundle…|",
      "-",
      "file-settings|Settings…|Ctrl+,",
      "-",
      "file-close-window|Close Window|"
    ]
  );
  assert_eq!(
    menu(&window, 1),
    [
      "!edit-undo|Undo|Ctrl+Z",
      "!edit-redo|Redo|Ctrl+Shift+Z",
      "-",
      "edit-keyboard-shortcuts|Keyboard Shortcuts…|"
    ]
  );
  assert_eq!(menu(&window, 3).len(), 5);
  assert_eq!(menu(&window, 4).len(), 10);
  assert_eq!(
    menu(&window, 5),
    [
      "help-error-log|Error Log...|",
      "help-force-ipc-error|Force IPC Error Test|"
    ]
  );
}

#[test]
fn titlebar_menu_model_changes_only_with_its_text() {
  let (_backend, window, studio) = open();
  let before = window.get_menubar_menus();
  studio.dispatch(|state, _| state.status_message = "x".to_string());
  assert!(window.get_menubar_menus() == before);
  studio.dispatch(|state, _| {
    use presenting_core::shortcuts::ShortcutActionId;
    state
      .shortcuts
      .bindings
      .insert(ShortcutActionId::NewSong, vec![]);
  });
  assert_eq!(menu(&window, 0)[0], "file-new-song|New Song|");
}

#[test]
fn titlebar_modes_and_view_menu() {
  let (_backend, window, studio) = open();
  window.invoke_mode_selected(2);
  assert_eq!(studio.state().mode, StudioMode::Stage);
  assert_eq!(window.get_active_mode(), 2);
  window.invoke_menubar_command("view-edit-mode".into());
  assert_eq!(studio.state().mode, StudioMode::Edit);
  assert_eq!(window.get_active_mode(), 1);
}

#[test]
fn titlebar_window_menu_has_a_row_for_each_output() {
  let (backend, window, studio) = open();
  let rows = || -> Vec<String> { menu(&window, 4).into_iter().take(6).collect() };
  assert_eq!(
    rows()[..3],
    [
      "win-toggle-output|Toggle Output|F2",
      "win-output-display|Output Display|",
      "-"
    ]
  );

  let screen = ScreenSettings::new(SECOND_SCREEN_ID, "Livestream");
  studio.dispatch(move |state, _| state.settings.machine.screens = vec![screen]);
  assert_eq!(
    rows(),
    [
      "win-toggle-outputs|Toggle All Outputs|F2",
      "win-toggle-output|Toggle Main Output|",
      "win-output-display|Main Output Display|",
      "win-toggle-second|Toggle Livestream|",
      "win-second-display|Livestream Display|",
      "-"
    ]
  );
  for reply in [
    json!({"second": true}),
    json!({"output": true}),
    json!({"second": false}),
    json!({"output": false}),
  ] {
    backend.ok("toggleWindow", reply);
  }
  let toggled = |id: &str| {
    let before = backend.calls_to("toggleWindow").len();
    window.invoke_menubar_command(id.into());
    backend.calls_to("toggleWindow")[before..].to_vec()
  };
  assert_eq!(toggled("win-toggle-second"), [json!(["second"])]);
  assert!(
    window.get_output_open(),
    "the button stands for all outputs"
  );
  assert_eq!(toggled("win-toggle-output"), [json!(["output"])]);
  assert_eq!(
    toggled("win-toggle-outputs"),
    [json!(["second"]), json!(["output"])]
  );
  assert!(!window.get_output_open());

  // Switched off: only the main output again.
  studio.dispatch(|state, _| state.settings.machine.screens[0].enabled = false);
  assert_eq!(rows()[0], "win-toggle-output|Toggle Output|F2");
}

#[test]
fn titlebar_theme_follows_the_saved_setting() {
  let (backend, window, _studio) = open();
  let light = LibrarySettings {
    theme: Theme::Light,
    ..LibrarySettings::default()
  };
  backend.ok("saveLibrarySettings", serde_json::to_value(light).unwrap());
  window.invoke_theme_toggled();
  assert!(window.global::<Tokens>().get_is_light());
  assert_eq!(
    backend.calls_to("saveLibrarySettings"),
    [json!([{"theme": "light"}])]
  );
}

#[test]
fn titlebar_unwired_output_window_stays_off() {
  let (backend, window, studio) = open();
  window.set_output_open(true); // the button flips itself before the callback
  window.invoke_window_toggled("output".into());
  assert!(!window.get_output_open());
  assert_eq!(
    studio.state().toasts.toasts[0].title,
    "Port not wired: toggleWindow"
  );
  backend.ok("toggleWindow", json!({"stage": true}));
  window.invoke_window_toggled("stage".into());
  assert!(window.get_stage_open());
  assert_eq!(
    backend.calls_to("toggleWindow"),
    [json!(["output"]), json!(["stage"])]
  );
}

#[test]
fn titlebar_menu_commands() {
  let (backend, window, studio) = open();
  let run = |id: &str| window.invoke_menubar_command(id.into());
  run("file-new-song");
  assert!(studio.state().new_song_modal_open);
  run("file-new-presentation");
  assert!(studio.state().new_presentation_modal_open);
  run("file-restore-backup");
  assert_eq!(
    studio.state().backup_modal_mode,
    Some(BackupModalMode::Restore)
  );
  run("file-settings");
  assert!(studio.state().settings_modal_open);
  assert_eq!(studio.state().settings_active_tab, SettingsTabId::General);
  run("edit-keyboard-shortcuts");
  assert!(studio.state().shortcuts_modal_open);
  run("pres-black");
  assert_eq!(
    studio.state().output.output_state.show_state,
    ShowState::Black
  );
  run("win-wireless-remote");
  assert!(studio.state().remote_popover_open);
  run("no-such-id");
  assert_eq!(backend.calls_to("forceTestError").len(), 0);
  run("help-force-ipc-error");
  assert_eq!(backend.calls_to("forceTestError").len(), 1);
}

#[test]
fn titlebar_clicker_badge_shows_an_ignored_key_and_opens_its_settings() {
  let (backend, window, studio) = open();
  let shown = |label: &str| ElementHandle::find_by_accessible_label(&window, label).next();
  assert!(shown("Clicker blocked").is_none());
  studio.set_clock(|| 1000);
  studio.dispatch(|state, _| {
    let clicker = &mut state.settings.library.clicker_rejection;
    clicker.enabled = true;
    clicker.keys = vec!["PageDown".to_string()];
  });
  assert!(shown("Clicker blocked").is_some());
  let is_used = window.invoke_key_captured(Key::PageDown.into(), false, false, false, false);
  assert!(is_used);
  assert!(shown("Clicker ignored").is_some() && shown("Clicker blocked").is_none());

  backend.ok("listDisplays", json!([]));
  let badge = shown("Clicker ignored").unwrap();
  let (at, size) = (badge.absolute_position(), badge.size());
  let position = LogicalPosition::new(at.x + size.width / 2.0, at.y + size.height / 2.0);
  let button = PointerEventButton::Left;
  let events = window.window();
  events.dispatch_event(WindowEvent::PointerMoved { position });
  events.dispatch_event(WindowEvent::PointerPressed { position, button });
  events.dispatch_event(WindowEvent::PointerReleased { position, button });
  assert!(studio.state().settings_modal_open);
  assert_eq!(studio.state().settings_active_tab, SettingsTabId::Clicker);
}

#[test]
fn titlebar_window_buttons() {
  let (backend, window, _studio) = open();
  window.invoke_minimize_clicked();
  window.invoke_maximize_clicked();
  window.invoke_close_clicked();
  assert_eq!(
    backend.call_names(),
    ["minimizeWindow", "maximizeWindow", "closeWindow"]
  );
}

#[test]
fn titlebar_a_close_by_the_system_asks_too() {
  let (backend, window, _studio) = open();
  window.show().unwrap();
  let events = window.window();
  events.dispatch_event(slint::platform::WindowEvent::CloseRequested);
  assert_eq!(backend.call_names(), ["closeWindow"]);
  assert!(events.is_visible(), "until the user agrees");
}
