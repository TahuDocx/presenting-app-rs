//! ui::bind::stage_menu -- the right-click menu of a Stage canvas box (React `StageMode.tsx`
//! `buildItemMenu`).
//! Layer: ui  Rank: 4 (see `ui::bind`)
//! Invariant: entries are React's, in React's order; a stale box gives no entry and does nothing.

use presenting_core::ports::Backend;

use super::RowMenu;
use super::service_menu::{icon, menu_item, menu_separator};
use crate::generated::UiContextMenuItem;
use crate::state::control::ControlState;

/// Menu of a canvas box; the row is the box's position in the draft.
pub(super) const MENU: RowMenu = RowMenu {
  kind: "stage-item",
  items,
  run,
};

/// The id of the item shown at box position `index`.
fn item_id(state: &ControlState, index: i32) -> Option<String> {
  let at = usize::try_from(index).ok()?;
  let view = state.stage_view();
  view.layout.items.get(at).map(|item| item.id.clone())
}

fn items(state: &ControlState, index: i32) -> Vec<UiContextMenuItem> {
  if item_id(state, index).is_none() {
    return Vec::new();
  }
  let read_only = state.library_lock.read_only;
  let count = state.stage_view().layout.items.len();
  vec![
    UiContextMenuItem {
      disabled: read_only,
      ..menu_item("stage-dup", "Duplicate Item", icon!("copy"))
    },
    menu_separator(),
    UiContextMenuItem {
      danger: true,
      disabled: read_only || count <= 1,
      ..menu_item("stage-del", "Remove from Canvas", icon!("trash"))
    },
  ]
}

fn run(state: &mut ControlState, _be: &dyn Backend, index: i32, id: &str) {
  let Some(item) = item_id(state, index) else {
    return;
  };
  match id {
    "stage-dup" => state.stage_duplicate_item(&item),
    "stage-del" => state.stage_delete_item(&item),
    _ => {}
  }
}
