//! presenting_app::display_windows -- The Output window: opens, places and closes it.
//! Layer: app  Rank: 4 (presenting_ui, winit; React `infra/output-window.ts`)
//! Invariant: lives on the UI thread; full screen only on a display that is not the main one; Control
//!   keeps the keyboard.

use std::cell::RefCell;
use std::rc::{Rc, Weak};
use std::sync::{self, Arc};
use std::time::Duration;

use presenting_core::displays::{
  DisplayInfo, ScreenRect, compute_windowed_output_bounds, pick_output_display,
};
use presenting_core::workspace::WindowKind;
use presenting_core::{AppError, AppErrorCode, AppResult};
use presenting_ui::bind::Studio;
use presenting_ui::{ControlHandle, ControlWindow, DisplayWindow};
use slint::winit_030::WinitWindowAccessor;
use slint::winit_030::winit::dpi::{LogicalPosition, LogicalSize, PhysicalPosition, PhysicalSize};
use slint::winit_030::winit::monitor::MonitorHandle;
use slint::winit_030::winit::window::{Fullscreen, Window};
use slint::{CloseRequestResponse, ComponentHandle, Timer, TimerMode};

use crate::backend::AppBackend;
use crate::backend::desktop::list_monitors;

/// How often the list of displays is compared: winit does not tell when one comes or goes.
const LOOK: Duration = Duration::from_secs(1);

thread_local! {
  /// The shell is shared between threads, so it finds the windows here.
  static CURRENT: RefCell<Weak<DisplayWindows>> = const { RefCell::new(Weak::new()) };
}

/// Where a display window goes.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Placement {
  /// Over the whole display with this id.
  Fullscreen(String),
  /// A movable window here, in logical pixels.
  Windowed(ScreenRect),
}

/// The place of the Output window; `None` when no display is known.
fn placement(displays: &[DisplayInfo], preferred: Option<&str>) -> Option<Placement> {
  if let Some(display) = pick_output_display(displays, preferred, &[]) {
    return Some(Placement::Fullscreen(display.id.clone()));
  }
  let main = displays.iter().find(|display| display.is_primary);
  let main = main.or(displays.first())?;
  let bounds = compute_windowed_output_bounds(main.work_area, 0);
  Some(Placement::Windowed(bounds))
}

/// A `Placement` in screen pixels.
struct Spot {
  position: PhysicalPosition<i32>,
  size: PhysicalSize<u32>,
  /// The display to fill.
  monitor: Option<MonitorHandle>,
}

impl Spot {
  fn find(monitors: &[(DisplayInfo, MonitorHandle)], preferred: Option<&str>) -> Option<Self> {
    let displays: Vec<DisplayInfo> = monitors.iter().map(|(info, _)| info.clone()).collect();
    match placement(&displays, preferred)? {
      Placement::Fullscreen(id) => {
        let (_, monitor) = monitors.iter().find(|(info, _)| info.id == id)?;
        Some(Self {
          position: monitor.position(),
          size: monitor.size(),
          monitor: Some(monitor.clone()),
        })
      }
      Placement::Windowed(rect) => {
        let main = monitors.iter().find(|(info, _)| info.is_primary);
        let scale = main.or(monitors.first())?.1.scale_factor();
        Some(Self {
          position: LogicalPosition::new(rect.x, rect.y).to_physical(scale),
          size: LogicalSize::new(rect.width, rect.height).to_physical(scale),
          monitor: None,
        })
      }
    }
  }

  /// Move an open window here.
  fn apply(&self, window: &Window) {
    let is_full = window.fullscreen().is_some();
    let Some(monitor) = &self.monitor else {
      window.set_fullscreen(None);
      window.set_outer_position(self.position);
      let _ = window.request_inner_size(self.size);
      return;
    };
    let is_at = window.outer_position().is_ok_and(|at| at == self.position);
    if is_full && is_at && window.inner_size() == self.size {
      return;
    }
    // winit ignores the same display again, also when that display has another size now.
    window.set_fullscreen(None);
    window.set_fullscreen(Some(Fullscreen::Borderless(Some(monitor.clone()))));
  }
}

/// The display windows of the running app.
pub(crate) struct DisplayWindows {
  control: slint::Weak<ControlWindow>,
  studio: Weak<Studio>,
  backend: sync::Weak<AppBackend>,
  output: RefCell<Option<DisplayWindow>>,
  /// The displays at the last look; empty before the first one.
  displays: RefCell<Vec<DisplayInfo>>,
  look: Timer,
}

/// The windows of this thread's app, while it runs.
pub(crate) fn current() -> Option<Rc<DisplayWindows>> {
  CURRENT.with_borrow(Weak::upgrade)
}

/// Make the display windows of `handle` available through `current`, as long as the result lives.
///
/// # Side Effects
/// Starts to look at the displays once a second.
pub(crate) fn install(handle: &ControlHandle, backend: &Arc<AppBackend>) -> Rc<DisplayWindows> {
  let windows = Rc::new(DisplayWindows {
    control: handle.window().as_weak(),
    studio: Rc::downgrade(handle.studio()),
    backend: Arc::downgrade(backend),
    output: RefCell::default(),
    displays: RefCell::default(),
    look: Timer::default(),
  });
  let me = Rc::downgrade(&windows);
  windows.look.start(TimerMode::Repeated, LOOK, move || {
    if let Some(windows) = me.upgrade() {
      windows.look_at_displays();
    }
  });
  CURRENT.set(Rc::downgrade(&windows));
  windows
}

impl DisplayWindows {
  /// The Output window, while it is open.
  pub(crate) fn output_window(&self) -> Option<DisplayWindow> {
    let output = self.output.borrow();
    output.as_ref().map(ComponentHandle::clone_strong)
  }

  /// Open the Output window, or close it when it is open; true when it is open now.
  ///
  /// # Errors
  /// Returns `Internal` when the window cannot be created.
  pub(crate) fn toggle(&self, preferred: Option<&str>) -> AppResult<bool> {
    if self.close() {
      return Ok(false);
    }
    let failed = |err: slint::PlatformError| AppError::new(AppErrorCode::Internal, err.to_string());
    let window = DisplayWindow::new().map_err(failed)?;
    window.set_window_title("Audience Output".into());
    window.set_is_movable(true);
    let weak = window.as_weak();
    window.on_drag_started(move || {
      if let Some(window) = weak.upgrade() {
        let window = window.window();
        window.with_winit_window(|window| window.drag_window().is_ok());
      }
    });
    window.window().on_close_requested(|| {
      // Later: the window must not be dropped inside its own callback.
      Timer::single_shot(Duration::ZERO, || {
        if let Some(windows) = current() {
          windows.closed_by_system();
        }
      });
      CloseRequestResponse::HideWindow
    });
    // Before it shows, so that it never flashes up at another place.
    if let Some(spot) = Spot::find(&self.monitors(), preferred) {
      let (at, size) = (spot.position, spot.size);
      let inner = window.window();
      inner.set_position(slint::PhysicalPosition::new(at.x, at.y));
      inner.set_size(slint::PhysicalSize::new(size.width, size.height));
    }
    window.show().map_err(failed)?;
    if let Some(studio) = self.studio.upgrade() {
      studio.set_output_window(Some(&window));
    }
    let weak = window.as_weak();
    self.output.replace(Some(window));
    let preferred = preferred.map(ToString::to_string);
    let _ = slint::spawn_local(async move {
      let is_open = match weak.upgrade() {
        Some(window) => window.window().winit_window().await.is_ok(),
        None => false,
      };
      if let Some(windows) = current().filter(|_| is_open) {
        windows.place(preferred.as_deref());
        windows.focus_control();
      }
    });
    Ok(true)
  }

  /// Put the open Output window on its display: over all of it, or as a window on the main one.
  /// Control keeps the keyboard when it has it; Windows gives it to a window that becomes full screen.
  pub(crate) fn place(&self, preferred: Option<&str>) {
    let spot = Spot::find(&self.monitors(), preferred);
    if let (Some(window), Some(spot)) = (self.output_window(), spot) {
      let control = self.control.upgrade();
      let has_keyboard = control.and_then(|c| c.window().with_winit_window(Window::has_focus));
      window.set_is_movable(spot.monitor.is_none());
      window
        .window()
        .with_winit_window(|window| spot.apply(window));
      if has_keyboard == Some(true) {
        self.focus_control();
      }
    }
  }

  fn monitors(&self) -> Vec<(DisplayInfo, MonitorHandle)> {
    let control = self.control.upgrade();
    let monitors = control.and_then(|control| control.window().with_winit_window(list_monitors));
    monitors.unwrap_or_default()
  }

  /// A new window takes the keyboard; the operator's keys belong to Control.
  fn focus_control(&self) {
    if let Some(control) = self.control.upgrade() {
      control
        .window()
        .with_winit_window(|window| window.focus_window());
    }
  }

  /// Close the Output window; false when none was open.
  fn close(&self) -> bool {
    let Some(window) = self.output.take() else {
      return false;
    };
    if let Some(studio) = self.studio.upgrade() {
      studio.set_output_window(None);
    }
    let _ = window.hide();
    true
  }

  fn closed_by_system(&self) {
    if self.close()
      && let Some(backend) = self.backend.upgrade()
    {
      backend.window_closed(WindowKind::Output);
    }
  }

  /// Place the window again and refresh the menus when a display came, went or changed.
  fn look_at_displays(&self) {
    let now: Vec<_> = self.monitors().into_iter().map(|(info, _)| info).collect();
    if now.is_empty() || *self.displays.borrow() == now {
      return;
    }
    let before = self.displays.replace(now);
    if before.is_empty() {
      return; // the first look
    }
    if let Some(backend) = self.backend.upgrade() {
      backend.place_windows();
    }
    if let Some(studio) = self.studio.upgrade() {
      studio.dispatch(|state, be| state.load_displays(be));
    }
  }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
  use super::*;

  fn display(id: &str, is_primary: bool, x: i32) -> DisplayInfo {
    let bounds = ScreenRect {
      x,
      y: 0,
      width: 1920,
      height: 1080,
    };
    DisplayInfo {
      id: id.to_string(),
      label: String::new(),
      bounds,
      work_area: bounds,
      is_primary,
    }
  }

  #[test]
  fn output_fills_a_second_display_and_falls_back_to_a_window() {
    let [main, projector, tv] = [
      display("main", true, 0),
      display("projector", false, 1920),
      display("tv", false, -1920),
    ];
    let full = |id: &str| Some(Placement::Fullscreen(id.to_string()));
    let window = Some(Placement::Windowed(ScreenRect {
      x: 480,
      y: 270,
      width: 960,
      height: 540,
    }));
    let all = [projector.clone(), main.clone(), tv];
    assert_eq!(placement(&all, None), full("projector"));
    assert_eq!(placement(&all, Some("tv")), full("tv"));
    // The chosen display was unplugged: another one, then a window on the main display.
    let two = [main.clone(), projector];
    assert_eq!(placement(&two, Some("tv")), full("projector"));
    assert_eq!(placement(&[main], Some("tv")), window);
    // The main display was chosen: Control must stay visible.
    assert_eq!(placement(&all, Some("main")), window);
    assert_eq!(placement(&[], None), None);
  }
}
