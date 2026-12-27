//! ui::bind::edit_template -- Template editor on `ControlState` (React `EditMode.tsx`).
//! Layer: ui  Rank: 4 (see `ui::bind`)
//! Invariant: the panel shows the draft of the Template editor; a read-only library creates, copies and
//! saves nothing.

use std::rc::Rc;

use presenting_core::geometry::{NormalizedRect, compute_safe_area_rect};
use presenting_core::types::LayoutElementType;
use presenting_core::workspace::{EditModeTarget, TemplateContentType};
use slint::{ComponentHandle, SharedString};

use super::edit_mode::{canvas_box, layer_row, layers_top_first};
use super::service::row_number;
use super::{Studio, sync_rows};
use crate::state::control::ControlState;
use crate::{ControlWindow, EditBridge, EditLayerData};

/// React `SAMPLE_SLIDE_LINES`, shown when no slide is on the output.
const SAMPLE_LINES: [&str; 2] = [
  "I once was lost, but now am found",
  "Was blind, but now I see",
];

/// The content type of a row of the "Default For" select (React `CONTENT_DEFAULT_ITEMS` after "None").
fn content_type_of(row: i32) -> Option<TemplateContentType> {
  match row {
    1 => Some(TemplateContentType::Song),
    2 => Some(TemplateContentType::Scripture),
    3 => Some(TemplateContentType::Presentation),
    4 => Some(TemplateContentType::MediaText),
    _ => None,
  }
}

/// Connect the panel's callbacks of the Template editor.
pub(super) fn wire(window: &ControlWindow, studio: &Rc<Studio>) {
  let bridge = window.global::<EditBridge>();
  let st = Rc::clone(studio);
  bridge.on_new_template_clicked(move || st.dispatch(|state, be| state.template_new(be)));
  let st = Rc::clone(studio);
  bridge.on_copy_template_clicked(move || st.dispatch(|state, be| state.template_copy(be)));
  let st = Rc::clone(studio);
  bridge.on_template_picked(move |row| {
    st.dispatch(move |state, _| {
      let id = usize::try_from(row)
        .ok()
        .and_then(|at| state.templates.get(at))
        .map(|t| t.id.clone());
      if let Some(id) = id {
        state.set_editing_template_id(&id);
      }
    });
  });
  let st = Rc::clone(studio);
  bridge.on_template_renamed(move |name| {
    st.dispatch(move |state, _| state.template_rename(&name));
  });
  let st = Rc::clone(studio);
  bridge.on_default_for_picked(move |row| {
    st.dispatch(move |state, be| state.template_set_default_for(be, content_type_of(row)));
  });
}

/// Copy the Template editor's state to the panel (the Slide editor's is `edit_mode`).
pub(super) fn refresh(window: &ControlWindow, state: &ControlState) {
  let bridge = window.global::<EditBridge>();
  if state.edit_mode_target != EditModeTarget::Template {
    return;
  }
  let draft = &state.template_draft;
  let names = state
    .templates
    .iter()
    .map(|t| SharedString::from(t.name.as_str()));
  if let Some(model) = sync_rows(&bridge.get_template_options(), names.collect()) {
    bridge.set_template_options(model);
  }
  let at = state
    .templates
    .iter()
    .position(|t| t.id == draft.template.id);
  bridge.set_selected_template(at.map_or(-1, |at| row_number(Some(at))));
  bridge.set_template_name(draft.template.name.as_str().into());
  bridge.set_default_for_idx(match state.template_default_for() {
    None => 0,
    Some(TemplateContentType::Song) => 1,
    Some(TemplateContentType::Scripture) => 2,
    Some(TemplateContentType::Presentation) => 3,
    Some(TemplateContentType::MediaText) => 4,
  });

  let layers = layers_top_first(state);
  let rows: Vec<EditLayerData> = layers.iter().map(|el| layer_row(el, false)).collect();
  if let Some(model) = sync_rows(&bridge.get_template_layers(), rows) {
    bridge.set_template_layers(model);
  }
  let selected = layers
    .iter()
    .position(|el| Some(&el.id) == draft.selected_id.as_ref());
  bridge.set_selected_layer(selected.map_or(-1, |at| row_number(Some(at))));
  bridge.set_layer_actions_disabled(selected.is_none());

  // The boxes sit inside the title-safe area, like React's `content_inset`.
  let inset = compute_safe_area_rect(state.settings.machine.safe_area_pct);
  let live = &state.output.output_state.content.lines;
  let lines = if live.is_empty() {
    SAMPLE_LINES.join("\n")
  } else {
    live.join("\n")
  };
  let mut ordered: Vec<_> = draft.template.elements.iter().collect();
  ordered.sort_by(|a, b| a.z.partial_cmp(&b.z).unwrap_or(std::cmp::Ordering::Equal));
  let boxes = ordered.into_iter().map(|el| {
    let rect = NormalizedRect {
      x: inset.x + el.x * inset.w,
      y: inset.y + el.y * inset.h,
      w: el.w * inset.w,
      h: el.h * inset.h,
    };
    let selected = Some(&el.id) == draft.selected_id.as_ref();
    let text = match el.element_type {
      LayoutElementType::Content => lines.clone(),
      LayoutElementType::Text | LayoutElementType::Copyright => el.text.clone().unwrap_or_default(),
      _ => String::new(),
    };
    canvas_box(el, rect, selected, selected, &text)
  });
  if let Some(model) = sync_rows(&bridge.get_canvas_boxes(), boxes.collect()) {
    bridge.set_canvas_boxes(model);
  }
}
