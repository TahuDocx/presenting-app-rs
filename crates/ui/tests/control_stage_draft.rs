//! The Stage mode draft on `ControlState`: load, palette, item edits, rename and undo.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use presenting_core::types::{StageItem, StageItemKind, StageLayout, default_stage_layout};
use presenting_core::workspace::StudioMode;
use presenting_ui::state::control::{ControlState, HistoryAction, StageItemPatch};
use support::FakeBackend;

const NOW: i64 = 1_766_400_000_000;

fn lay(id: &str, name: &str) -> StageLayout {
  StageLayout {
    id: id.to_string(),
    name: name.to_string(),
    ..default_stage_layout()
  }
}

fn stage_ctl() -> ControlState {
  let mut ctl = ControlState::new();
  ctl.mode = StudioMode::Stage;
  ctl.now_ms = NOW;
  ctl
}

fn ids(ctl: &ControlState) -> Vec<String> {
  let items = ctl.stage_view().layout.items;
  items.iter().map(|item| item.id.clone()).collect()
}

fn item(ctl: &ControlState, id: &str) -> StageItem {
  let items = ctl.stage_view().layout.items;
  items.into_iter().find(|item| item.id == id).unwrap()
}

fn selected(ctl: &ControlState) -> Option<String> {
  ctl.stage_view().selected_id
}

#[test]
fn control_stagedraft_loads_the_active_layout_and_follows_a_new_source() {
  let mut ctl = stage_ctl();
  let view = ctl.stage_view();
  assert_eq!(view.layout, default_stage_layout());
  assert_eq!(view.selected_id.as_deref(), Some("stage-current"));
  assert!(!view.dirty);
  ctl.stage_select_item(Some("stage-next"));
  ctl.stage_rename_layout("Mine");
  assert_eq!(ctl.history.past.len(), 1);
  ctl.stage_layouts = vec![lay("a", "A"), lay("b", "B")];
  ctl.active_stage_layout_id = "b".to_string();
  assert_eq!(ctl.stage_view().layout.id, "b"); // fresh view before any sync
  assert_eq!(ctl.history.past.len(), 1);
  ctl.sync_stage_draft();
  let draft = ctl.stage_draft.clone().unwrap();
  assert_eq!(draft.layout.name, "B");
  assert!(!draft.dirty);
  assert_eq!(draft.selected_id.as_deref(), Some("stage-current"));
  assert!(ctl.history.past.is_empty());
  ctl.active_stage_layout_id = "gone".to_string(); // unknown id: the first layout
  assert_eq!(ctl.stage_view().layout.id, "a");
}

#[test]
fn control_stagedraft_is_dropped_outside_stage_mode() {
  let mut ctl = stage_ctl();
  ctl.stage_rename_layout("Mine");
  assert!(ctl.stage_draft.is_some());
  ctl.mode = StudioMode::Show;
  ctl.sync_stage_draft();
  assert!(ctl.stage_draft.is_none());
  assert!(ctl.history.past.is_empty());
  ctl.stage_rename_layout("Again"); // nothing to edit
  assert!(ctl.stage_draft.is_none());
  assert_eq!(ctl.stage_view().layout.name, "Default Stage");
}

#[test]
fn control_stagedraft_palette_selects_or_adds() {
  let mut ctl = stage_ctl();
  ctl.stage_palette_click(StageItemKind::Next);
  assert_eq!(selected(&ctl).as_deref(), Some("stage-next"));
  assert!(ctl.history.past.is_empty());
  assert!(!ctl.stage_view().dirty);
  ctl.stage_palette_click(StageItemKind::Message);
  assert_eq!(selected(&ctl).as_deref(), Some("stage-message"));
  assert!(ctl.history.past.is_empty());
  let mut without_message = default_stage_layout();
  without_message
    .items
    .retain(|item| item.kind != StageItemKind::Message);
  ctl.stage_layouts = vec![without_message];
  ctl.stage_palette_click(StageItemKind::Message);
  assert_eq!(selected(&ctl).as_deref(), Some("stage-message-yayo"));
  let added = item(&ctl, "stage-message-yayo");
  assert_eq!(added.label.as_deref(), Some("SPEAKER CUE"));
  assert_eq!(
    (added.x, added.y, added.w, added.h),
    (0.025, 0.863, 0.95, 0.1)
  );
  assert_eq!(added.text, None);
  ctl.stage_palette_click(StageItemKind::Text);
  let text = item(&ctl, "stage-text-yayo");
  assert_eq!(text.label.as_deref(), Some("CUSTOM LABEL"));
  assert_eq!(text.text.as_deref(), Some("Stage note"));
  assert_eq!((text.x, text.y, text.w, text.h), (0.35, 0.42, 0.3, 0.14));
  ctl.now_ms = NOW + 1;
  ctl.stage_palette_click(StageItemKind::Text); // Custom Text always adds one
  assert_eq!(ids(&ctl).len(), 8);
  assert_eq!(selected(&ctl).as_deref(), Some("stage-text-yayp"));
  assert_eq!(ctl.history.undo_label(), Some("Add Custom Text"));
  assert!(ctl.stage_view().dirty);
}

#[test]
fn control_stagedraft_palette_read_only_only_selects() {
  let mut ctl = stage_ctl();
  ctl.library_lock.read_only = true;
  ctl.stage_palette_click(StageItemKind::Next);
  assert_eq!(selected(&ctl).as_deref(), Some("stage-next"));
  ctl.stage_palette_click(StageItemKind::Text);
  assert_eq!(ids(&ctl).len(), 6);
  assert!(ctl.history.past.is_empty());
  ctl.stage_click_box("stage-clock"); // React: the box click selects nothing when read-only
  assert_eq!(selected(&ctl), None);
  ctl.library_lock.read_only = false;
  ctl.stage_click_box("stage-clock");
  assert_eq!(selected(&ctl).as_deref(), Some("stage-clock"));
  ctl.stage_select_item(None);
  assert_eq!(selected(&ctl), None);
}

#[test]
fn control_stagedraft_update_clamps_and_keeps_unset_fields() {
  let mut ctl = stage_ctl();
  ctl.stage_update_item(&StageItemPatch {
    x: Some(1.0),
    ..StageItemPatch::default()
  });
  let current = item(&ctl, "stage-current");
  assert_eq!((current.x, current.w), (0.392, 0.608)); // x <= 1 - w
  assert_eq!(ctl.history.undo_label(), Some("Edit stage item"));
  ctl.stage_update_item(&StageItemPatch {
    w: Some(0.0),
    h: Some(0.04),
    label: Some(String::new()),
    fill: Some(Some("#112233".to_string())),
    radius: Some(12.0),
    font_size: Some(80.0),
    ..StageItemPatch::default()
  });
  let current = item(&ctl, "stage-current");
  assert_eq!((current.w, current.h), (0.04, 0.04));
  assert_eq!(current.label.as_deref(), Some(""));
  assert_eq!(current.fill.as_deref(), Some("#112233"));
  assert_eq!(current.radius, Some(12.0));
  assert_eq!(current.style.unwrap().font_size, Some(80.0));
  ctl.stage_update_item(&StageItemPatch {
    fill: Some(None),
    border_color: Some(Some("#ABCDEF".to_string())),
    text: Some("t".to_string()),
    ..StageItemPatch::default()
  });
  let current = item(&ctl, "stage-current");
  assert_eq!(current.fill, None);
  assert_eq!(current.border_color.as_deref(), Some("#ABCDEF"));
  assert_eq!(current.text.as_deref(), Some("t"));
  assert_eq!(ctl.history.past.len(), 3);
}

#[test]
fn control_stagedraft_update_and_rename_guards() {
  let mut ctl = stage_ctl();
  ctl.stage_select_item(None);
  ctl.stage_update_item(&StageItemPatch {
    x: Some(0.5),
    ..StageItemPatch::default()
  });
  assert!(ctl.history.past.is_empty());
  assert!(!ctl.stage_view().dirty);
  ctl.stage_select_item(Some("stage-current"));
  ctl.library_lock.read_only = true;
  ctl.stage_update_item(&StageItemPatch {
    x: Some(0.5),
    ..StageItemPatch::default()
  });
  ctl.stage_rename_layout("No");
  assert!(ctl.history.past.is_empty());
  assert_eq!(ctl.stage_view().layout, default_stage_layout());
}

#[test]
fn control_stagedraft_undo_and_redo_put_the_draft_back() {
  let be = FakeBackend::new();
  let mut ctl = stage_ctl();
  ctl.stage_select_item(Some("stage-next"));
  ctl.stage_rename_layout(" Band ");
  assert_eq!(ctl.stage_view().layout.name, " Band "); // kept as typed
  ctl.stage_select_item(Some("stage-clock"));
  ctl.stage_update_item(&StageItemPatch {
    label: Some("TIME".to_string()),
    ..StageItemPatch::default()
  });
  let command = ctl.history.past[0].clone();
  assert_eq!(command.label, "Rename stage layout");
  assert_eq!(command.scope.as_deref(), Some("stage-mode"));
  assert_eq!(command.id, format!("stage-edit-{NOW}-1"));
  let HistoryAction::StageDraft {
    layout,
    selected_id,
  } = command.undo
  else {
    panic!("undo payload");
  };
  assert_eq!(layout.name, "Default Stage");
  assert_eq!(selected_id.as_deref(), Some("stage-next"));

  assert!(ctl.undo(&be));
  assert_eq!(item(&ctl, "stage-clock").label.as_deref(), Some("CLOCK"));
  assert_eq!(ctl.stage_view().layout.name, " Band ");
  assert_eq!(selected(&ctl).as_deref(), Some("stage-clock"));
  assert!(ctl.undo(&be));
  assert_eq!(ctl.stage_view().layout.name, "Default Stage");
  assert_eq!(selected(&ctl).as_deref(), Some("stage-next"));
  assert!(ctl.stage_view().dirty); // undo keeps the draft dirty
  assert!(!ctl.undo(&be));
  assert!(ctl.redo(&be));
  assert_eq!(ctl.stage_view().layout.name, " Band ");
  assert!(ctl.redo(&be));
  assert_eq!(item(&ctl, "stage-clock").label.as_deref(), Some("TIME"));
  assert!(be.call_names().is_empty());

  ctl.stage_layouts = vec![lay("z", "Z")]; // a new source clears the history with the draft
  ctl.active_stage_layout_id = "z".to_string();
  ctl.sync_stage_draft();
  assert!(!ctl.undo(&be));
  assert_eq!(ctl.stage_view().layout.name, "Z");
}
