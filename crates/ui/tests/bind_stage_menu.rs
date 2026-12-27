//! The box menu of Stage mode: React's entries, guards and actions.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::rc::Rc;
use std::sync::Arc;

use i_slint_backend_testing::ElementHandle;
use presenting_core::workspace::StudioMode;
use presenting_ui::bind::Studio;
use presenting_ui::{ControlWindow, StageBridge};
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, LogicalSize, Model};
use support::FakeBackend;

/// A studio in Stage mode on the default layout.
fn open() -> (ControlWindow, Rc<Studio>) {
  i_slint_backend_testing::init_no_event_loop();
  let window = ControlWindow::new().unwrap();
  window.window().set_size(LogicalSize::new(1440.0, 900.0));
  let studio = Studio::new(&window, Arc::new(FakeBackend::new()));
  studio.dispatch(|state, _| state.mode = StudioMode::Stage);
  (window, studio)
}

/// `id|label` per entry, `!` when disabled, `+` with an icon, `-` for a separator.
fn menu(window: &ControlWindow, index: i32) -> Vec<String> {
  window.invoke_context_menu_opening("stage-item".into(), index);
  let entries = window.get_context_menu_items();
  entries
    .iter()
    .map(|entry| {
      if entry.is_separator {
        return "-".to_string();
      }
      let off = if entry.disabled { "!" } else { "" };
      let icon = if entry.icon.size().width > 0 { "+" } else { "" };
      let danger = if entry.danger { "x" } else { "" };
      format!("{}|{}{off}{icon}{danger}", entry.id, entry.label)
    })
    .collect()
}

fn count(window: &ControlWindow) -> usize {
  window.global::<StageBridge>().get_boxes().row_count()
}

#[test]
fn stagemenu_entries_match_react() {
  let (window, studio) = open();
  assert_eq!(
    menu(&window, 2),
    [
      "stage-dup|Duplicate Item+",
      "-",
      "stage-del|Remove from Canvas+x"
    ]
  );
  assert!(menu(&window, 99).is_empty()); // a stale box gives no entry
  studio.dispatch(|state, _| state.library_lock.read_only = true);
  assert_eq!(
    menu(&window, 2),
    [
      "stage-dup|Duplicate Item!+",
      "-",
      "stage-del|Remove from Canvas!+x"
    ]
  );
  studio.dispatch(|state, _| {
    state.library_lock.read_only = false;
    state.stage_layouts[0].items.truncate(1);
  });
  assert_eq!(menu(&window, 0)[2], "stage-del|Remove from Canvas!+x"); // the last item stays
}

#[test]
fn stagemenu_acts_on_the_clicked_box() {
  let (window, studio) = open();
  let found: Vec<_> = ElementHandle::find_by_accessible_label(&window, "CLOCK").collect();
  assert_eq!(found.len(), 1);
  let (at, size) = (found[0].absolute_position(), found[0].size());
  let position = LogicalPosition::new(at.x + size.width / 2.0, at.y + size.height / 2.0);
  let button = PointerEventButton::Right;
  let events = window.window();
  events.dispatch_event(WindowEvent::PointerMoved { position });
  events.dispatch_event(WindowEvent::PointerPressed { position, button });
  events.dispatch_event(WindowEvent::PointerReleased { position, button });
  assert_eq!(window.get_context_menu_kind(), "stage-item");
  assert_eq!(window.get_context_menu_index(), 2);
  window.invoke_menu_action("stage-dup".into());
  assert_eq!(count(&window), 7);
  assert!(
    studio
      .state()
      .stage_view()
      .selected_id
      .unwrap()
      .starts_with("stage-clock-copy-")
  );
  window.invoke_menu_action("stage-del".into()); // box 2 is still the clock
  assert_eq!(count(&window), 6);
  let ids: Vec<String> = studio
    .state()
    .stage_view()
    .layout
    .items
    .iter()
    .map(|item| item.id.clone())
    .collect();
  assert!(!ids.contains(&"stage-clock".to_string()));
}
