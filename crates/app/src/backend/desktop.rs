//! app::backend::desktop -- `NativeShell`: file dialogs, file manager, windows and displays.
//! Layer: app  Rank: 4 (rfd, slint window; no services)
//! Invariant: dialogs, `list_displays` and the display windows run on the UI thread; without a window they still answer.

use std::path::{Path, PathBuf};
use std::process::Command;

use presenting_core::displays::{DisplayInfo, ScreenRect};
use presenting_core::error::AppResult;
use presenting_core::ports::not_wired;
use presenting_core::workspace::WindowKind;
use slint::ComponentHandle;
use slint::winit_030::winit::monitor::MonitorHandle;
use slint::winit_030::{WinitWindowAccessor, winit};

use super::{DesktopShell, FileFilter};
use crate::{FocusSlot, display_windows};

/// Shell of the running app; `window` is filled once the Control window exists.
pub struct NativeShell {
  /// Control window slot shared with the focus listener.
  pub window: FocusSlot,
}

/// Display text as React shows it: `Display N`, size, and a primary mark.
fn display_label(index: usize, bounds: ScreenRect, is_primary: bool) -> String {
  let mark = if is_primary { " — Primary" } else { "" };
  format!(
    "Display {} ({}×{}){mark}",
    index + 1,
    bounds.width,
    bounds.height
  )
}

/// Monitor bounds in logical pixels.
fn logical_bounds(monitor: &MonitorHandle) -> ScreenRect {
  let scale = monitor.scale_factor();
  let position = monitor.position().to_logical::<i32>(scale);
  let size = monitor.size().to_logical::<i32>(scale);
  ScreenRect {
    x: position.x,
    y: position.y,
    width: size.width,
    height: size.height,
  }
}

/// The connected displays with their winit handles.
pub(crate) fn list_monitors(window: &winit::window::Window) -> Vec<(DisplayInfo, MonitorHandle)> {
  let primary = window.primary_monitor();
  window
    .available_monitors()
    .enumerate()
    .map(|(index, monitor)| {
      let bounds = logical_bounds(&monitor);
      let is_primary = primary.as_ref() == Some(&monitor);
      let info = DisplayInfo {
        // On Windows a device path such as `\\.\DISPLAY1`: stable, but no label for people.
        id: monitor.name().unwrap_or_else(|| (index + 1).to_string()),
        label: display_label(index, bounds, is_primary),
        bounds,
        // shortcut: winit has no work area. A windowed output is 540 px high in the middle of the
        // display, so it stays clear of the taskbar anyway.
        work_area: bounds,
        is_primary,
      };
      (info, monitor)
    })
    .collect()
}

impl NativeShell {
  /// Run `action` with the Control window on the UI thread, soon.
  fn on_window(&self, action: impl FnOnce(&slint::Window) + Send + 'static) {
    let weak = self.window.lock().ok().and_then(|slot| slot.clone());
    if let Some(weak) = weak {
      let _ = weak.upgrade_in_event_loop(move |window| action(window.window()));
    }
  }

  /// The Control window, when called on the UI thread.
  fn window_now(&self) -> Option<presenting_ui::ControlWindow> {
    self.window.lock().ok()?.as_ref()?.upgrade()
  }

  /// Dialog with the given type list, owned by the Control window.
  fn dialog(&self, title: &str, filters: &[FileFilter<'_>]) -> rfd::FileDialog {
    let mut dialog = rfd::FileDialog::new().set_title(title);
    for (name, extensions) in filters {
      dialog = dialog.add_filter(*name, extensions);
    }
    let Some(window) = self.window_now() else {
      return dialog;
    };
    let owned = window
      .window()
      .with_winit_window(|owner| dialog.clone().set_parent(owner));
    owned.unwrap_or(dialog)
  }
}

impl DesktopShell for NativeShell {
  fn pick_folder(&self, title: &str, start: Option<&Path>) -> Option<PathBuf> {
    let mut dialog = self.dialog(title, &[]);
    if let Some(start) = start {
      dialog = dialog.set_directory(start);
    }
    dialog.pick_folder()
  }

  fn pick_files(
    &self,
    title: &str,
    start: Option<&Path>,
    filters: &[FileFilter<'_>],
    multiple: bool,
  ) -> Vec<PathBuf> {
    let mut dialog = self.dialog(title, filters);
    if let Some(start) = start {
      dialog = dialog.set_directory(start);
    }
    if multiple {
      dialog.pick_files().unwrap_or_default()
    } else {
      dialog.pick_file().into_iter().collect()
    }
  }

  fn pick_save_path(
    &self,
    title: &str,
    start: &Path,
    filters: &[FileFilter<'_>],
  ) -> Option<PathBuf> {
    let mut dialog = self.dialog(title, filters);
    if let Some(folder) = start.parent() {
      dialog = dialog.set_directory(folder);
    }
    if let Some(name) = start.file_name() {
      dialog = dialog.set_file_name(name.to_string_lossy());
    }
    dialog.save_file()
  }

  fn reveal(&self, path: &Path) {
    #[cfg(windows)]
    let spawned = {
      use std::os::windows::process::CommandExt;
      // Explorer reads its own command line: the quotes must wrap only the path.
      Command::new("explorer")
        .raw_arg(format!("/select,\"{}\"", path.display()))
        .spawn()
    };
    #[cfg(target_os = "macos")]
    let spawned = Command::new("open").arg("-R").arg(path).spawn();
    #[cfg(not(any(windows, target_os = "macos")))]
    let spawned = Command::new("xdg-open")
      .arg(path.parent().unwrap_or(path))
      .spawn();
    if let Err(err) = spawned {
      tracing::warn!(%err, "Could not open the file manager");
    }
  }

  fn minimize(&self) {
    self.on_window(|window| window.set_minimized(true));
  }

  fn toggle_maximized(&self) {
    self.on_window(|window| window.set_maximized(!window.is_maximized()));
  }

  fn quit(&self) {
    let _ = slint::invoke_from_event_loop(|| {
      let _ = slint::quit_event_loop();
    });
  }

  fn toggle_window(&self, kind: WindowKind, monitor: Option<&str>) -> AppResult<bool> {
    match display_windows::current() {
      Some(windows) => windows.toggle(kind, monitor),
      None => not_wired("toggleWindow"),
    }
  }

  fn place_window(&self, kind: WindowKind, monitor: Option<&str>) {
    if let Some(windows) = display_windows::current() {
      windows.place(kind, monitor);
    }
  }

  fn list_displays(&self) -> AppResult<Vec<DisplayInfo>> {
    // Empty until the window opens; `wiring` asks again then.
    let displays = self
      .window_now()
      .and_then(|window| window.window().with_winit_window(list_monitors));
    let displays = displays.unwrap_or_default().into_iter();
    Ok(displays.map(|(info, _)| info).collect())
  }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
  use super::*;

  #[test]
  fn appdesktop_display_labels() {
    let bounds = ScreenRect {
      x: 0,
      y: 0,
      width: 1920,
      height: 1080,
    };
    assert_eq!(
      display_label(0, bounds, true),
      "Display 1 (1920×1080) — Primary"
    );
    assert_eq!(display_label(1, bounds, false), "Display 2 (1920×1080)");
  }

  #[test]
  fn appdesktop_without_a_window() {
    let shell = NativeShell {
      window: FocusSlot::default(),
    };
    shell.minimize();
    shell.toggle_maximized();
    // The state asks once before the window opens: that is no error to show.
    assert_eq!(shell.list_displays().unwrap(), []);
  }
}
