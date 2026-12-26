//! View menu chosen with the pointer: theme and mode stay after the next refresh.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::rc::Rc;
use std::sync::Arc;

use i_slint_backend_testing::ElementHandle;
use presenting_core::settings::{LibrarySettings, Theme};
use presenting_core::workspace::StudioMode;
use presenting_ui::bind::Studio;
use presenting_ui::{ControlWindow, Tokens};
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, LogicalSize};
use support::FakeBackend;

fn open() -> (Arc<FakeBackend>, ControlWindow, Rc<Studio>) {
  i_slint_backend_testing::init_no_event_loop();
  let backend = Arc::new(FakeBackend::new());
  let window = ControlWindow::new().unwrap();
  window.window().set_size(LogicalSize::new(1440.0, 900.0));
  let studio = Studio::new(&window, backend.clone());
  (backend, window, studio)
}

fn left(window: &ControlWindow, x: f32, y: f32) {
  let position = LogicalPosition::new(x, y);
  let button = PointerEventButton::Left;
  let window = window.window();
  window.dispatch_event(WindowEvent::PointerMoved { position });
  window.dispatch_event(WindowEvent::PointerPressed { position, button });
  window.dispatch_event(WindowEvent::PointerReleased { position, button });
}

/// Open the View menu and click the point `y` px below its first row's top.
fn choose_view(window: &ControlWindow, y: f32) {
  let trigger = ElementHandle::find_by_element_type_name(window, "MenubarTrigger")
    .nth(2)
    .unwrap();
  let at = trigger.absolute_position();
  left(window, at.x + 10.0, at.y + 10.0);
  // The menu starts 4 px below the trigger and has 5 px padding.
  left(window, at.x + 40.0, at.y + trigger.size().height + 9.0 + y);
}

// Rows are 28 px: Show, Edit, Stage, a 9 px separator, Toggle Bottom Bin, Toggle Theme.
const EDIT: f32 = 28.0 + 14.0;
const STAGE: f32 = 2.0 * 28.0 + 14.0;
const THEME: f32 = 4.0 * 28.0 + 9.0 + 14.0;

#[test]
fn toggle_theme_is_saved_and_stays() {
  let (backend, window, studio) = open();
  let light = LibrarySettings {
    theme: Theme::Light,
    ..LibrarySettings::default()
  };
  backend.ok("saveLibrarySettings", serde_json::to_value(light).unwrap());
  choose_view(&window, THEME);
  assert_eq!(backend.calls_to("saveLibrarySettings").len(), 1);
  studio.dispatch(|_, _| {});
  assert!(window.global::<Tokens>().get_is_light());
}

#[test]
fn modes_reach_the_state_and_stay() {
  let (_backend, window, studio) = open();
  choose_view(&window, EDIT);
  assert_eq!(studio.state().mode, StudioMode::Edit);
  window.set_gallery_open(true);
  choose_view(&window, STAGE);
  assert!(!window.get_gallery_open());
  studio.dispatch(|_, _| {});
  assert_eq!(window.get_active_mode(), 2);
}
