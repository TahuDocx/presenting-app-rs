//! ui::bind::edit_mode -- Edit mode shell and Slide editor on `ControlState` (React `SlideEditor.tsx`, `EditMode.tsx` toolbar).
//! Layer: ui  Rank: 4 (see `ui::bind`)
//! Invariant: a layer row or slide card is a place in the lists the panel shows (layers top first, slides
//! in deck order); a read-only library changes nothing.

use std::rc::Rc;

use presenting_core::content::DeckItemKind;
use presenting_core::geometry::{NormalizedRect, ZOrderDirection};
use presenting_core::group_colors::build_flat_deck_slides;
use presenting_core::js_text::js_trim;
use presenting_core::slide_elements::has_slide_element_override;
use presenting_core::types::{FontWeight, LayoutElement, LayoutElementType, TextAlign};
use presenting_core::workspace::EditModeTarget;
use slint::{Color, ComponentHandle, SharedString};

use super::service::row_number;
use super::{Studio, sync_rows};
use crate::state::control::ControlState;
use crate::{ControlWindow, EditBoxData, EditBridge, EditLayerData, EditThumbData};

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

/// A CSS colour as Slint's: `#rgb`, `#rrggbb`, `#rrggbbaa`, `rgb(r, g, b)` and `rgba(r, g, b, a)`.
pub(super) fn css_color(css: &str) -> Option<Color> {
  let css = css.trim();
  if let Some(hex) = css.strip_prefix('#') {
    let digit = |at: usize| {
      u8::from_str_radix(hex.get(at..=at)?, 16)
        .ok()
        .map(|d| d * 17)
    };
    let pair = |at: usize| u8::from_str_radix(hex.get(at..at + 2)?, 16).ok();
    return match hex.len() {
      3 => Some(Color::from_rgb_u8(digit(0)?, digit(1)?, digit(2)?)),
      6 => Some(Color::from_rgb_u8(pair(0)?, pair(2)?, pair(4)?)),
      8 => Some(Color::from_argb_u8(pair(6)?, pair(0)?, pair(2)?, pair(4)?)),
      _ => None,
    };
  }
  let inner = css
    .strip_prefix("rgba(")
    .or_else(|| css.strip_prefix("rgb("))?
    .strip_suffix(')')?;
  let parts: Vec<&str> = inner.split(',').map(str::trim).collect();
  let channel = |at: usize| {
    parts
      .get(at)?
      .parse::<f32>()
      .ok()
      .map(|v| v.clamp(0.0, 255.0).round() as u8)
  };
  let alpha = match parts.get(3) {
    Some(a) => (a.parse::<f32>().ok()?.clamp(0.0, 1.0) * 255.0).round() as u8,
    None => 255,
  };
  Some(Color::from_argb_u8(
    alpha,
    channel(0)?,
    channel(1)?,
    channel(2)?,
  ))
}

/// A layer of the canvas; `rect` is in fractions of the stage frame, `text` what the layer draws.
pub(super) fn canvas_box(
  el: &LayoutElement,
  rect: NormalizedRect,
  selected: bool,
  handles: bool,
  text: &str,
) -> EditBoxData {
  let style = &el.style;
  let weight = match &style.font_weight {
    Some(FontWeight::Number(number)) => number
      .as_u64()
      .and_then(|w| i32::try_from(w).ok())
      .unwrap_or(600),
    _ => 600,
  };
  let shown = if style.uppercase == Some(true) {
    text.to_uppercase()
  } else {
    text.to_string()
  };
  EditBoxData {
    x: rect.x as f32,
    y: rect.y as f32,
    w: rect.w as f32,
    h: rect.h as f32,
    selected,
    handles,
    text: shown.into(),
    size: style.font_size.unwrap_or(64.0) as f32,
    weight,
    color: style
      .color
      .as_deref()
      .and_then(css_color)
      .unwrap_or(Color::from_rgb_u8(255, 255, 255)),
    fill: el
      .fill
      .as_deref()
      .and_then(css_color)
      .unwrap_or(Color::from_argb_u8(0, 0, 0, 0)),
    radius: el.radius.unwrap_or(0.0) as f32,
    align: match style.align {
      Some(TextAlign::Left) => 0,
      Some(TextAlign::Right) => 2,
      _ => 1,
    },
  }
}

/// What a layer draws on the Slide editor's canvas: the slide lines for the content layer.
fn slide_text(state: &ControlState, el: &LayoutElement) -> String {
  match el.element_type {
    LayoutElementType::Content => state.slide_draft.snapshot.lines.join("\n"),
    LayoutElementType::Text | LayoutElementType::Copyright => el.text.clone().unwrap_or_default(),
    _ => String::new(),
  }
}

/// Connect the panel's callbacks of the shell and the Slide editor.
pub(super) fn wire(window: &ControlWindow, studio: &Rc<Studio>) {
  let bridge = window.global::<EditBridge>();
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
    let (lines, overridden) = if is_current {
      (draft.snapshot.lines.clone(), draft.snapshot.has_override)
    } else {
      (
        item.slide.lines.clone(),
        has_slide_element_override(Some(&item.slide)),
      )
    };
    EditThumbData {
      number: SharedString::from(format!("{:02}", item.flat_index + 1)),
      title: "".into(),
      body: lines.join("\n").into(),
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

  let mut boxes: Vec<&LayoutElement> = draft
    .snapshot
    .elements
    .iter()
    .filter(|el| el.hidden != Some(true))
    .collect();
  boxes.sort_by(|a, b| a.z.partial_cmp(&b.z).unwrap_or(std::cmp::Ordering::Equal));
  let canvas = boxes.into_iter().map(|el| {
    let is_selected = Some(&el.id) == draft.selected_id.as_ref();
    let handles = is_selected && el.locked != Some(true) && !state.library_lock.read_only;
    let rect = NormalizedRect {
      x: el.x,
      y: el.y,
      w: el.w,
      h: el.h,
    };
    canvas_box(el, rect, is_selected, handles, &slide_text(state, el))
  });
  if let Some(model) = sync_rows(&bridge.get_canvas_boxes(), canvas.collect()) {
    bridge.set_canvas_boxes(model);
  }
}
