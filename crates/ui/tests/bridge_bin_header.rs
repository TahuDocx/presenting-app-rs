//! Bottom bin tab bar: counts and buttons of the Songs, Presentations and Media tabs.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::cell::RefCell;
use std::rc::Rc;

use i_slint_backend_testing::ElementHandle;
use presenting_ui::{ControlWindow, MediaBridge, PresBridge, SongsBridge};
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, LogicalSize};

/// Elements with this accessible label.
fn count(window: &ControlWindow, label: &str) -> usize {
  ElementHandle::find_by_accessible_label(window, label).count()
}

/// Left click in the middle of the first element with this accessible label.
fn click(window: &ControlWindow, label: &str) {
  let found = ElementHandle::find_by_accessible_label(window, label).next();
  let element = found.expect(label);
  let (at, size) = (element.absolute_position(), element.size());
  let position = LogicalPosition::new(at.x + size.width / 2.0, at.y + size.height / 2.0);
  let button = PointerEventButton::Left;
  let window = window.window();
  window.dispatch_event(WindowEvent::PointerMoved { position });
  window.dispatch_event(WindowEvent::PointerPressed { position, button });
  window.dispatch_event(WindowEvent::PointerReleased { position, button });
}

#[test]
fn bridge_bin_header_counts_and_buttons() {
  i_slint_backend_testing::init_no_event_loop();
  let window = ControlWindow::new().unwrap();
  window.window().set_size(LogicalSize::new(1440.0, 900.0));
  let songs = window.global::<SongsBridge>();
  let decks = window.global::<PresBridge>();
  let media = window.global::<MediaBridge>();
  let log = Rc::new(RefCell::new(Vec::new()));
  let note = |name: &'static str| {
    let log = Rc::clone(&log);
    move || log.borrow_mut().push(name)
  };
  songs.on_new_clicked(note("song"));
  decks.on_quick_slide_clicked(note("quick"));
  decks.on_new_clicked(note("deck"));
  media.on_click_mode_clicked(note("mode"));
  media.on_import_clicked(note("import"));

  songs.set_total(1);
  assert_eq!(count(&window, "1 song"), 1);
  click(&window, "+ New Song");

  window.set_active_bottom_tab(1);
  decks.set_total(12);
  assert_eq!(count(&window, "12 decks"), 1);
  click(&window, "Quick Slide");
  click(&window, "New Presentation");
  decks.set_read_only(true);
  click(&window, "New Presentation");

  window.set_active_bottom_tab(2);
  click(&window, "1× Prev · 2× Show");
  media.set_double_show(false);
  assert_eq!(count(&window, "1× Show"), 1);
  click(&window, "Import");

  assert_eq!(*log.borrow(), ["song", "quick", "deck", "mode", "import"]);
}
