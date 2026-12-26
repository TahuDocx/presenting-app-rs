//! ui::bind::preview_menu -- the menu of the Live Preview stage (React `PreviewPanel.tsx`).
//! Layer: ui  Rank: 4 (see `ui::bind`)
//! Invariant: entries are React's, in React's order; a chosen radio or check box shows a check.

use presenting_core::ports::Backend;
use presenting_core::types::ShowState;

use super::RowMenu;
use super::preview::{clear_all, is_clear_active};
use super::service_menu::{icon, menu_item, menu_separator};
use crate::generated::UiContextMenuItem;
use crate::state::control::ControlState;
use crate::state::output::{ClearLayerTarget, ScreenTarget};

/// Menu of the preview stage.
pub(super) const MENU: RowMenu = RowMenu {
  kind: "preview",
  items,
  run,
};

/// An entry with React's radio or check box: the icon is the check.
fn choice(id: &str, label: &str, checked: bool) -> UiContextMenuItem {
  let mark: &[u8] = if checked { icon!("check") } else { b"" };
  menu_item(id, label, mark)
}

fn items(state: &ControlState, _index: i32) -> Vec<UiContextMenuItem> {
  let output = &state.output.output_state;
  let screen = output.show_state;
  let program = !matches!(screen, ShowState::Black | ShowState::Logo);
  vec![
    menu_item("prev-clear-content", "Clear Content", b""),
    menu_item("prev-clear-bg", "Clear Background", b""),
    UiContextMenuItem {
      danger: true,
      ..menu_item("prev-clear-all", "Clear All", b"")
    },
    menu_separator(),
    choice("prev-program", "Program", program),
    choice("prev-black", "Black", screen == ShowState::Black),
    choice("prev-logo", "Logo", screen == ShowState::Logo),
    choice("prev-clear", "Clear", is_clear_active(state)),
    UiContextMenuItem {
      disabled: !matches!(output.logo_media, Some(Some(_))),
      ..menu_item("prev-clear-logo", "Clear Logo Media", b"")
    },
    menu_separator(),
    choice("prev-lock", "Lock Output", state.output_locked),
  ]
}

fn run(state: &mut ControlState, be: &dyn Backend, _index: i32, id: &str) {
  let screen = |target| match target {
    "prev-black" => ScreenTarget::Black,
    "prev-logo" => ScreenTarget::Logo,
    _ => ScreenTarget::Program,
  };
  match id {
    "prev-clear-content" => state.output.clear_layer(be, ClearLayerTarget::Content),
    "prev-clear-bg" => state.output.clear_layer(be, ClearLayerTarget::Bg),
    "prev-clear-all" => clear_all(state, be),
    "prev-program" | "prev-black" | "prev-logo" => {
      state.output.set_screen_override(be, screen(id));
    }
    "prev-clear" => state.output.toggle_clear_hold(be),
    "prev-clear-logo" => state.set_logo_media(be, None),
    "prev-lock" => state.toggle_output_lock(be),
    _ => {}
  }
}
