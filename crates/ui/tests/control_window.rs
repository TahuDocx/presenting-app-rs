//! tests/control_window -- headless integration tests for the control window.
//! Layer: tests  Rank: test (drives ui::ControlHandle through the Slint event path)
//! Invariant: key and pointer events go through slint::platform::WindowEvent, not direct callback calls.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use presenting_ui::ControlHandle;
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, SharedString};

const TOKEN: &str = "test-session-token";
const DATA_DIR: &str = "C:/tmp/presenting-test";

/// The F5 key as Slint delivers it in key text (a private-use character).
fn f5() -> String {
  let text: SharedString = Key::F5.into();
  text.to_string()
}

/// Builds a control window on the headless test backend and gives it keyboard focus.
fn make_handle() -> ControlHandle {
  i_slint_backend_testing::init_no_event_loop();
  let handle = ControlHandle::new(TOKEN, DATA_DIR, false).expect("control window");
  handle
    .window()
    .window()
    .dispatch_event(WindowEvent::WindowActiveChanged(true));
  handle
}

/// Sends one key press followed by its release.
fn tap(handle: &ControlHandle, text: &str) {
  let window = handle.window().window();
  let text = SharedString::from(text);
  window.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
  window.dispatch_event(WindowEvent::KeyReleased { text });
}

/// Holds a modifier, taps a key, then releases the modifier.
fn tap_with_modifier(handle: &ControlHandle, modifier: Key, text: &str) {
  let window = handle.window().window();
  let modifier_text: SharedString = modifier.into();
  window.dispatch_event(WindowEvent::KeyPressed {
    text: modifier_text.clone(),
  });
  tap(handle, text);
  window.dispatch_event(WindowEvent::KeyReleased {
    text: modifier_text,
  });
}

/// Sends a right-button click at a logical position.
fn right_click(handle: &ControlHandle, x: f32, y: f32) {
  let window = handle.window().window();
  let position = LogicalPosition::new(x, y);
  window.dispatch_event(WindowEvent::PointerMoved { position });
  window.dispatch_event(WindowEvent::PointerPressed {
    position,
    button: PointerEventButton::Right,
  });
  window.dispatch_event(WindowEvent::PointerReleased {
    position,
    button: PointerEventButton::Right,
  });
}

#[test]
fn bare_f5_sets_last_shortcut_to_f5() {
  let handle = make_handle();
  tap(&handle, &f5());
  assert_eq!(handle.last_shortcut(), "F5");
  assert_eq!(handle.session_token(), TOKEN);
}

#[test]
fn ctrl_f_sets_last_shortcut_to_ctrl_f() {
  let handle = make_handle();
  tap_with_modifier(&handle, Key::Control, "f");
  assert_eq!(handle.last_shortcut(), "Ctrl+F");
}

#[test]
fn ctrl_f5_sets_last_shortcut_to_ctrl_f5() {
  let handle = make_handle();
  tap_with_modifier(&handle, Key::Control, &f5());
  assert_eq!(handle.last_shortcut(), "Ctrl+F5");
}

#[test]
fn ctrl_r_leaves_last_shortcut_and_token_unchanged() {
  let handle = make_handle();
  tap(&handle, &f5());
  tap_with_modifier(&handle, Key::Control, "r");
  assert_eq!(handle.last_shortcut(), "F5");
  assert_eq!(handle.session_token(), TOKEN);
}

#[test]
fn ctrl_shift_r_leaves_last_shortcut_and_token_unchanged() {
  let handle = make_handle();
  tap(&handle, &f5());
  let window = handle.window().window();
  let control: SharedString = Key::Control.into();
  let shift: SharedString = Key::Shift.into();
  window.dispatch_event(WindowEvent::KeyPressed {
    text: control.clone(),
  });
  window.dispatch_event(WindowEvent::KeyPressed {
    text: shift.clone(),
  });
  tap(&handle, "R");
  window.dispatch_event(WindowEvent::KeyReleased { text: shift });
  window.dispatch_event(WindowEvent::KeyReleased { text: control });
  assert_eq!(handle.last_shortcut(), "F5");
  assert_eq!(handle.session_token(), TOKEN);
}

#[test]
fn right_click_in_body_opens_context_menu() {
  let handle = make_handle();
  assert!(!handle.is_context_menu_open());
  right_click(&handle, 200.0, 200.0);
  assert!(handle.is_context_menu_open());
}

#[test]
fn left_click_outside_menu_closes_context_menu() {
  let handle = make_handle();
  right_click(&handle, 200.0, 200.0);
  assert!(handle.is_context_menu_open());
  left_click(&handle, 600.0, 600.0);
  assert!(!handle.is_context_menu_open());
}

/// Sends a left-button click at a logical position.
fn left_click(handle: &ControlHandle, x: f32, y: f32) {
  let window = handle.window().window();
  let position = LogicalPosition::new(x, y);
  window.dispatch_event(WindowEvent::PointerMoved { position });
  window.dispatch_event(WindowEvent::PointerPressed {
    position,
    button: PointerEventButton::Left,
  });
  window.dispatch_event(WindowEvent::PointerReleased {
    position,
    button: PointerEventButton::Left,
  });
}

#[test]
fn shortcut_label_fills_the_body_so_it_is_never_clipped() {
  // Regression: an implicitly sized label kept the empty string's preferred width under the Skia
  // renderer and showed a ~3 px sliver of "Ctrl+F5". The headless backend measures text
  // differently and never showed the sliver, so this test pins the layout rule instead.
  let handle = make_handle();
  handle
    .window()
    .window()
    .set_size(slint::LogicalSize::new(1280.0, 720.0));
  tap_with_modifier(&handle, Key::Control, &f5());
  let find = |id: &str| {
    i_slint_backend_testing::ElementHandle::find_by_element_id(handle.window(), id)
      .next()
      .unwrap_or_else(|| panic!("element {id}"))
  };
  let label = find("ControlWindow::shortcut-label").size();
  let body = find("ControlWindow::body").size();
  assert_eq!(label, body, "label must fill the body");
}
