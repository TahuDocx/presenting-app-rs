//! tests/control_window -- headless integration tests for the Control Studio window & M0 lockdown.
//! Layer: tests  Rank: test (drives ui::ControlHandle through the Slint event path)
//! Invariant: key and pointer events go through slint::platform::WindowEvent, not direct callback calls.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use i_slint_backend_testing::ElementHandle;
use presenting_core::types::{Template, default_template};
use presenting_ui::bind::Studio;
use presenting_ui::mock_data::build_service_items;
use presenting_ui::{ControlHandle, ServiceBridge};
use presenting_ui::{ControlWindow, TemplatesBridge};
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, LogicalSize, Model, SharedString};
use support::FakeBackend;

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

/// Right-clicks the first card of the demo deck.
fn right_click_slide(handle: &ControlHandle) {
  handle.studio().dispatch(|_, _| {});
  right_click(handle, 330.0, 190.0);
}

#[test]
fn right_click_on_a_slide_opens_context_menu() {
  let handle = make_handle();
  assert!(!handle.is_context_menu_open());
  right_click_slide(&handle);
  assert!(handle.is_context_menu_open());
}

#[test]
fn right_click_on_an_empty_area_opens_nothing() {
  let handle = make_handle();
  right_click(&handle, 200.0, 200.0);
  assert!(!handle.is_context_menu_open());
}

#[test]
fn left_click_outside_menu_closes_context_menu() {
  let handle = make_handle();
  right_click_slide(&handle);
  assert!(handle.is_context_menu_open());
  left_click(&handle, 600.0, 600.0);
  assert!(!handle.is_context_menu_open());
}

#[test]
fn studio_shell_populates_mock_models_and_switches_theme() {
  let handle = make_handle();
  let win = handle.window();

  assert_eq!(win.get_menubar_menus().row_count(), 6);
  assert_eq!(win.get_songs().row_count(), 0);
  assert_eq!(win.get_decks().row_count(), 0);
  assert_eq!(win.get_media_items().row_count(), 0);
  assert_eq!(win.get_templates().row_count(), 1); // the state starts with the default one
  assert_eq!(win.get_timers().row_count(), 4);

  // Dark default, flips cleanly to Light and back.
  assert!(!handle.is_light_theme());
  handle.set_light_theme(true);
  assert!(handle.is_light_theme());
  handle.set_light_theme(false);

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
  assert_eq!(win.get_active_mode(), 0);
}

#[test]
fn control_handle_owns_the_studio() {
  let handle = make_handle();
  let studio = handle.studio();
  studio.dispatch(|state, _| state.status_message = "hello".to_string());
  assert_eq!(studio.state().status_message, "hello");
  let answer = studio.backend().delete_song("grace").unwrap_err();
  assert_eq!(answer.message, "Port not wired: deleteSong");
}

fn template(id: &str, name: &str) -> Template {
  Template {
    id: id.to_string(),
    name: name.to_string(),
    ..default_template()
  }
}

/// A studio holding two templates, the first one the default for songs.
fn templates_studio() -> (ControlWindow, Rc<Studio>, Arc<FakeBackend>) {
  i_slint_backend_testing::init_no_event_loop();
  let window = ControlWindow::new().unwrap();
  let be = Arc::new(FakeBackend::new());
  let studio = Studio::new(&window, be.clone());
  studio.dispatch(|state, _| {
    state.templates = vec![
      template("default-center", "Default Center"),
      template("lower-third", "Lower"),
    ];
    state.settings.library.default_templates.song = "default-center".to_string();
  });
  (window, studio, be)
}

fn names(window: &ControlWindow) -> Vec<String> {
  let cards = window.get_templates();
  cards.iter().map(|card| card.name.into()).collect()
}

#[test]
fn bind_templates_cards_show_the_state_and_a_click_applies() {
  let (window, studio, _be) = templates_studio();
  let bridge = window.global::<TemplatesBridge>();
  assert_eq!(names(&window), ["Default Center", "Lower"]);
  let first = window.get_templates().row_data(0).unwrap();
  assert_eq!(first.default_for, "Song");
  assert_eq!(bridge.get_badges().row_data(0).unwrap().row_count(), 1);
  let second = bridge.get_badges().row_data(1).unwrap();
  assert_eq!(second.row_data(0).unwrap(), "Media Text");
  assert_eq!(
    bridge.get_default_names().row_data(0).unwrap(),
    "Default Center"
  );
  bridge.invoke_card_clicked(1);
  assert_eq!(
    studio.state().output.output_state.template.id,
    "lower-third"
  );
  assert!(window.get_templates().row_data(1).unwrap().is_live);
  bridge.invoke_card_double_clicked(0);
  assert_eq!(studio.state().editing_template_id, "default-center");
}

#[test]
fn bind_templates_new_adds_a_card() {
  let (window, _studio, be) = templates_studio();
  let made = serde_json::to_value(template("user-1", "New Template")).unwrap();
  be.ok("saveTemplate", made);
  window.global::<TemplatesBridge>().invoke_new_clicked();
  assert_eq!(names(&window), ["Default Center", "Lower", "New Template"]);
}

/// Centre of the first element with this accessible label.
fn centre_of(handle: &ControlHandle, label: &str) -> (f32, f32) {
  let found = ElementHandle::find_by_accessible_label(handle.window(), label).next();
  let element = found.expect(label);
  let (at, size) = (element.absolute_position(), element.size());
  (at.x + size.width / 2.0, at.y + size.height / 2.0)
}

#[test]
fn window_rust_hears_the_title_bar_and_the_splitter() {
  let handle = make_handle();
  let window = handle.window();
  let log = Rc::new(RefCell::new(Vec::new()));
  let sink = Rc::clone(&log);
  window.on_theme_toggled(move || sink.borrow_mut().push("theme"));
  let sink = Rc::clone(&log);
  window.on_layout_changed(move || sink.borrow_mut().push("layout"));

  let (x, y) = centre_of(&handle, "Switch to Light theme");
  left_click(&handle, x, y);
  assert_eq!(*log.borrow(), ["theme"]);

  let slint_window = window.window();
  let button = PointerEventButton::Left;
  let at = |x: f32| LogicalPosition::new(x, 300.0);
  slint_window.dispatch_event(WindowEvent::PointerMoved {
    position: at(262.0),
  });
  slint_window.dispatch_event(WindowEvent::PointerPressed {
    position: at(262.0),
    button,
  });
  assert!(window.get_layout_dragging());
  slint_window.dispatch_event(WindowEvent::PointerMoved {
    position: at(282.0),
  });
  assert_eq!(*log.borrow(), ["theme"]);
  slint_window.dispatch_event(WindowEvent::PointerReleased {
    position: at(282.0),
    button,
  });
  assert!(!window.get_layout_dragging());
  assert!(window.get_left_col_width() > 270.0);
  assert_eq!(*log.borrow(), ["theme", "layout"]);
}

#[test]
fn window_rust_captures_keys_before_the_router() {
  let handle = make_handle();
  let window = handle.window();
  assert!(window.get_keys_in_window());
  window.on_key_captured(|text, _, _, _, _| text == "b");
  let pressed = Rc::new(RefCell::new(String::new()));
  let sink = Rc::clone(&pressed);
  window.on_key_pressed(move |text, _, _, _, _| {
    sink.borrow_mut().push_str(&text);
    true
  });
  tap(&handle, "b");
  tap(&handle, "c");
  assert_eq!(*pressed.borrow(), "c");
}

#[test]
fn window_rust_hears_which_row_a_menu_belongs_to() {
  let handle = make_handle();
  let window = handle.window();
  let opened = Rc::new(RefCell::new(Vec::new()));
  let sink = Rc::clone(&opened);
  window.on_context_menu_opening(move |kind, index| sink.borrow_mut().push((kind, index)));
  window.set_service_items(build_service_items());
  right_click(&handle, 200.0, 200.0);
  let index = window.get_context_menu_index();
  assert!(index >= 0);
  assert_eq!(window.get_context_menu_kind(), "service");
  assert_eq!(*opened.borrow(), [("service".into(), index)]);
}

#[test]
fn bridge_service_hears_the_header_and_footer_buttons() {
  let handle = make_handle();
  let bridge = handle.window().global::<ServiceBridge>();
  // Card 123 hides Delete and "+ Note" while no playlist is open (React); open one here.
  bridge.set_has_playlist(true);
  let log = Rc::new(RefCell::new(Vec::new()));
  let sink = Rc::clone(&log);
  bridge.on_delete_playlist_clicked(move || sink.borrow_mut().push("delete"));
  let sink = Rc::clone(&log);
  bridge.on_add_note_clicked(move || sink.borrow_mut().push("note"));
  for label in ["Delete Service Plan", "+ Note"] {
    let (x, y) = centre_of(&handle, label);
    left_click(&handle, x, y);
  }
  assert_eq!(*log.borrow(), ["delete", "note"]);
}

#[test]
fn bridge_service_hears_a_row_click_and_double_click() {
  let handle = make_handle();
  let window = handle.window();
  window.set_service_items(build_service_items());
  let bridge = window.global::<ServiceBridge>();
  let log = Rc::new(RefCell::new(Vec::new()));
  let sink = Rc::clone(&log);
  bridge.on_item_clicked(move |index| sink.borrow_mut().push(("click", index)));
  let sink = Rc::clone(&log);
  bridge.on_item_double_clicked(move |index| sink.borrow_mut().push(("double", index)));
  left_click(&handle, 120.0, 200.0);
  left_click(&handle, 120.0, 200.0);
  let row = log.borrow()[0].1;
  assert!(row >= 0);
  assert_eq!(
    *log.borrow(),
    [("click", row), ("click", row), ("double", row)]
  );
}
