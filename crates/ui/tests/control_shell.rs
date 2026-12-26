#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use presenting_core::content::{DeckItem, Presentation};
use presenting_core::settings::{MachineSettings, Theme};
use presenting_core::workspace::{BottomBinTabId, EditModeTarget, InspectorTabId, StudioMode};
use presenting_ui::state::control::{ControlState, ViewMode};
use serde_json::json;
use support::FakeBackend;

fn test_presentation_json() -> serde_json::Value {
  json!({
    "schemaVersion": 1,
    "slug": "p",
    "title": "P",
    "tags": [],
    "collections": [],
    "sections": [],
    "createdAt": "2026-01-01T00:00:00Z",
    "updatedAt": "2026-01-01T00:00:00Z"
  })
}

fn test_presentation_deck() -> DeckItem {
  serde_json::from_value(json!({
    "id": "pres-1",
    "kind": "presentation",
    "title": "P",
    "sections": [{
      "id": "s1",
      "label": "Slides",
      "type": "other",
      "slides": [
        { "id": "p1", "lines": ["a"] },
        { "id": "p2", "lines": ["b"] },
        { "id": "p3", "lines": [] }
      ]
    }]
  }))
  .unwrap()
}

#[test]
fn control_shell_edit_mode() {
  let mut s = ControlState::new();
  let pres: Presentation = serde_json::from_value(test_presentation_json()).unwrap();
  s.active_deck = Some(test_presentation_deck());
  s.active_presentation = Some(pres);

  // Nothing selected -> p1
  s.selected_slide_index = None;
  s.editing_slide_id = None;
  s.set_mode(StudioMode::Edit);
  assert_eq!(s.mode, StudioMode::Edit);
  assert_eq!(s.edit_mode_target, EditModeTarget::Slide);
  assert_eq!(s.editing_slide_id.as_deref(), Some("p1"));

  // Selected 2 -> p3
  s.selected_slide_index = Some(2);
  s.editing_slide_id = None;
  s.set_mode(StudioMode::Edit);
  assert_eq!(s.mode, StudioMode::Edit);
  assert_eq!(s.edit_mode_target, EditModeTarget::Slide);
  assert_eq!(s.editing_slide_id.as_deref(), Some("p3"));

  // Editing p2 + selected 0 -> p2
  s.selected_slide_index = Some(0);
  s.editing_slide_id = Some("p2".to_string());
  s.set_mode(StudioMode::Edit);
  assert_eq!(s.mode, StudioMode::Edit);
  assert_eq!(s.edit_mode_target, EditModeTarget::Slide);
  assert_eq!(s.editing_slide_id.as_deref(), Some("p2"));

  // Editing gone + selected 1 -> p2
  s.selected_slide_index = Some(1);
  s.editing_slide_id = Some("gone".to_string());
  s.set_mode(StudioMode::Edit);
  assert_eq!(s.mode, StudioMode::Edit);
  assert_eq!(s.edit_mode_target, EditModeTarget::Slide);
  assert_eq!(s.editing_slide_id.as_deref(), Some("p2"));

  // Selected 9 -> p1
  s.selected_slide_index = Some(9);
  s.editing_slide_id = None;
  s.set_mode(StudioMode::Edit);
  assert_eq!(s.mode, StudioMode::Edit);
  assert_eq!(s.edit_mode_target, EditModeTarget::Slide);
  assert_eq!(s.editing_slide_id.as_deref(), Some("p1"));

  // No active presentation (editing p2) -> (Edit, Template, p2)
  s.active_presentation = None;
  s.editing_slide_id = Some("p2".to_string());
  s.set_mode(StudioMode::Edit);
  assert_eq!(s.mode, StudioMode::Edit);
  assert_eq!(s.edit_mode_target, EditModeTarget::Template);
  assert_eq!(s.editing_slide_id.as_deref(), Some("p2"));

  // Demo song deck: set_mode(Edit) -> target Template; Stage / Show change only mode; status_message stays "Ready"
  let mut demo = ControlState::new();
  demo.set_mode(StudioMode::Edit);
  assert_eq!(demo.mode, StudioMode::Edit);
  assert_eq!(demo.edit_mode_target, EditModeTarget::Template);
  assert_eq!(demo.status_message, "Ready");

  demo.set_mode(StudioMode::Stage);
  assert_eq!(demo.mode, StudioMode::Stage);
  assert_eq!(demo.edit_mode_target, EditModeTarget::Template);
  assert_eq!(demo.status_message, "Ready");

  demo.set_mode(StudioMode::Show);
  assert_eq!(demo.mode, StudioMode::Show);
  assert_eq!(demo.edit_mode_target, EditModeTarget::Template);
  assert_eq!(demo.status_message, "Ready");
}

#[test]
fn control_shell_simple() {
  let mut s = ControlState::new();
  s.set_view_mode(ViewMode::List);
  s.set_inspector_tab(InspectorTabId::Overlays);
  s.set_library_search("  grace ");

  assert_eq!(s.view_mode, ViewMode::List);
  assert_eq!(s.inspector_tab, InspectorTabId::Overlays);
  assert_eq!(s.library_search, "  grace ");
}

#[test]
fn control_shell_bottom_bin() {
  let mut s = ControlState::new();
  let be = FakeBackend::new();
  let default_machine = serde_json::to_value(MachineSettings::default()).unwrap();
  be.ok("saveMachineSettings", default_machine.clone());
  be.ok("saveMachineSettings", default_machine);
  be.fail("saveMachineSettings", "IO_ERROR", "Disk full");

  s.set_bottom_tab(&be, BottomBinTabId::Media);
  assert_eq!(
    s.settings.machine.workspace_layout.active_bottom_tab,
    "media"
  );
  assert!(!s.settings.machine.workspace_layout.bottom_bin_collapsed);
  let calls = be.calls_to("saveMachineSettings");
  assert_eq!(calls.len(), 1);
  assert_eq!(calls[0][0]["workspaceLayout"]["activeBottomTab"], "media");

  s.toggle_bottom_bin(&be);
  assert!(s.settings.machine.workspace_layout.bottom_bin_collapsed);

  s.set_bottom_bin_collapsed(&be, false);
  assert!(!s.settings.machine.workspace_layout.bottom_bin_collapsed);
  assert_eq!(s.toasts.toasts.len(), 1);
  assert_eq!(s.toasts.toasts[0].title, "Disk full");
  assert_eq!(s.toasts.toasts[0].detail.as_deref(), Some("[IO_ERROR]"));
  assert_eq!(be.calls_to("logError").len(), 1);

  be.fail("saveLibrarySettings", "IO_ERROR", "Read-only");
  s.toggle_theme(&be);
  assert_eq!(s.settings.library.theme, Theme::Light);
  assert_eq!(s.toasts.toasts.len(), 2);
  assert_eq!(s.toasts.toasts[1].title, "Read-only");
  assert_eq!(s.toasts.toasts[1].detail.as_deref(), Some("[IO_ERROR]"));
}
