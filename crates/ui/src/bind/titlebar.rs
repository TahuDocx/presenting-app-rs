//! ui::bind::titlebar -- title bar, menus, theme and window buttons on `ControlState` (React `TitleBar.tsx`).
//! Layer: ui  Rank: 4 (see `ui::bind`)
//! Invariant: menu ids are React's; an unknown id does nothing.

use std::rc::Rc;

use presenting_core::ports::Backend;
use presenting_core::settings::Theme;
use presenting_core::shortcuts::{ShortcutActionId, format_shortcut_label};
use presenting_core::workspace::{StudioMode, WindowKind};
use slint::{CloseRequestResponse, ComponentHandle, Model, ModelRc, SharedString, VecModel};

use super::service_menu::{submenu_radio, with_submenu};
use super::{Studio, remote_settings};
use crate::generated::{UiContextMenuItem, UiMenuGroupData, UiSubmenuItem};
use crate::state::control::{BackupModalMode, ControlState, SettingsTabId, TransferModalMode};
use crate::state::toasts::ToastTone;
use crate::{ControlWindow, Tokens};

/// Connect the title bar's callbacks.
pub(super) fn wire(window: &ControlWindow, studio: &Rc<Studio>) {
  let st = Rc::clone(studio);
  window.on_menubar_command(move |id| match id.as_str() {
    "file-backup-now" => st.open_backup_dialog(BackupModalMode::Backup),
    "file-restore-backup" => st.open_backup_dialog(BackupModalMode::Restore),
    "file-transfer-library" => st.open_transfer_dialog(TransferModalMode::ExportLibrary),
    "file-export-service-bundle" => st.export_active_service_bundle(),
    "file-import-service-bundle" => st.browse_and_inspect_transfer(),
    _ => st.dispatch(move |state, be| run_menu_item(state, be, id.as_str())),
  });
  let st = Rc::clone(studio);
  window.on_mode_selected(move |index| {
    st.dispatch(move |state, _| state.set_mode(mode_at(index)));
  });
  let st = Rc::clone(studio);
  window.on_window_toggled(move |kind| {
    st.dispatch(move |state, be| match kind.as_str() {
      "stage" => state.toggle_output_window(be, WindowKind::Stage),
      "confidence" => state.toggle_output_window(be, WindowKind::Confidence),
      _ => state.toggle_outputs(be),
    });
  });
  let st = Rc::clone(studio);
  window.on_remote_clicked(move || {
    st.dispatch(|state, be| {
      let opens = !state.remote_popover_open;
      remote_settings::show_popover(state, be, opens);
    });
  });
  let st = Rc::clone(studio);
  window.on_clicker_clicked(move || {
    st.dispatch(|state, be| state.open_settings_modal(be, Some(SettingsTabId::Clicker)));
  });
  let st = Rc::clone(studio);
  window.on_theme_toggled(move || st.dispatch(|state, be| state.toggle_theme(be)));
  let st = Rc::clone(studio);
  window.on_minimize_clicked(move || {
    st.dispatch(|_, be| {
      let _ = be.minimize_window();
    });
  });
  let st = Rc::clone(studio);
  window.on_maximize_clicked(move || {
    st.dispatch(|_, be| {
      let _ = be.maximize_window();
    });
  });
  let st = Rc::clone(studio);
  window.on_close_clicked(move || {
    st.dispatch(|_, be| {
      let _ = be.close_window();
    });
  });
  // Alt+F4 and Close in the taskbar: the backend asks and then quits. Without this Slint only hides Control,
  // and an open Output window keeps the app running.
  let weak = window.as_weak();
  window.window().on_close_requested(move || {
    if let Some(window) = weak.upgrade() {
      window.invoke_close_clicked();
    }
    CloseRequestResponse::KeepWindowShown
  });
}

/// Copy the state to the title bar's properties.
pub(super) fn refresh(window: &ControlWindow, state: &ControlState) {
  window.set_active_mode(match state.mode {
    StudioMode::Show => 0,
    StudioMode::Edit => 1,
    StudioMode::Stage => 2,
  });
  window.set_output_open(state.is_output_open());
  window.set_stage_open(state.outputs_open.stage);
  window.set_confidence_open(state.outputs_open.confidence);
  window.set_clicker_blocked(state.settings.library.clicker_rejection.enabled);
  window.set_clicker_ignored(state.clicker_ignored_visible);
  window.set_remote_running(state.remote_status.as_ref().is_some_and(|s| s.running));
  window
    .global::<Tokens>()
    .set_is_light(state.settings.library.theme == Theme::Light);

  // A new model closes an open menu, so replace it only when a text changed.
  let menus = menus(state, window.get_is_macos());
  if !same_menus(&window.get_menubar_menus(), &menus) {
    window.set_menubar_menus(ModelRc::new(VecModel::from(menus)));
  }
}

fn mode_at(index: i32) -> StudioMode {
  match index {
    1 => StudioMode::Edit,
    2 => StudioMode::Stage,
    _ => StudioMode::Show,
  }
}

fn run_menu_item(state: &mut ControlState, be: &dyn Backend, id: &str) {
  match id {
    "file-new-song" => state.open_new_song_modal(None),
    "file-new-presentation" => state.open_new_presentation_modal(),
    "file-settings" => state.open_settings_modal(be, Some(SettingsTabId::General)),
    "edit-undo" => {
      state.undo(be);
    }
    "edit-redo" => {
      state.redo(be);
    }
    "edit-keyboard-shortcuts" => state.set_shortcuts_modal_open(true),
    "view-show-mode" => state.set_mode(StudioMode::Show),
    "view-edit-mode" => state.set_mode(StudioMode::Edit),
    "view-stage-mode" => state.set_mode(StudioMode::Stage),
    "view-toggle-bottom-bin" => state.toggle_bottom_bin(be),
    "view-toggle-theme" => state.toggle_theme(be),
    "pres-clear" => state.dispatch_shortcut_action(be, ShortcutActionId::ToggleClear),
    "pres-black" => state.dispatch_shortcut_action(be, ShortcutActionId::ToggleBlack),
    "pres-logo" => state.dispatch_shortcut_action(be, ShortcutActionId::ToggleLogo),
    "pres-clear-all" => state.dispatch_shortcut_action(be, ShortcutActionId::ClearAll),
    "win-toggle-outputs" => state.toggle_outputs(be),
    "win-toggle-output" => state.toggle_output_window(be, WindowKind::Output),
    "win-toggle-second" => state.toggle_output_window(be, WindowKind::Second),
    "win-toggle-stage" => state.toggle_output_window(be, WindowKind::Stage),
    "win-toggle-confidence" => state.toggle_output_window(be, WindowKind::Confidence),
    "win-wireless-remote" => remote_settings::show_popover(state, be, true),
    "gallery-push-toast" => {
      let title = "Sample toast notification";
      state.toasts.push_toast(ToastTone::Warning, title, None);
    }
    "help-force-ipc-error" => {
      if let Err(err) = be.force_test_error() {
        state.toasts.report_app_error(be, &err, None, state.now_ms);
      }
    }
    _ => choose_display(state, be, id),
  }
}

/// Put a window on the display of a submenu row; an empty display id is "Automatic" or "Window".
fn choose_display(state: &mut ControlState, be: &dyn Backend, id: &str) {
  let Some((menu, display)) = id.split_once(':') else {
    return;
  };
  let display = Some(display).filter(|display| !display.is_empty());
  match menu {
    "win-output-display" => state.set_output_display(be, display),
    "win-second-display" => state.set_second_display(be, display),
    "win-stage-display" => state.set_stage_display(be, display),
    "win-confidence-display" => state.set_confidence_display(be, display),
    _ => {}
  }
}

/// The rows of the audience outputs in the Window menu. `key` is the shortcut that toggles all of them.
fn output_rows(state: &ControlState, key: &str) -> Vec<UiContextMenuItem> {
  let monitor = state.settings.machine.output_monitor.as_deref();
  let main = |label: &str| {
    let id = "win-output-display";
    display_menu(state, id, &format!("{label} Display"), "Automatic", monitor)
  };
  let Some(second) = state.second_output() else {
    return vec![
      item("win-toggle-output", "Toggle Output", key),
      main("Output"),
    ];
  };
  let name = &second.name;
  vec![
    item("win-toggle-outputs", "Toggle All Outputs", key),
    item("win-toggle-output", "Toggle Main Output", ""),
    main("Main Output"),
    item("win-toggle-second", &format!("Toggle {name}"), ""),
    display_menu(
      state,
      "win-second-display",
      &format!("{name} Display"),
      "Window",
      second.monitor.as_deref(),
    ),
  ]
}

/// A display submenu: `first` for no display and every connected display, with a dot at `chosen`.
fn display_menu(
  state: &ControlState,
  id: &str,
  label: &str,
  first: &str,
  chosen: Option<&str>,
) -> UiContextMenuItem {
  let mut rows = vec![submenu_radio(format!("{id}:"), first, chosen.is_none())];
  rows.extend(state.displays.iter().map(|display| {
    let is_chosen = chosen == Some(display.id.as_str());
    submenu_radio(format!("{id}:{}", display.id), &display.label, is_chosen)
  }));
  with_submenu(item(id, label, ""), rows)
}

fn item(id: &str, label: &str, shortcut: &str) -> UiContextMenuItem {
  UiContextMenuItem {
    id: id.into(),
    label: label.into(),
    shortcut: shortcut.into(),
    ..UiContextMenuItem::default()
  }
}

fn separator(id: &str) -> UiContextMenuItem {
  UiContextMenuItem {
    is_separator: true,
    ..item(id, "", "")
  }
}

fn group(id: &str, label: &str, items: Vec<UiContextMenuItem>) -> UiMenuGroupData {
  UiMenuGroupData {
    id: id.into(),
    label: label.into(),
    items: ModelRc::new(VecModel::from(items)),
  }
}

/// `Undo` or `Undo <label>`.
fn history_label(verb: &str, label: Option<&str>) -> String {
  label
    .filter(|label| !label.is_empty())
    .map_or_else(|| verb.to_string(), |label| format!("{verb} {label}"))
}

/// React's menus.
fn menus(state: &ControlState, is_mac: bool) -> Vec<UiMenuGroupData> {
  let machine = &state.settings.machine;
  let m = if is_mac { "Cmd" } else { "Ctrl" };
  // The first live binding, so a rebound key shows here too.
  let key = |action: ShortcutActionId| {
    state
      .shortcuts
      .bindings
      .get(&action)
      .and_then(|bindings| bindings.first())
      .filter(|binding| !binding.is_empty())
      .map_or_else(String::new, |binding| {
        format_shortcut_label(binding, is_mac)
      })
  };
  let undo = history_label("Undo", state.history.undo_label());
  let redo = history_label("Redo", state.history.redo_label());
  vec![
    group(
      "file",
      "File",
      vec![
        item("file-new-song", "New Song", &key(ShortcutActionId::NewSong)),
        item(
          "file-new-presentation",
          "New Presentation",
          &format!("{m}+Shift+N"),
        ),
        separator("file-sep-backup"),
        item("file-backup-now", "Backup Library Now…", ""),
        item("file-restore-backup", "Restore Backup…", ""),
        separator("file-sep-transfer"),
        item("file-transfer-library", "Transfer Library…", ""),
        UiContextMenuItem {
          disabled: state.active_playlist.is_none(),
          ..item("file-export-service-bundle", "Export Service Bundle…", "")
        },
        UiContextMenuItem {
          disabled: state.library_lock.read_only,
          ..item("file-import-service-bundle", "Import Service Bundle…", "")
        },
        separator("file-sep-1"),
        item("file-settings", "Settings…", &format!("{m}+,")),
        separator("file-sep-2"),
        item("file-close-window", "Close Window", ""),
      ],
    ),
    group(
      "edit",
      "Edit",
      vec![
        UiContextMenuItem {
          disabled: !state.history.can_undo(),
          ..item("edit-undo", &undo, &format!("{m}+Z"))
        },
        UiContextMenuItem {
          disabled: !state.history.can_redo(),
          ..item("edit-redo", &redo, &format!("{m}+Shift+Z"))
        },
        separator("edit-sep-1"),
        item("edit-keyboard-shortcuts", "Keyboard Shortcuts…", ""),
      ],
    ),
    group(
      "view",
      "View",
      vec![
        item("view-show-mode", "Show Mode", ""),
        item("view-edit-mode", "Edit Mode", ""),
        item("view-stage-mode", "Stage Mode", ""),
        separator("view-sep-1"),
        item(
          "view-toggle-bottom-bin",
          "Toggle Bottom Bin",
          &key(ShortcutActionId::ToggleBottomBin),
        ),
        item("view-toggle-theme", "Toggle Theme", ""),
      ],
    ),
    group(
      "presentation",
      "Presentation",
      vec![
        item("pres-clear", "Clear", &key(ShortcutActionId::ToggleClear)),
        item("pres-black", "Black", &key(ShortcutActionId::ToggleBlack)),
        item("pres-logo", "Logo", &key(ShortcutActionId::ToggleLogo)),
        separator("pres-sep-1"),
        UiContextMenuItem {
          danger: true,
          ..item(
            "pres-clear-all",
            "Clear All",
            &key(ShortcutActionId::ClearAll),
          )
        },
      ],
    ),
    group(
      "window",
      "Window",
      [
        output_rows(state, &key(ShortcutActionId::ToggleOutputWindow)),
        vec![
          separator("win-sep-1"),
          item(
            "win-toggle-stage",
            "Toggle Stage",
            &key(ShortcutActionId::ToggleStageWindow),
          ),
          display_menu(
            state,
            "win-stage-display",
            "Stage Display",
            "Automatic",
            machine.stage_monitor.as_deref(),
          ),
          separator("win-sep-2"),
          item(
            "win-toggle-confidence",
            "Toggle Confidence",
            &key(ShortcutActionId::ToggleConfidenceWindow),
          ),
          display_menu(
            state,
            "win-confidence-display",
            "Confidence Display",
            "Automatic",
            machine.confidence_monitor.as_deref(),
          ),
          separator("win-sep-3"),
          item("win-wireless-remote", "Wireless Phone Remote…", ""),
        ],
      ]
      .concat(),
    ),
    group(
      "help",
      "Help",
      vec![
        item("help-error-log", "Error Log...", ""),
        item("help-force-ipc-error", "Force IPC Error Test", ""),
      ],
    ),
  ]
}

/// Compare rows: two item models are never equal by themselves.
fn same_menus(shown: &ModelRc<UiMenuGroupData>, next: &[UiMenuGroupData]) -> bool {
  type Rows = Vec<(UiContextMenuItem, Vec<UiSubmenuItem>)>;
  let split = |item: UiContextMenuItem| {
    let submenu = item.submenu.iter().collect();
    let plain = UiContextMenuItem {
      submenu: ModelRc::default(),
      ..item
    };
    (plain, submenu)
  };
  let texts = |group: &UiMenuGroupData| -> (SharedString, Rows) {
    (group.label.clone(), group.items.iter().map(split).collect())
  };
  shown.row_count() == next.len() && shown.iter().zip(next).all(|(a, b)| texts(&a) == texts(b))
}
