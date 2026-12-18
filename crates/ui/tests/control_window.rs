//! tests/control_window -- headless integration tests for the Control Studio window & M0 lockdown.
//! Layer: tests  Rank: test (drives ui::ControlHandle through the Slint event path)
//! Invariant: key and pointer events go through slint::platform::WindowEvent, not direct callback calls.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use presenting_ui::ControlHandle;
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, LogicalSize, Model, SharedString};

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
    .set_size(LogicalSize::new(1440.0, 900.0));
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
fn bare_f5_sets_last_shortcut_to_f5() {
  let handle = make_handle();
  tap(&handle, &f5());
  assert_eq!(handle.last_shortcut(), "F5");
  assert_eq!(handle.session_token(), TOKEN);
}

#[test]
fn output_toggle_starts_off_like_react() {
  let handle = make_handle();
  assert!(!handle.window().get_output_open());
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

#[test]
fn studio_shell_populates_mock_models_and_switches_theme_and_slides() {
  let handle = make_handle();
  let win = handle.window();

  assert_eq!(win.get_menubar_menus().row_count(), 6);
  assert_eq!(win.get_service_items().row_count(), 6);
  assert_eq!(win.get_slides().row_count(), 12);
  assert_eq!(win.get_songs().row_count(), 6);
  assert_eq!(win.get_decks().row_count(), 4);
  assert_eq!(win.get_media_items().row_count(), 6);
  assert_eq!(win.get_templates().row_count(), 5);
  assert_eq!(win.get_timers().row_count(), 4);

  // Dark default, flips cleanly to Light and back.
  assert!(!handle.is_light_theme());
  handle.set_light_theme(true);
  assert!(handle.is_light_theme());
  handle.set_light_theme(false);

  // Selecting slide 2 ("My chains are gone,") updates the mock preview lines.
  win.invoke_slide_selected(2);
  assert_eq!(win.get_active_slide_index(), 2);
  assert_eq!(win.get_live_line_1(), "My chains are gone,");

  // Stepping forward moves to slide 3; Next Group jumps to Verse 2 (slide 4).
  win.invoke_step_slide(1);
  assert_eq!(win.get_active_slide_index(), 3);
  win.invoke_next_group_clicked();
  assert_eq!(win.get_active_slide_index(), 4);
  assert_eq!(win.get_live_line_1(), "'Twas grace that taught");

  // Gallery, BottomBin collapse, and Show/Edit/Stage modes toggle cleanly.
  win.set_gallery_open(true);
  assert!(win.get_gallery_open());
  win.set_gallery_open(false);
  win.set_bottom_bin_collapsed(true);
  assert!(win.get_bottom_bin_collapsed());
  win.set_active_mode(1);
  assert_eq!(win.get_active_mode(), 1);
  win.set_active_mode(2);
  assert_eq!(win.get_active_mode(), 2);
  win.set_active_mode(0);
  assert_eq!(win.get_slides().row_data(0).unwrap().number_label, "01");
}
