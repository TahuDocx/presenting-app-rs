//! ui::bind::edit_mode -- Edit mode shell and Slide editor on `ControlState` (React `SlideEditor.tsx`, `EditMode.tsx` toolbar).
//! Layer: ui  Rank: 4 (see `ui::bind`)
//! Invariant: a layer row or slide card is a place in the lists the panel shows (layers top first, slides
//! in deck order); a read-only library changes nothing.

use std::rc::Rc;

use presenting_core::content::{DeckItemKind, PresentationSummary};
use presenting_core::geometry::ZOrderDirection;
use presenting_core::group_colors::build_flat_deck_slides;
use presenting_core::js_text::js_trim;
use presenting_core::ports::Backend;
use presenting_core::slide_elements::has_slide_element_override;
use presenting_core::types::{LayoutElement, LayoutElementType};
use presenting_core::workspace::EditModeTarget;
use slint::{ComponentHandle, SharedString};

use super::service::row_number;
use super::{Studio, sync_rows};
use crate::state::control::ControlState;
use crate::{ControlWindow, EditBridge, EditLayerData, EditThumbData};

/// The layers of the open editor, top first (React `sorted_layers_top_down` / `layers_top_first`).
pub(super) fn layers_top_first(state: &ControlState) -> Vec<LayoutElement> {
  let elements = match state.edit_mode_target {
    EditModeTarget::Slide => &state.slide_draft.snapshot.elements,
    EditModeTarget::Template => &state.template_draft.template.elements,
  };
  let mut layers = elements.clone();
  layers.sort_by(|a, b| b.z.partial_cmp(&a.z).unwrap_or(std::cmp::Ordering::Equal));
  layers
}

/// The id of the layer on a row of the layer list.
pub(super) fn layer_id_at(state: &ControlState, row: i32) -> Option<String> {
  let at = usize::try_from(row).ok()?;
  layers_top_first(state).get(at).map(|el| el.id.clone())
}

/// The id of the selected layer of the open editor.
fn selected_id(state: &ControlState) -> Option<String> {
  match state.edit_mode_target {
    EditModeTarget::Slide => state.slide_draft.selected_id.clone(),
    EditModeTarget::Template => state.template_draft.selected_id.clone(),
  }
}

/// React's lower-case element type name.
fn kind_name(element_type: LayoutElementType) -> &'static str {
  match element_type {
    LayoutElementType::Content => "content",
    LayoutElementType::Text => "text",
    LayoutElementType::Copyright => "copyright",
    LayoutElementType::Image => "image",
    LayoutElementType::Shape => "shape",
    LayoutElementType::Media => "media",
    LayoutElementType::Timer => "timer",
  }
}

/// The type behind an `add-element` name.
fn element_type_of(name: &str) -> Option<LayoutElementType> {
  Some(match name {
    "text" => LayoutElementType::Text,
    "shape" => LayoutElementType::Shape,
    "image" => LayoutElementType::Image,
    "media" => LayoutElementType::Media,
    "timer" => LayoutElementType::Timer,
    "copyright" => LayoutElementType::Copyright,
    "content" => LayoutElementType::Content,
    _ => return None,
  })
}

/// The name of a layer in the layer list (React `layerDisplayName`; the Slide and the Template editor differ).
pub(super) fn layer_title(el: &LayoutElement, slide: bool) -> String {
  let typed = el
    .text
    .as_deref()
    .map(js_trim)
    .filter(|text| !text.is_empty())
    .map(|text| text.chars().take(22).collect::<String>());
  match el.element_type {
    LayoutElementType::Content if slide => "Slide Content".to_string(),
    LayoutElementType::Content => "Lyric Content".to_string(),
    LayoutElementType::Text => typed.unwrap_or_else(|| "Text Box".to_string()),
    LayoutElementType::Shape => "Backdrop Shape".to_string(),
    LayoutElementType::Copyright if slide => "Copyright".to_string(),
    LayoutElementType::Copyright => "Copyright Footer".to_string(),
    LayoutElementType::Timer => "Timer".to_string(),
    LayoutElementType::Image if slide && el.is_background == Some(true) => {
      "Background Image".to_string()
    }
    LayoutElementType::Image => "Image".to_string(),
    LayoutElementType::Media if slide && el.is_background == Some(true) => {
      "Background Media".to_string()
    }
    LayoutElementType::Media => "Media".to_string(),
  }
}

/// A layer row of the list.
pub(super) fn layer_row(el: &LayoutElement, slide: bool) -> EditLayerData {
  EditLayerData {
    title: layer_title(el, slide).into(),
    kind: kind_name(el.element_type).into(),
    z: row_number(Some(rounded(el.z))),
    locked: el.locked == Some(true),
    hidden: el.hidden == Some(true),
  }
}

fn rounded(value: f64) -> usize {
  value.round().max(0.0) as usize
}

/// The presentations that the card without a presentation offers.
fn guard_decks(state: &ControlState) -> impl Iterator<Item = &PresentationSummary> {
  let decks = state.presentations.iter();
  decks.filter(|deck| deck.corrupt != Some(true)).take(6)
}

/// The card's button: convert the open song and edit the result, or make a new presentation.
fn run_guard_action(state: &mut ControlState, be: &dyn Backend) {
  if state.library_lock.read_only {
    return;
  }
  let Some(slug) = state.active_song.as_ref().map(|song| song.slug.clone()) else {
    state.open_new_presentation_modal();
    return;
  };
  if let Some(made) = state.convert_song_to_presentation(be, &slug) {
    state.open_slide_editor(be, Some(&made.slug), None);
  }
}

fn wire_guard(bridge: &EditBridge<'_>, studio: &Rc<Studio>) {
  let st = Rc::clone(studio);
  bridge.on_guard_action_clicked(move || st.dispatch(run_guard_action));
  let st = Rc::clone(studio);
  bridge.on_guard_deck_clicked(move |index| {
    st.dispatch(move |state, be| {
      let index = usize::try_from(index).ok();
      let deck = index.and_then(|index| guard_decks(state).nth(index));
      if let Some(slug) = deck.map(|deck| deck.slug.clone()) {
        state.open_slide_editor(be, Some(&slug), None);
      }
    });
  });
}

/// The card in place of the canvas while no presentation is open (React `slide-editor-guard`).
fn refresh_guard(bridge: &EditBridge<'_>, state: &ControlState, is_open: bool) {
  bridge.set_guard_visible(!is_open);
  if is_open {
    return;
  }
  let (title, copy, action) = match &state.active_song {
    Some(song) => (
      format!("\"{}\" is template-driven", song.title),
      "Songs stay linked to lyrics.txt and use shared Templates. Convert this song to a Presentation \
       to unlock per-slide shapes, images, and custom layouts.",
      "Convert to Presentation…",
    ),
    None => (
      "No Presentation selected".to_string(),
      "Create a Presentation or select one from the Presentations library to design custom per-slide \
       layouts.",
      "+ New Presentation",
    ),
  };
  bridge.set_guard_title(title.into());
  bridge.set_guard_copy(copy.into());
  bridge.set_guard_action(action.into());
  let decks = guard_decks(state).map(|deck| deck.title.as_str().into());
  if let Some(model) = sync_rows(&bridge.get_guard_decks(), decks.collect()) {
    bridge.set_guard_decks(model);
  }
}

/// Connect the panel's callbacks of the shell and the Slide editor.
pub(super) fn wire(window: &ControlWindow, studio: &Rc<Studio>) {
  let bridge = window.global::<EditBridge>();
  wire_guard(&bridge, studio);
  let st = Rc::clone(studio);
  bridge.on_target_selected(move |tab| {
    let target = if tab == 1 {
      EditModeTarget::Template
    } else {
      EditModeTarget::Slide
    };
    st.dispatch(move |state, _| state.set_edit_mode_target(target));
  });
  let st = Rc::clone(studio);
  let weak = window.as_weak();
  bridge.on_layer_clicked(move |row| {
    if let Some(window) = weak.upgrade() {
      window.invoke_focus_keys();
    }
    st.dispatch(move |state, _| {
      let Some(id) = layer_id_at(state, row) else {
        return;
      };
      match state.edit_mode_target {
        EditModeTarget::Slide => state.select_slide_layer(Some(&id)),
        EditModeTarget::Template => state.select_template_layer(&id),
      }
    });
  });
  let st = Rc::clone(studio);
  bridge.on_layer_visibility_clicked(move |row| {
    st.dispatch(move |state, _| {
      if let Some(id) = layer_id_at(state, row) {
        state.slide_toggle_visibility(&id);
      }
    });
  });
  let st = Rc::clone(studio);
  bridge.on_layer_lock_clicked(move |row| {
    st.dispatch(move |state, _| {
      if let Some(id) = layer_id_at(state, row) {
        state.slide_toggle_lock(&id);
      }
    });
  });
  let st = Rc::clone(studio);
  bridge.on_add_element(move |name| {
    let Some(element_type) = element_type_of(&name) else {
      return;
    };
    st.dispatch(move |state, _| match state.edit_mode_target {
      EditModeTarget::Slide => state.slide_add_element(element_type),
      EditModeTarget::Template => state.template_add_element(element_type),
    });
  });
  for (direction, bring) in [(ZOrderDirection::Up, true), (ZOrderDirection::Down, false)] {
    let st = Rc::clone(studio);
    let run = move || {
      st.dispatch(move |state, _| {
        let Some(id) = selected_id(state) else {
          return;
        };
        match state.edit_mode_target {
          EditModeTarget::Slide => state.slide_reorder_layer(&id, direction),
          EditModeTarget::Template => state.template_reorder_layer(&id, direction),
        }
      });
    };
    if bring {
      bridge.on_bring_up(run);
    } else {
      bridge.on_send_down(run);
    }
  }
  let st = Rc::clone(studio);
  bridge.on_duplicate_layer(move || {
    st.dispatch(|state, _| {
      if let Some(id) = selected_id(state) {
        state.slide_duplicate_layer(&id);
      }
    });
  });
  let st = Rc::clone(studio);
  bridge.on_reset_slide_clicked(move || {
    st.dispatch(|state, be| {
      if let Some(flat) = state.slide_editor_slide() {
        state.request_reset_slide_to_template(be, &flat.slide.id);
      }
    });
  });
  let st = Rc::clone(studio);
  let weak = window.as_weak();
  bridge.on_slide_clicked(move |index| {
    if let Some(window) = weak.upgrade() {
      window.invoke_focus_keys();
    }
    st.dispatch(move |state, _| {
      let flat = build_flat_deck_slides(state.active_deck.as_ref());
      let id = usize::try_from(index)
        .ok()
        .and_then(|at| flat.get(at))
        .map(|f| f.slide.id.clone());
      if id.is_some() && state.slide_editor_slide().is_some() {
        state.set_editing_slide_id(id.as_deref());
      }
    });
  });
  let st = Rc::clone(studio);
  bridge
    .on_add_slide_clicked(move || st.dispatch(|state, be| state.slide_add_presentation_slide(be)));
  let st = Rc::clone(studio);
  bridge.on_safe_area_changed(move |value| {
    st.dispatch(move |state, be| state.set_safe_area_pct(be, f64::from(value)));
  });
}

/// Copy the Slide editor's state to the panel (the Template editor's is `edit_template`).
pub(super) fn refresh(window: &ControlWindow, state: &ControlState) {
  let bridge = window.global::<EditBridge>();
  bridge.set_bound(true);
  if state.edit_mode_target != EditModeTarget::Slide {
    return;
  }
  let draft = &state.slide_draft;
  let open = state.slide_editor_slide();
  refresh_guard(&bridge, state, open.is_some());
  let layers = layers_top_first(state);
  let rows: Vec<EditLayerData> = layers.iter().map(|el| layer_row(el, true)).collect();
  if let Some(model) = sync_rows(&bridge.get_slide_layers(), rows) {
    bridge.set_slide_layers(model);
  }
  let selected = layers
    .iter()
    .position(|el| Some(&el.id) == draft.selected_id.as_ref());
  bridge.set_slide_layer(selected.map_or(-1, |at| row_number(Some(at))));
  bridge.set_layer_actions_disabled(selected.is_none() || state.library_lock.read_only);

  let flat = if state
    .active_deck
    .as_ref()
    .is_some_and(|d| d.kind == DeckItemKind::Presentation)
  {
    build_flat_deck_slides(state.active_deck.as_ref())
  } else {
    Vec::new()
  };
  let current = open.as_ref().map(|f| f.flat_index);
  bridge.set_selected_slide(current.map_or(0, |at| row_number(Some(at))));
  bridge.set_slide_count(row_number(Some(flat.len())));
  let thumbs = flat.iter().map(|item| {
    let is_current = Some(item.flat_index) == current;
    let overridden = if is_current {
      draft.snapshot.has_override
    } else {
      has_slide_element_override(Some(&item.slide))
    };
    EditThumbData {
      number: SharedString::from(format!("{:02}", item.flat_index + 1)),
      overridden,
    }
  });
  if let Some(model) = sync_rows(&bridge.get_filmstrip(), thumbs.collect()) {
    bridge.set_filmstrip(model);
  }

  let template_name = state.slide_deck_template().name;
  let persisted = open
    .as_ref()
    .is_some_and(|f| has_slide_element_override(Some(&f.slide)));
  let number = current.map_or(1, |at| at + 1);
  let text = if draft.snapshot.has_override {
    format!(
      "Slide {number} overrides {template_name} ({} layers).",
      draft.snapshot.elements.len()
    )
  } else {
    format!("Slide {number} inherits {template_name}.")
  };
  bridge.set_override_text(if open.is_some() { text } else { String::new() }.into());
  bridge.set_can_reset(!state.library_lock.read_only && (draft.snapshot.has_override || persisted));
}
