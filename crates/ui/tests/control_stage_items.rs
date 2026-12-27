//! Stage mode item actions and layout buttons on `ControlState`: React's guards and values.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use presenting_core::geometry::AlignAction;
use presenting_core::types::{StageItem, StageLayout, default_stage_layout};
use presenting_core::workspace::StudioMode;
use presenting_ui::state::control::{ControlState, DangerAction, StageItemPatch};
use serde_json::{Value, json};
use support::FakeBackend;

const NOW: i64 = 1_766_400_000_000;

fn lay(id: &str, name: &str) -> StageLayout {
  StageLayout {
    id: id.to_string(),
    name: name.to_string(),
    ..default_stage_layout()
  }
}

fn json_of(layout: &StageLayout) -> Value {
  serde_json::to_value(layout).unwrap()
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

fn layout_ids(ctl: &ControlState) -> Vec<String> {
  ctl.stage_layouts.iter().map(|l| l.id.clone()).collect()
}

#[test]
fn control_stageitems_align_matches_react() {
  let cases = [
    (AlignAction::Left, (0.0, 0.037)),
    (AlignAction::CenterH, (0.196, 0.037)),
    (AlignAction::Right, (0.392, 0.037)),
    (AlignAction::Top, (0.025, 0.0)),
    (AlignAction::CenterV, (0.025, 0.2185)),
    (AlignAction::Bottom, (0.025, 0.437)),
  ];
  for (action, (x, y)) in cases {
    let mut ctl = stage_ctl();
    ctl.stage_align_item(action);
    let current = item(&ctl, "stage-current");
    assert_eq!((current.x, current.y), (x, y), "{action:?}");
    assert_eq!((current.w, current.h), (0.608, 0.563));
    assert_eq!(ctl.history.undo_label(), Some("Align stage item"));
  }
  let mut ctl = stage_ctl();
  ctl.stage_select_item(None);
  ctl.stage_align_item(AlignAction::Left);
  ctl.stage_select_item(Some("stage-current"));
  ctl.library_lock.read_only = true;
  ctl.stage_align_item(AlignAction::Left);
  assert!(ctl.history.past.is_empty());
  assert!(!ctl.stage_view().dirty);
}

#[test]
fn control_stageitems_duplicate_offsets_and_selects_the_copy() {
  let mut ctl = stage_ctl();
  ctl.stage_duplicate_item("stage-timer");
  let copy = item(&ctl, "stage-timer-copy-ayo");
  assert_eq!(
    (copy.x, copy.y, copy.w, copy.h),
    (0.674, 0.657, 0.321, 0.193)
  );
  assert_eq!(copy.label.as_deref(), Some("ELAPSED TIMER"));
  assert_eq!(selected(&ctl).as_deref(), Some("stage-timer-copy-ayo"));
  assert_eq!(ids(&ctl).len(), 7);
  assert_eq!(ctl.history.undo_label(), Some("Duplicate stage item"));
  ctl.stage_duplicate_item("stage-message");
  let copy = item(&ctl, "stage-message-copy-ayo");
  assert_eq!((copy.x, copy.y), (0.045, 0.883));
  ctl.stage_select_item(Some("stage-message"));
  ctl.stage_update_item(&StageItemPatch {
    x: Some(0.05),
    ..StageItemPatch::default()
  });
  ctl.now_ms = NOW + 1;
  ctl.stage_duplicate_item("stage-message"); // x + 0.02 would leave the stage: x <= 1 - w
  let copy = item(&ctl, "stage-message-copy-ayp");
  assert_eq!((copy.x, copy.y), (1.0 - 0.95, 0.883));
  let count = ids(&ctl).len();
  ctl.stage_duplicate_item("nope");
  ctl.library_lock.read_only = true;
  ctl.stage_duplicate_item("stage-timer");
  assert_eq!(ids(&ctl).len(), count);
}

#[test]
fn control_stageitems_delete_keeps_one_item_and_moves_the_selection() {
  let mut ctl = stage_ctl();
  ctl.stage_delete_item("stage-next"); // not selected: the selection stays
  assert_eq!(selected(&ctl).as_deref(), Some("stage-current"));
  ctl.stage_delete_item("stage-current");
  assert_eq!(selected(&ctl).as_deref(), Some("stage-clock"));
  assert_eq!(ids(&ctl).len(), 4);
  assert_eq!(ctl.history.undo_label(), Some("Remove stage item"));
  for id in ["stage-clock", "stage-countdown", "stage-timer"] {
    ctl.stage_delete_item(id);
  }
  assert_eq!(ids(&ctl), ["stage-message"]);
  assert_eq!(selected(&ctl).as_deref(), Some("stage-message"));
  let before = ctl.history.past.len();
  ctl.stage_delete_item("stage-message"); // the last item stays
  assert_eq!(ids(&ctl), ["stage-message"]);
  assert_eq!(ctl.history.past.len(), before);
  let mut ctl = stage_ctl();
  ctl.library_lock.read_only = true;
  ctl.stage_delete_item("stage-next");
  assert_eq!(ids(&ctl).len(), 6);
  assert!(ctl.history.past.is_empty());
}

#[test]
fn control_stageitems_save_reloads_the_draft_from_what_was_saved() {
  let mut ctl = stage_ctl();
  ctl.stage_rename_layout("Band");
  ctl.stage_select_item(Some("stage-next"));
  let be = FakeBackend::new();
  be.ok("saveStageLayout", json_of(&lay("default-stage", "Band")));
  assert!(ctl.stage_save_layout(&be));
  assert_eq!(be.calls_to("saveStageLayout").len(), 1);
  assert_eq!(be.calls_to("saveStageLayout")[0][0]["name"], "Band");
  assert_eq!(ctl.stage_layouts[0].name, "Band");
  assert_eq!(ctl.status_message, "Saved stage layout: Band");
  let view = ctl.stage_view();
  assert!(!view.dirty);
  assert_eq!(view.selected_id.as_deref(), Some("stage-current"));
  assert_eq!(view.layout.name, "Band");
  assert!(ctl.history.past.is_empty());
  assert_eq!(ctl.stage_draft.as_ref().unwrap().source.name, "Band");
}

#[test]
fn control_stageitems_save_failure_and_read_only_keep_the_draft() {
  let mut ctl = stage_ctl();
  ctl.stage_rename_layout("Band");
  let be = FakeBackend::new();
  be.fail("saveStageLayout", "IO_ERROR", "x");
  assert!(!ctl.stage_save_layout(&be));
  assert_eq!(ctl.toasts.toasts.len(), 1);
  let view = ctl.stage_view();
  assert!(view.dirty);
  assert_eq!(view.layout.name, "Band");
  assert_eq!(ctl.history.past.len(), 1);
  ctl.library_lock.read_only = true;
  let be = FakeBackend::new();
  assert!(!ctl.stage_save_layout(&be));
  assert!(be.call_names().is_empty());
  let mut other = ControlState::new(); // no draft outside Stage mode
  assert!(!other.stage_save_layout(&be));
}

#[test]
fn control_stageitems_new_and_copy_follow_the_active_layout() {
  let mut ctl = stage_ctl();
  let be = FakeBackend::new();
  be.ok(
    "saveStageLayout",
    json_of(&lay("custom-stage-abcd", "Custom Stage")),
  );
  ctl.stage_new_layout(&be);
  assert_eq!(layout_ids(&ctl), ["default-stage", "custom-stage-abcd"]);
  assert_eq!(ctl.active_stage_layout_id, "custom-stage-abcd");
  assert_eq!(be.calls_to("saveStageLayout")[0][0]["name"], "Custom Stage");
  assert_eq!(ctl.stage_view().layout.id, "custom-stage-abcd");
  let be = FakeBackend::new();
  be.ok(
    "duplicateStageLayout",
    json_of(&lay("custom-stage-abcd-copy", "Custom Stage (Copy)")),
  );
  ctl.stage_copy_layout(&be);
  assert_eq!(
    be.calls_to("duplicateStageLayout"),
    [json!(["custom-stage-abcd"])]
  );
  assert_eq!(ctl.active_stage_layout_id, "custom-stage-abcd-copy");
  assert_eq!(ctl.stage_view().layout.name, "Custom Stage (Copy)");
  ctl.library_lock.read_only = true;
  let be = FakeBackend::new();
  ctl.stage_new_layout(&be);
  ctl.stage_copy_layout(&be);
  assert!(be.call_names().is_empty());
}

#[test]
fn control_stageitems_delete_layout_asks_with_reacts_texts() {
  let mut ctl = stage_ctl();
  let be = FakeBackend::new();
  ctl.stage_request_delete_layout(&be); // one layout left: no button
  assert!(ctl.pending_confirm.is_none());
  ctl.stage_layouts = vec![lay("a", "A"), lay("b", "B")];
  ctl.active_stage_layout_id = "a".to_string();
  ctl.stage_rename_layout("Edited");
  ctl.stage_request_delete_layout(&be);
  let request = ctl.pending_confirm.clone().unwrap();
  assert_eq!(request.title, "Delete Stage Layout");
  assert_eq!(
    request.description,
    "Do you really want to permanently delete \"Edited\"?"
  );
  assert_eq!(
    request.detail.as_deref(),
    Some("This removes the layout file from stagelayouts/.")
  );
  assert_eq!(request.confirm_label, "Delete Layout");
  assert!(!request.always_prompt);
  assert_eq!(
    request.action,
    DangerAction::DeleteStageLayout {
      id: "a".to_string()
    }
  );
  assert!(be.call_names().is_empty());
  be.ok("deleteStageLayout", Value::Null);
  assert!(ctl.confirm_pending_danger(&be));
  assert_eq!(be.calls_to("deleteStageLayout"), [json!(["a"])]);
  assert_eq!(layout_ids(&ctl), ["b"]);
  assert_eq!(ctl.active_stage_layout_id, "b");
  ctl.stage_layouts = vec![lay("a", "A"), lay("b", "B")];
  ctl.active_stage_layout_id = "a".to_string();
  ctl.settings.library.confirm_on_delete = false; // no prompt: deleted at once
  ctl.stage_request_delete_layout(&be);
  assert!(ctl.pending_confirm.is_none());
  assert_eq!(be.calls_to("deleteStageLayout").len(), 2);
  ctl.stage_layouts = vec![lay("a", "A"), lay("b", "B")];
  ctl.library_lock.read_only = true;
  ctl.stage_request_delete_layout(&be);
  assert_eq!(be.calls_to("deleteStageLayout").len(), 2);
}
