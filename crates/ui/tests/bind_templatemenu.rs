//! Templates card menu and delete dialog on `ControlState`: React's items and the guard.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::rc::Rc;
use std::sync::Arc;

use i_slint_backend_testing::ElementHandle;
use presenting_core::settings::MachineSettings;
use presenting_core::types::{Template, default_template};
use presenting_ui::bind::Studio;
use presenting_ui::{ControlWindow, TemplatesBridge};
use serde_json::json;
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, LogicalSize, Model};
use support::FakeBackend;

fn template(id: &str, name: &str) -> Template {
  Template {
    id: id.to_string(),
    name: name.to_string(),
    ..default_template()
  }
}

/// A studio on the Templates tab holding two templates; `saveMachineSettings` keeps the tab chosen.
fn templates_studio() -> (ControlWindow, Rc<Studio>, Arc<FakeBackend>) {
  i_slint_backend_testing::init_no_event_loop();
  let window = ControlWindow::new().unwrap();
  let be = Arc::new(FakeBackend::new());
  let studio = Studio::new(&window, be.clone());
  let mut machine = serde_json::to_value(MachineSettings::default()).unwrap();
  machine["workspaceLayout"]["activeBottomTab"] = json!("templates");
  machine["workspaceLayout"]["bottomBinHeightPx"] = json!(320);
  be.ok("saveMachineSettings", machine);
  be.ok("deleteTemplate", json!(null));
  studio.dispatch(|state, _| {
    state.templates = vec![
      template("default-center", "Default Center"),
      template("lower-third", "Lower"),
    ];
  });
  window.window().set_size(LogicalSize::new(1440.0, 900.0));
  window.set_active_bottom_tab(5);
  window.invoke_layout_changed();
  ElementHandle::find_by_accessible_label(&window, "Lower").count(); // builds the tab
  (window, studio, be)
}

fn names(window: &ControlWindow) -> Vec<String> {
  let cards = window.get_templates();
  cards.iter().map(|card| card.name.into()).collect()
}

/// Right-click the card named `label`.
fn right_click(window: &ControlWindow, label: &str) {
  let card = ElementHandle::find_by_accessible_label(window, label)
    .last()
    .unwrap();
  let (at, size) = (card.absolute_position(), card.size());
  let position = LogicalPosition::new(at.x + size.width / 2.0, at.y + size.height / 2.0);
  let button = PointerEventButton::Right;
  let events = window.window();
  events.dispatch_event(WindowEvent::PointerMoved { position });
  events.dispatch_event(WindowEvent::PointerPressed { position, button });
  events.dispatch_event(WindowEvent::PointerReleased { position, button });
}

#[test]
fn bind_templatemenu_lists_reacts_items_and_duplicates() {
  let (window, _studio, be) = templates_studio();
  right_click(&window, "Lower");
  assert_eq!(window.get_context_menu_kind(), "template");
  let items = window.get_context_menu_items();
  let labels: Vec<String> = items.iter().map(|item| item.label.into()).collect();
  assert_eq!(
    labels,
    [
      "Apply to Live",
      "Edit Template",
      "Duplicate",
      "Set as Default for",
      "",
      "Delete…"
    ]
  );
  assert!(items.row_data(5).unwrap().danger);
  let types = items.row_data(3).unwrap().submenu;
  let labels: Vec<String> = types.iter().map(|row| row.label.into()).collect();
  assert_eq!(labels, ["Song", "Scripture", "Presentation", "Media Text"]);
  window.invoke_menu_action(types.row_data(3).unwrap().id);
  let saved = be.calls_to("saveLibrarySettings");
  assert_eq!(
    saved[0][0]["defaultTemplates"]["mediaText"], "lower-third",
    "{saved:?}"
  );
  let copy = serde_json::to_value(template("user-2", "Lower copy")).unwrap();
  be.ok("duplicateTemplate", copy);
  window.invoke_menu_action("duplicate".into());
  assert_eq!(names(&window), ["Default Center", "Lower", "Lower copy"]);
}

#[test]
fn bind_templatemenu_delete_asks_first() {
  let (window, studio, _be) = templates_studio();
  right_click(&window, "Lower");
  window.invoke_menu_action("delete".into());
  let bridge = window.global::<TemplatesBridge>();
  assert!(bridge.get_delete_open());
  assert!(
    bridge
      .get_delete_text()
      .starts_with("Delete \"Lower\" from templates/? This cannot be undone.")
  );
  bridge.invoke_delete_cancelled();
  assert!(!bridge.get_delete_open());
  assert_eq!(studio.state().templates.len(), 2);
  window.invoke_menu_action("delete".into());
  bridge.invoke_delete_confirmed();
  assert!(!bridge.get_delete_open());
  assert_eq!(names(&window), ["Default Center"]);
}

#[test]
fn bind_templatemenu_delete_is_disabled_for_the_last_template() {
  let (window, studio, _be) = templates_studio();
  studio.dispatch(|state, _| state.templates.truncate(1));
  window.invoke_context_menu_opening("template".into(), 0);
  let items = window.get_context_menu_items();
  assert!(items.row_data(5).unwrap().disabled);
}
