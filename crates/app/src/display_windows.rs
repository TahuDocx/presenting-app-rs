//! presenting_app::display_windows -- The audience outputs, Stage and Confidence: opens, places and closes their windows.
//! Layer: app  Rank: 4 (presenting_ui, presenting_stage, winit; React `infra/output-window.ts`)
//! Invariant: lives on the UI thread; full screen only on a display that is not the main one; Control
//!   keeps the keyboard.

use std::cell::RefCell;
use std::rc::{Rc, Weak};
use std::sync::{self, Arc};
use std::time::Duration;

use presenting_core::displays::{
  DisplayInfo, ScreenRect, compute_windowed_output_bounds, pick_output_display,
};
use presenting_core::ports::layouts::LayoutsPort;
use presenting_core::screens::{MAIN_SCREEN_ID, SECOND_SCREEN_ID};
use presenting_core::types::{ConfidenceLayout, default_confidence_layout};
use presenting_core::workspace::WindowKind;
use presenting_core::{AppError, AppErrorCode, AppResult};
use presenting_stage::stage_display::StageDisplay;
use presenting_ui::bind::Studio;
use presenting_ui::{ControlHandle, ControlWindow, DisplayWindow};
use slint::winit_030::WinitWindowAccessor;
use slint::winit_030::winit::dpi::{LogicalPosition, LogicalSize, PhysicalPosition, PhysicalSize};
use slint::winit_030::winit::monitor::MonitorHandle;
use slint::winit_030::winit::window::{Fullscreen, Window, WindowButtons};
use slint::{CloseRequestResponse, ComponentHandle, Timer, TimerMode};

use crate::backend::AppBackend;
use crate::backend::desktop::list_monitors;

/// How often the list of displays is compared: winit does not tell when one comes or goes.
const LOOK: Duration = Duration::from_secs(1);

thread_local! {
  /// The shell is shared between threads, so it finds the windows here.
  static CURRENT: RefCell<Weak<DisplayWindows>> = const { RefCell::new(Weak::new()) };
}

/// Title of a window, and how far it moves down and right when it does not fill a display, so that the
/// windows do not cover each other.
fn look_of(kind: WindowKind) -> (&'static str, i32) {
  match kind {
    WindowKind::Output => ("Audience Output", 0),
    WindowKind::Second => ("Audience Output 2", 0), // fixed: OBS finds a window by its title
    WindowKind::Stage => ("Stage Display", 36),
    WindowKind::Confidence => ("Confidence Display", 72),
  }
}

/// The windows whose display `kind` must leave alone.
fn windows_before(kind: WindowKind) -> &'static [WindowKind] {
  match kind {
    WindowKind::Second => &[], // it fills only the display chosen for it
    WindowKind::Output => &[WindowKind::Second],
    WindowKind::Stage => &[WindowKind::Second, WindowKind::Output],
    WindowKind::Confidence => &[WindowKind::Second, WindowKind::Output, WindowKind::Stage],
  }
}

/// Where a display window goes.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Placement {
  /// Over the whole display with this id.
  Fullscreen(String),
  /// A movable window here, in logical pixels.
  Windowed(ScreenRect),
  /// A movable window of 1920x1080 real pixels with its corner here, in logical pixels: what a program like
  /// OBS captures is as large as the window.
  FullHd { x: i32, y: i32 },
}

/// The place of the window `kind`; `None` when no display is known. The user's choice `preferred` wins
/// over `taken`, the displays that other windows fill.
fn placement(
  displays: &[DisplayInfo],
  kind: WindowKind,
  preferred: Option<&str>,
  taken: &[&str],
) -> Option<Placement> {
  let is_second = kind == WindowKind::Second;
  let is_chosen = displays
    .iter()
    .any(|display| Some(display.id.as_str()) == preferred);
  if (is_chosen || !is_second)
    && let Some(display) = pick_output_display(displays, preferred, taken)
  {
    return Some(Placement::Fullscreen(display.id.clone()));
  }
  let main = displays.iter().find(|display| display.is_primary);
  let main = main.or(displays.first())?;
  if is_second {
    let (x, y) = (main.work_area.x, main.work_area.y);
    return Some(Placement::FullHd { x, y });
  }
  let bounds = compute_windowed_output_bounds(main.work_area, look_of(kind).1);
  Some(Placement::Windowed(bounds))
}

/// Scale factor of the main display.
fn main_scale(monitors: &[(DisplayInfo, MonitorHandle)]) -> Option<f64> {
  let main = monitors.iter().find(|(info, _)| info.is_primary);
  Some(main.or(monitors.first())?.1.scale_factor())
}

/// A `Placement` in screen pixels.
struct Spot {
  position: PhysicalPosition<i32>,
  size: PhysicalSize<u32>,
  /// The display to fill, with its id.
  monitor: Option<(String, MonitorHandle)>,
}

impl Spot {
  fn find(monitors: &[(DisplayInfo, MonitorHandle)], place: Placement) -> Option<Self> {
    match place {
      Placement::Fullscreen(id) => {
        let (_, monitor) = monitors.iter().find(|(info, _)| info.id == id)?;
        Some(Self {
          position: monitor.position(),
          size: monitor.size(),
          monitor: Some((id, monitor.clone())),
        })
      }
      Placement::Windowed(rect) => {
        let scale = main_scale(monitors)?;
        Some(Self {
          position: LogicalPosition::new(rect.x, rect.y).to_physical(scale),
          size: LogicalSize::new(rect.width, rect.height).to_physical(scale),
          monitor: None,
        })
      }
      Placement::FullHd { x, y } => Some(Self {
        position: LogicalPosition::new(x, y).to_physical(main_scale(monitors)?),
        size: PhysicalSize::new(1920, 1080),
        monitor: None,
      }),
    }
  }

  fn display_id(&self) -> Option<String> {
    self.monitor.as_ref().map(|(id, _)| id.clone())
  }

  /// Move an open window here.
  fn apply(&self, window: &Window) {
    let is_full = window.fullscreen().is_some();
    let Some((_, monitor)) = &self.monitor else {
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

/// A window that is open.
struct Open {
  kind: WindowKind,
  window: DisplayWindow,
  /// The display it fills.
  display_id: Option<String>,
}

/// The display windows of the running app.
pub(crate) struct DisplayWindows {
  control: slint::Weak<ControlWindow>,
  studio: Weak<Studio>,
  backend: sync::Weak<AppBackend>,
  open: RefCell<Vec<Open>>,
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
    open: RefCell::default(),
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
  /// The window `kind`, while it is open.
  pub(crate) fn window(&self, kind: WindowKind) -> Option<DisplayWindow> {
    let open = self.open.borrow();
    let open = open.iter().find(|open| open.kind == kind);
    open.map(|open| open.window.clone_strong())
  }

  /// Open the window `kind`, or close it when it is open; true when it is open now.
  ///
  /// # Errors
  /// Returns `Internal` when the window cannot be created.
  pub(crate) fn toggle(&self, kind: WindowKind, preferred: Option<&str>) -> AppResult<bool> {
    if self.close(kind) {
      return Ok(false);
    }
    let failed = |err: slint::PlatformError| AppError::new(AppErrorCode::Internal, err.to_string());
    let window = DisplayWindow::new().map_err(failed)?;
    window.set_window_title(look_of(kind).0.into());
    window.set_is_movable(true);
    let weak = window.as_weak();
    window.on_drag_started(move || {
      if let Some(window) = weak.upgrade() {
        let window = window.window();
        window.with_winit_window(|window| window.drag_window().is_ok());
      }
    });
    window.window().on_close_requested(move || {
      // Later: the window must not be dropped inside its own callback.
      Timer::single_shot(Duration::ZERO, move || {
        if let Some(windows) = current() {
          windows.closed_by_system(kind);
        }
      });
      CloseRequestResponse::HideWindow
    });
    // Before it shows, so that it never flashes up at another place.
    let spot = self.spot(kind, preferred);
    if let Some(spot) = &spot {
      let (at, size) = (spot.position, spot.size);
      let inner = window.window();
      inner.set_position(slint::PhysicalPosition::new(at.x, at.y));
      inner.set_size(slint::PhysicalSize::new(size.width, size.height));
    }
    window.show().map_err(failed)?;
    self.show_picture(kind, Some(&window));
    let weak = window.as_weak();
    self.open.borrow_mut().push(Open {
      kind,
      window,
      display_id: spot.and_then(|spot| spot.display_id()),
    });
    let preferred = preferred.map(ToString::to_string);
    let _ = slint::spawn_local(async move {
      let is_open = match weak.upgrade() {
        Some(window) => window.window().winit_window().await.is_ok(),
        None => false,
      };
      if let Some(windows) = current().filter(|_| is_open) {
        windows.keep_from_minimizing(kind);
        windows.place(kind, preferred.as_deref());
        windows.focus_control();
      }
    });
    Ok(true)
  }

  /// Take the minimize button from the second output: a click on it in the taskbar would minimize the window,
  /// and Windows draws no minimized one, so a program that captures it would show a still picture.
  fn keep_from_minimizing(&self, kind: WindowKind) {
    if let Some(window) = self.window(kind).filter(|_| kind == WindowKind::Second) {
      let buttons = WindowButtons::all() - WindowButtons::MINIMIZE;
      window
        .window()
        .with_winit_window(|window| window.set_enabled_buttons(buttons));
    }
  }

  /// Put the window `kind`, if it is open, on its display: over all of it, or as a window on the main one.
  /// Control keeps the keyboard when it has it; Windows gives it to a window that becomes full screen.
  pub(crate) fn place(&self, kind: WindowKind, preferred: Option<&str>) {
    let Some(window) = self.window(kind) else {
      return;
    };
    let Some(spot) = self.spot(kind, preferred) else {
      return;
    };
    let mut open = self.open.borrow_mut();
    if let Some(open) = open.iter_mut().find(|open| open.kind == kind) {
      open.display_id = spot.display_id();
    }
    drop(open); // moving a window can call back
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

  /// Where the window `kind` belongs now.
  fn spot(&self, kind: WindowKind, preferred: Option<&str>) -> Option<Spot> {
    let monitors = self.monitors();
    let displays: Vec<DisplayInfo> = monitors.iter().map(|(info, _)| info.clone()).collect();
    let open = self.open.borrow();
    let before = open
      .iter()
      .filter(|open| windows_before(kind).contains(&open.kind));
    let taken: Vec<&str> = before
      .filter_map(|open| open.display_id.as_deref())
      .collect();
    Spot::find(&monitors, placement(&displays, kind, preferred, &taken)?)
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

  /// Draw the picture of `kind` in `window` from now on, or no longer.
  fn show_picture(&self, kind: WindowKind, window: Option<&DisplayWindow>) {
    let Some(studio) = self.studio.upgrade() else {
      return;
    };
    let renderer: fn(&Self) -> StageDisplay = match kind {
      WindowKind::Output => return studio.set_output_window(MAIN_SCREEN_ID, window),
      WindowKind::Second => return studio.set_output_window(SECOND_SCREEN_ID, window),
      WindowKind::Stage => |_| StageDisplay::new(),
      WindowKind::Confidence => |me| StageDisplay::confidence(me.confidence_layout()),
    };
    studio.set_text_window(
      kind,
      window.map(|window| (window, Box::new(renderer(self)) as _)),
    );
  }

  /// The layout file of the library, which the first call writes; the default when it cannot be read.
  fn confidence_layout(&self) -> ConfidenceLayout {
    let layout = self.backend.upgrade().map(|be| be.get_confidence_layout());
    match layout {
      Some(Ok(layout)) => layout,
      Some(Err(error)) => {
        tracing::warn!(message = %error.message, "Could not read the Confidence layout");
        default_confidence_layout()
      }
      None => default_confidence_layout(),
    }
  }

  /// Close the window `kind`; false when it was not open.
  fn close(&self, kind: WindowKind) -> bool {
    let mut open = self.open.borrow_mut();
    let Some(at) = open.iter().position(|open| open.kind == kind) else {
      return false;
    };
    let closed = open.remove(at);
    drop(open);
    self.show_picture(kind, None);
    let _ = closed.window.hide();
    true
  }

  fn closed_by_system(&self, kind: WindowKind) {
    if self.close(kind)
      && let Some(backend) = self.backend.upgrade()
    {
      backend.window_closed(kind);
    }
  }

  /// Place the windows again and refresh the menus when a display came, went or changed.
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

  fn full(id: &str) -> Option<Placement> {
    Some(Placement::Fullscreen(id.to_string()))
  }

  fn window_at(x: i32, y: i32) -> Option<Placement> {
    Some(Placement::Windowed(ScreenRect {
      x,
      y,
      width: 960,
      height: 540,
    }))
  }

  #[test]
  fn output_fills_a_second_display_and_falls_back_to_a_window() {
    let [main, projector, tv] = [
      display("main", true, 0),
      display("projector", false, 1920),
      display("tv", false, -1920),
    ];
    let placement =
      |displays: &[_], preferred| placement(displays, WindowKind::Output, preferred, &[]);
    let window = window_at(480, 270);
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

  #[test]
  fn the_second_output_takes_only_the_display_chosen_for_it() {
    let [main, projector, tv] = [
      display("main", true, 0),
      display("projector", false, 1920),
      display("tv", false, -1920),
    ];
    let displays = [main, projector, tv];
    let place = |preferred| placement(&displays, WindowKind::Second, preferred, &[]);
    let window = Some(Placement::FullHd { x: 0, y: 0 });
    assert_eq!(place(None), window, "a window, never a display by itself");
    assert_eq!(place(Some("tv")), full("tv"));
    assert_eq!(place(Some("unplugged")), window);
    assert_eq!(place(Some("main")), window, "Control must stay visible");

    // The others keep off its display.
    assert_eq!(windows_before(WindowKind::Second), []);
    for kind in [
      WindowKind::Output,
      WindowKind::Stage,
      WindowKind::Confidence,
    ] {
      assert!(
        windows_before(kind).contains(&WindowKind::Second),
        "{kind:?}"
      );
    }
    let output = placement(&displays, WindowKind::Output, None, &["projector"]);
    assert_eq!(output, full("tv"));
  }

  #[test]
  fn stage_keeps_off_the_display_of_output() {
    let [main, projector, tv] = [
      display("main", true, 0),
      display("projector", false, 1920),
      display("tv", false, -1920),
    ];
    let place = |displays: &[_], preferred, taken: &[&str]| {
      placement(displays, WindowKind::Stage, preferred, taken)
    };
    let three = [main.clone(), projector.clone(), tv];
    assert_eq!(place(&three, None, &["projector"]), full("tv"));
    assert_eq!(place(&three, None, &[]), full("projector"));
    // One projector, and Output has it: a window beside the one of Output.
    let two = [main, projector];
    assert_eq!(place(&two, None, &["projector"]), window_at(516, 306));
    // The operator's own choice counts, as in React.
    let chosen = place(&two, Some("projector"), &["projector"]);
    assert_eq!(chosen, full("projector"));
  }

  #[test]
  fn confidence_keeps_off_the_displays_of_output_and_stage() {
    let [main, projector, tv] = [
      display("main", true, 0),
      display("projector", false, 1920),
      display("tv", false, -1920),
    ];
    let displays = [main, projector, tv];
    let place = |taken: &[&str]| placement(&displays, WindowKind::Confidence, None, taken);
    assert_eq!(place(&["projector"]), full("tv"));
    assert_eq!(place(&["projector", "tv"]), window_at(552, 342));
    let before = windows_before(WindowKind::Confidence);
    assert_eq!(
      before,
      [WindowKind::Second, WindowKind::Output, WindowKind::Stage]
    );
  }
}
