//! ui::bind::layout -- splitter sizes, bottom bin and bottom tab on the saved workspace layout
//! (React `WorkspaceLayout.tsx`, `BottomBin.tsx`).
//! Layer: ui  Rank: 4 (see `ui::bind`)
//! Invariant: a value is saved only when it differs from the state, so a redraw never saves.

use std::rc::Rc;

use presenting_core::ports::Backend;
use presenting_core::settings::WorkspaceLayout;
use presenting_core::workspace::BottomBinTabId;
use serde_json::json;
use slint::ComponentHandle;

use super::Studio;
use crate::resize::compute_media_preview_width;
use crate::state::control::ControlState;
use crate::{ControlWindow, MediaBridge};

/// Bottom tabs in display order.
const TABS: [(BottomBinTabId, &str); 8] = [
  (BottomBinTabId::Songs, "songs"),
  (BottomBinTabId::Presentations, "presentations"),
  (BottomBinTabId::Media, "media"),
  (BottomBinTabId::Bible, "bible"),
  (BottomBinTabId::Audio, "audio"),
  (BottomBinTabId::Templates, "templates"),
  (BottomBinTabId::Timers, "timers"),
  (BottomBinTabId::Messages, "messages"),
];

/// Connect the window's `layout-changed` callback.
pub(super) fn wire(window: &ControlWindow, studio: &Rc<Studio>) {
  let changed = || {
    let st = Rc::clone(studio);
    let weak = window.as_weak();
    move || {
      let Some(window) = weak.upgrade() else {
        return;
      };
      let shown = Shown::read(&window);
      st.dispatch(move |state, be| save(state, be, &shown));
    }
  };
  window.on_layout_changed(changed());
  let bridge = window.global::<MediaBridge>();
  bridge.on_preview_resized(changed());
  bridge.on_resize_preview(compute_media_preview_width);
}

/// Saved width of the Media preview pane.
fn preview_width(layout: &WorkspaceLayout) -> u32 {
  layout.media_preview_width_px.unwrap_or(220)
}

/// Copy the saved layout to the window; a drag in progress keeps its own sizes.
pub(super) fn refresh(window: &ControlWindow, state: &ControlState) {
  let bridge = window.global::<MediaBridge>();
  if window.get_layout_dragging() || bridge.get_preview_dragging() {
    return;
  }
  let layout = &state.settings.machine.workspace_layout;
  bridge.set_preview_width(preview_width(layout) as f32);
  window.set_left_col_width(layout.left_column_width_px as f32);
  window.set_right_col_width(layout.right_column_width_px as f32);
  window.set_bottom_bin_height(layout.bottom_bin_height_px as f32);
  window.set_bottom_bin_collapsed(layout.bottom_bin_collapsed);
  window.set_active_bottom_tab(tab_index(layout));
}

fn tab_index(layout: &WorkspaceLayout) -> i32 {
  let found = TABS
    .iter()
    .position(|(_, name)| *name == layout.active_bottom_tab);
  found
    .and_then(|index| i32::try_from(index).ok())
    .unwrap_or(0)
}

/// What the window shows now.
struct Shown {
  left: u32,
  right: u32,
  bottom: u32,
  preview: u32,
  collapsed: bool,
  tab: i32,
}

impl Shown {
  fn read(window: &ControlWindow) -> Self {
    // Column widths are clamped to positive pixels by `ui::resize`.
    let px = |value: f32| value.round().max(0.0) as u32;
    Self {
      left: px(window.get_left_col_width()),
      right: px(window.get_right_col_width()),
      bottom: px(window.get_bottom_bin_height()),
      preview: px(window.global::<MediaBridge>().get_preview_width()),
      collapsed: window.get_bottom_bin_collapsed(),
      tab: window.get_active_bottom_tab(),
    }
  }
}

fn save(state: &mut ControlState, be: &dyn Backend, shown: &Shown) {
  let layout = state.settings.machine.workspace_layout.clone();
  if shown.tab != tab_index(&layout) {
    let index = usize::try_from(shown.tab).unwrap_or(0);
    if let Some((tab, _)) = TABS.get(index) {
      state.set_bottom_tab(be, *tab); // also expands the bin
    }
  } else if shown.collapsed != layout.bottom_bin_collapsed {
    state.set_bottom_bin_collapsed(be, shown.collapsed);
  }
  let sizes = [
    ("leftColumnWidthPx", shown.left, layout.left_column_width_px),
    (
      "rightColumnWidthPx",
      shown.right,
      layout.right_column_width_px,
    ),
    (
      "bottomBinHeightPx",
      shown.bottom,
      layout.bottom_bin_height_px,
    ),
    ("mediaPreviewWidthPx", shown.preview, preview_width(&layout)),
  ];
  for (key, now, saved) in sizes {
    if now != saved {
      // React shows no message when a size cannot be saved.
      let _ = state
        .settings
        .update_workspace_layout(be, &json!({ key: now }));
    }
  }
}
