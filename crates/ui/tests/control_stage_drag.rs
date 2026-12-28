//! Moving and resizing boxes on the Stage mode canvas: hit test, snapping, undo and the guards.
//! Rectangles and guides come from React's `render/geometry.ts`, run with node on 2026-12-28.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use presenting_core::geometry::{GuideOrientation, ResizeHandle, SnapGuideKind};
use presenting_core::types::StageItem;
use presenting_core::workspace::StudioMode;
use presenting_ui::state::control::{CanvasSpot, ControlState};
use support::FakeBackend;

const REACH: (f64, f64) = (0.01, 0.01);
/// A point of the clock box (0.025, 0.637, 0.296 x 0.193).
const CLOCK: (f64, f64) = (0.1, 0.7);
/// Bottom right corner of the clock box.
const CLOCK_SE: (f64, f64) = (0.321, 0.83);

fn stage_mode() -> ControlState {
  let mut ctl = ControlState::new();
  ctl.mode = StudioMode::Stage;
  ctl.sync_stage_draft();
  ctl
}

fn item(ctl: &ControlState, id: &str) -> StageItem {
  let items = ctl.stage_view().layout.items;
  items.into_iter().find(|item| item.id == id).unwrap()
}

fn clock_place(ctl: &ControlState) -> [f64; 4] {
  let item = item(ctl, "stage-clock");
  [item.x, item.y, item.w, item.h]
}

fn selected(ctl: &ControlState) -> Option<String> {
  ctl.stage_view().selected_id
}

/// Press at `from`, go to `from` plus `by`; the release is up to the caller.
fn drag(ctl: &mut ControlState, from: (f64, f64), by: (f64, f64), snaps: bool) {
  ctl.stage_press(from.0, from.1, REACH);
  // On the way it is somewhere else: only the last place counts.
  ctl.stage_drag_to(0.6, 0.2, snaps);
  ctl.stage_drag_to(from.0 + by.0, from.1 + by.1, snaps);
}

fn guides(ctl: &ControlState) -> Vec<(GuideOrientation, f64, SnapGuideKind)> {
  let guides = ctl.canvas.guides.iter();
  guides
    .map(|guide| (guide.orientation, guide.position, guide.kind))
    .collect()
}

#[test]
fn stagedrag_spot_finds_handles_then_the_selected_box_then_the_top_one() {
  let mut ctl = stage_mode();
  let clock = CanvasSpot::Layer("stage-clock".to_string());
  assert_eq!(ctl.stage_spot(CLOCK.0, CLOCK.1, REACH), clock);
  assert_eq!(ctl.stage_spot(0.01, 0.5, REACH), CanvasSpot::Empty);
  // The first item is selected: only its corners are handles.
  assert_eq!(
    ctl.stage_spot(0.633, 0.6, REACH),
    CanvasSpot::Handle(ResizeHandle::Se)
  );
  assert_eq!(ctl.stage_spot(0.32, 0.825, REACH), clock);
  ctl.stage_select_item(Some("stage-clock"));
  assert_eq!(
    ctl.stage_spot(CLOCK_SE.0, CLOCK_SE.1, REACH),
    CanvasSpot::Handle(ResizeHandle::Se)
  );

  // The last item lies on top, the selected one above all.
  ctl.stage_duplicate_item("stage-clock");
  let copy = selected(&ctl).unwrap();
  ctl.stage_select_item(None);
  assert_eq!(
    ctl.stage_spot(0.1, 0.7, REACH),
    CanvasSpot::Layer(copy.clone())
  );
  ctl.stage_select_item(Some("stage-clock"));
  assert_eq!(ctl.stage_spot(0.1, 0.7, REACH), clock);
}

#[test]
fn stagedrag_moves_and_snaps_in_one_undo_step() {
  let mut ctl = stage_mode();
  drag(&mut ctl, CLOCK, (0.31, -0.3), true);
  assert_eq!(selected(&ctl).as_deref(), Some("stage-clock"));
  assert_eq!(clock_place(&ctl), [0.337, 0.3185, 0.296, 0.193]);
  assert_eq!(
    guides(&ctl),
    [
      (GuideOrientation::Vertical, 0.633, SnapGuideKind::Element),
      (GuideOrientation::Horizontal, 0.3185, SnapGuideKind::Element)
    ]
  );
  assert!(ctl.history.past.is_empty(), "not before the release");
  ctl.stage_release();
  assert!(ctl.canvas.guides.is_empty() && ctl.stage_view().dirty);
  assert_eq!(ctl.history.past.len(), 1);
  assert_eq!(ctl.history.undo_label(), Some("Move stage item"));

  // Undo brings back the place and the item that was selected before.
  let be = FakeBackend::new();
  ctl.undo(&be);
  assert_eq!(clock_place(&ctl), [0.025, 0.637, 0.296, 0.193]);
  assert_eq!(selected(&ctl).as_deref(), Some("stage-current"));
  ctl.redo(&be);
  assert_eq!(clock_place(&ctl), [0.337, 0.3185, 0.296, 0.193]);
  assert_eq!(selected(&ctl).as_deref(), Some("stage-clock"));

  let mut ctl = stage_mode();
  drag(&mut ctl, CLOCK, (-0.5, 0.0), true);
  assert_eq!(clock_place(&ctl), [0.0, 0.637, 0.296, 0.193]);
  assert_eq!(guides(&ctl)[0].2, SnapGuideKind::Edge);
  let mut ctl = stage_mode();
  drag(&mut ctl, CLOCK, (0.1, 0.05), false);
  assert_eq!(clock_place(&ctl), [0.125, 0.687, 0.296, 0.193]);
  assert!(ctl.canvas.guides.is_empty());
}

#[test]
fn stagedrag_resizes_from_a_handle() {
  for (by, snaps, want) in [
    ((0.04, 0.1), false, [0.025, 0.637, 0.336, 0.293]),
    ((0.01, 0.1), true, [0.025, 0.637, 0.304, 0.276]),
  ] {
    let mut ctl = stage_mode();
    ctl.stage_select_item(Some("stage-clock"));
    drag(&mut ctl, CLOCK_SE, by, snaps);
    assert_eq!(clock_place(&ctl), want);
    assert_eq!(ctl.canvas.guides.len(), if snaps { 2 } else { 0 });
    ctl.stage_release();
    assert_eq!(ctl.history.undo_label(), Some("Resize stage item"));
  }
}

#[test]
fn stagedrag_a_click_only_selects() {
  let mut ctl = stage_mode();
  ctl.stage_press(CLOCK.0, CLOCK.1, REACH);
  ctl.stage_release();
  assert_eq!(selected(&ctl).as_deref(), Some("stage-clock"));
  ctl.stage_press(0.01, 0.5, REACH); // beside every box
  ctl.stage_drag_to(0.3, 0.5, true);
  ctl.stage_release();
  assert_eq!(selected(&ctl), None);
  ctl.stage_drag_to(0.3, 0.5, true); // without a press nothing moves
  assert_eq!(clock_place(&ctl), [0.025, 0.637, 0.296, 0.193]);
  assert!(ctl.history.past.is_empty() && !ctl.stage_view().dirty);
}

#[test]
fn stagedrag_read_only_library_selects_and_moves_nothing() {
  let mut ctl = stage_mode();
  ctl.library_lock.read_only = true;
  // No handle at the corner of the selected box.
  let current = CanvasSpot::Layer("stage-current".to_string());
  assert_eq!(ctl.stage_spot(0.633, 0.6, REACH), current);
  drag(&mut ctl, CLOCK, (0.1, 0.05), false);
  ctl.stage_release();
  assert_eq!(selected(&ctl), None); // React: the press reaches the canvas
  assert_eq!(clock_place(&ctl), [0.025, 0.637, 0.296, 0.193]);
  assert!(ctl.history.past.is_empty() && !ctl.stage_view().dirty);
}

#[test]
fn stagedrag_ends_with_the_stage_mode() {
  let mut ctl = stage_mode();
  drag(&mut ctl, CLOCK, (0.31, -0.3), true);
  assert!(!ctl.canvas.guides.is_empty());
  ctl.mode = StudioMode::Edit; // a shortcut during the drag
  ctl.sync_stage_draft();
  assert!(ctl.canvas.guides.is_empty());
  ctl.stage_drag_to(0.5, 0.5, true);
  ctl.stage_release();
  assert!(ctl.history.past.is_empty());
}
