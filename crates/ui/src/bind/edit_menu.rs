//! ui::bind::edit_menu -- the menus of the Edit mode: layer rows, filmstrip slides and "+ Element"
//! (React `SlideEditor.tsx` `buildLayerMenu`, `buildFilmstripMenu`, `ADD_ELEMENT_OPTIONS`; `EditMode.tsx` `buildLayerMenu`).
//! Layer: ui  Rank: 4 (see `ui::bind`)
//! Invariant: entries are React's, in React's order; a stale row gives no entry and does nothing.

use presenting_core::geometry::ZOrderDirection;
use presenting_core::group_colors::build_flat_deck_slides;
use presenting_core::ports::Backend;
use presenting_core::slide_elements::has_slide_element_override;
use presenting_core::types::LayoutElementType;

use super::RowMenu;
use super::edit_mode::layer_id_at;
use super::service_menu::{icon, menu_item, menu_separator};
use crate::generated::UiContextMenuItem;
use crate::state::control::ControlState;

/// Menu of a layer row of the Slide editor.
pub(super) const SLIDE_LAYER: RowMenu = RowMenu {
  kind: "edit-slide-layer",
  items: slide_layer_items,
  run: slide_layer_run,
};

/// Menu of a layer row of the Template editor.
pub(super) const TEMPLATE_LAYER: RowMenu = RowMenu {
  kind: "edit-template-layer",
  items: template_layer_items,
  run: template_layer_run,
};

/// Menu of a filmstrip slide.
pub(super) const SLIDE_THUMB: RowMenu = RowMenu {
  kind: "edit-slide-thumb",
  items: thumb_items,
  run: thumb_run,
};

/// Menu of the "+ Element" button (the row is not used).
pub(super) const ADD_ELEMENT: RowMenu = RowMenu {
  kind: "edit-add-element",
  items: add_items,
  run: add_run,
};

fn disabled_if(off: bool, entry: UiContextMenuItem) -> UiContextMenuItem {
  UiContextMenuItem {
    disabled: off,
    ..entry
  }
}

fn slide_layer_items(state: &ControlState, index: i32) -> Vec<UiContextMenuItem> {
  let Some(id) = layer_id_at(state, index) else {
    return Vec::new();
  };
  let Some(el) = state
    .slide_draft
    .snapshot
    .elements
    .iter()
    .find(|el| el.id == id)
  else {
    return Vec::new();
  };
  let off = state.library_lock.read_only;
  let locked = el.locked == Some(true);
  let hidden = el.hidden == Some(true);
  let lock = if locked {
    menu_item("layer-lock", "Unlock", icon!("lock-open"))
  } else {
    menu_item("layer-lock", "Lock", icon!("lock"))
  };
  let hide = if hidden {
    menu_item("layer-hide", "Show Layer", icon!("eye"))
  } else {
    menu_item("layer-hide", "Hide Layer", icon!("eye-off"))
  };
  vec![
    disabled_if(off, menu_item("layer-front", "Bring to Front", b"")),
    disabled_if(off, menu_item("layer-up", "Bring Forward", b"")),
    disabled_if(off, menu_item("layer-down", "Send Backward", b"")),
    disabled_if(off, menu_item("layer-back", "Send to Back", b"")),
    menu_separator(),
    disabled_if(off, menu_item("layer-dup", "Duplicate", icon!("copy"))),
    disabled_if(off, lock),
    disabled_if(off, hide),
    menu_separator(),
    UiContextMenuItem {
      danger: true,
      disabled: off || state.slide_draft.snapshot.elements.len() <= 1,
      ..menu_item("layer-del", "Delete", icon!("trash"))
    },
  ]
}

fn slide_layer_run(state: &mut ControlState, _be: &dyn Backend, index: i32, id: &str) {
  let Some(target) = layer_id_at(state, index) else {
    return;
  };
  match id {
    "layer-front" => state.slide_reorder_layer(&target, ZOrderDirection::Front),
    "layer-up" => state.slide_reorder_layer(&target, ZOrderDirection::Up),
    "layer-down" => state.slide_reorder_layer(&target, ZOrderDirection::Down),
    "layer-back" => state.slide_reorder_layer(&target, ZOrderDirection::Back),
    "layer-dup" => state.slide_duplicate_layer(&target),
    "layer-lock" => state.slide_toggle_lock(&target),
    "layer-hide" => state.slide_toggle_visibility(&target),
    "layer-del" => state.slide_delete_layer(&target),
    _ => {}
  }
}

fn template_layer_items(state: &ControlState, index: i32) -> Vec<UiContextMenuItem> {
  if layer_id_at(state, index).is_none() {
    return Vec::new();
  }
  vec![
    menu_item("layer-up", "Bring Forward", b""),
    menu_item("layer-down", "Send Backward", b""),
    menu_item("layer-front", "Bring to Front", b""),
    menu_item("layer-back", "Send to Back", b""),
    menu_separator(),
    menu_item("layer-dup", "Duplicate Layer", b""),
    UiContextMenuItem {
      danger: true,
      disabled: state.template_draft.template.elements.len() <= 1,
      ..menu_item("layer-del", "Delete Layer", b"")
    },
  ]
}

fn template_layer_run(state: &mut ControlState, _be: &dyn Backend, index: i32, id: &str) {
  let Some(target) = layer_id_at(state, index) else {
    return;
  };
  match id {
    "layer-up" => state.template_reorder_layer(&target, ZOrderDirection::Up),
    "layer-down" => state.template_reorder_layer(&target, ZOrderDirection::Down),
    "layer-front" => state.template_reorder_layer(&target, ZOrderDirection::Front),
    "layer-back" => state.template_reorder_layer(&target, ZOrderDirection::Back),
    "layer-dup" => state.template_duplicate_layer(&target),
    "layer-del" => state.template_delete_layer(&target),
    _ => {}
  }
}

/// The slide of a filmstrip card.
fn slide_at(state: &ControlState, index: i32) -> Option<presenting_core::content::Slide> {
  let at = usize::try_from(index).ok()?;
  state.slide_editor_slide()?;
  build_flat_deck_slides(state.active_deck.as_ref())
    .into_iter()
    .nth(at)
    .map(|flat| flat.slide)
}

fn thumb_items(state: &ControlState, index: i32) -> Vec<UiContextMenuItem> {
  let Some(slide) = slide_at(state, index) else {
    return Vec::new();
  };
  let off = state.library_lock.read_only;
  let count = build_flat_deck_slides(state.active_deck.as_ref()).len();
  vec![
    disabled_if(
      off,
      menu_item("thumb-dup", "Duplicate Slide", icon!("copy")),
    ),
    disabled_if(
      off || !has_slide_element_override(Some(&slide)),
      menu_item("thumb-reset", "Reset Slide to Template", icon!("refresh")),
    ),
    menu_separator(),
    UiContextMenuItem {
      danger: true,
      disabled: off || count <= 1,
      ..menu_item("thumb-del", "Delete Slide", icon!("trash"))
    },
  ]
}

fn thumb_run(state: &mut ControlState, be: &dyn Backend, index: i32, id: &str) {
  let Some(slide) = slide_at(state, index) else {
    return;
  };
  match id {
    "thumb-dup" => state.slide_duplicate_presentation_slide(be, &slide.id),
    "thumb-reset" if has_slide_element_override(Some(&slide)) => {
      state.request_reset_slide_to_template(be, &slide.id);
    }
    "thumb-del" => state.request_delete_presentation_slide(be, &slide.id),
    _ => {}
  }
}

/// React `ADD_ELEMENT_OPTIONS` with its labels.
const ADD_OPTIONS: [(&str, &str, LayoutElementType); 7] = [
  ("add-text", "Text Box", LayoutElementType::Text),
  ("add-shape", "Shape", LayoutElementType::Shape),
  ("add-image", "Image", LayoutElementType::Image),
  ("add-media", "Video / Media", LayoutElementType::Media),
  ("add-timer", "Timer", LayoutElementType::Timer),
  ("add-copyright", "Copyright", LayoutElementType::Copyright),
  ("add-content", "Slide Content", LayoutElementType::Content),
];

fn add_items(_state: &ControlState, _index: i32) -> Vec<UiContextMenuItem> {
  ADD_OPTIONS
    .iter()
    .map(|(id, label, kind)| {
      let icon: &[u8] = match kind {
        LayoutElementType::Text => icon!("sparkles"),
        LayoutElementType::Shape => icon!("box"),
        LayoutElementType::Image => icon!("photo"),
        LayoutElementType::Media => icon!("movie"),
        LayoutElementType::Timer => icon!("clock"),
        LayoutElementType::Copyright => icon!("copyright"),
        LayoutElementType::Content => icon!("letter-t"),
      };
      menu_item(id, label, icon)
    })
    .collect()
}

fn add_run(state: &mut ControlState, _be: &dyn Backend, _index: i32, id: &str) {
  if let Some((_, _, kind)) = ADD_OPTIONS.iter().find(|(option, _, _)| *option == id) {
    state.slide_add_element(*kind);
  }
}
