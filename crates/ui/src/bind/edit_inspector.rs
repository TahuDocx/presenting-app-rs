//! ui::bind::edit_inspector -- Element Inspector of the Edit mode (React `ElementProps.tsx`).
//! Layer: ui  Rank: 4 (see `ui::bind`)
//! Invariant: the inspector shows the selected layer of the open editor (Slide or Template) and every edit
//! goes to that editor's draft; Save and Apply act on the same editor.

use std::collections::HashSet;
use std::rc::Rc;

use presenting_core::geometry::AlignAction;
use presenting_core::js_text::js_trim;
use presenting_core::media::{MediaItem, MediaKind};
use presenting_core::types::{
  FontWeight, LayoutElement, LayoutElementType, TextAlign, TransitionKind,
};
use presenting_core::workspace::EditModeTarget;
use slint::{ComponentHandle, SharedString};

use super::{Studio, sync_rows};
use crate::state::control::{ControlState, ElementPatch, StylePatch};
use crate::{ControlWindow, EditBridge};

/// The weights of the weight select, in its order.
const WEIGHTS: [u32; 4] = [400, 500, 600, 700];

/// Prefix of the pinned (bundled) font entries (React `PINNED_FONT_PREFIX`).
const PINNED: &str = "pinned:";

/// The selected layer of the open editor.
pub(super) fn selected_element(state: &ControlState) -> Option<LayoutElement> {
  let (elements, selected) = match state.edit_mode_target {
    EditModeTarget::Slide => (
      &state.slide_draft.snapshot.elements,
      state.slide_draft.selected_id.as_deref(),
    ),
    EditModeTarget::Template => (
      &state.template_draft.template.elements,
      state.template_draft.selected_id.as_deref(),
    ),
  };
  elements
    .iter()
    .find(|el| Some(el.id.as_str()) == selected)
    .cloned()
}

/// React `extractPrimaryFontName`: the first family of a CSS font list, unquoted; `Inter` when empty.
pub(super) fn primary_font_name(css: Option<&str>) -> String {
  let first = css
    .and_then(|css| css.split(',').next())
    .map(|part| part.replace(['\'', '"'], "").trim().to_string())
    .unwrap_or_default();
  if first.is_empty() {
    "Inter".to_string()
  } else {
    first
  }
}

/// React `formatCssFontFamily`: a name with white space is quoted; `, sans-serif` follows.
fn css_font_family(name: &str) -> String {
  let clean = name.strip_prefix(PINNED).unwrap_or(name);
  if clean.chars().any(char::is_whitespace) {
    format!("\"{clean}\", sans-serif")
  } else {
    format!("{clean}, sans-serif")
  }
}

/// The font select of React's `FontPicker` as `(label, value)`: the bundled fonts first (`pinned:` values),
/// then every family sorted by name, then the current family when it is in neither list (`(Custom)`).
fn font_choices(state: &ControlState, current: &str) -> Vec<(String, String)> {
  let catalog = &state.font_catalog;
  // Hundreds of families, and this runs at every change in the Edit mode: compare each name once.
  let mut seen = HashSet::new();
  let families = catalog.bundled.iter().chain(&catalog.system);
  let mut all: Vec<&String> = families
    .filter(|family| seen.insert(family.to_lowercase()))
    .collect();
  all.sort_by_cached_key(|family| family.to_lowercase());
  let mut out: Vec<(String, String)> = catalog
    .bundled
    .iter()
    .map(|family| (format!("{family} (Bundled)"), format!("{PINNED}{family}")))
    .collect();
  out.extend(
    all
      .iter()
      .map(|family| ((*family).clone(), (*family).clone())),
  );
  if !seen.contains(&current.to_lowercase()) {
    out.push((format!("{current} (Custom)"), current.to_string()));
  }
  out
}

/// The files of the media library that `element` can show. The Template editor offers none, as in React.
fn files_for<'a>(state: &'a ControlState, element: &LayoutElement) -> Vec<&'a MediaItem> {
  let kind = match element.element_type {
    LayoutElementType::Image => MediaKind::Image,
    LayoutElementType::Media => MediaKind::Video,
    _ => return Vec::new(),
  };
  let is_slide = state.edit_mode_target == EditModeTarget::Slide;
  let items = state.media_items.iter();
  items
    .filter(|item| is_slide && item.record.kind == kind)
    .collect()
}

fn update_element(state: &mut ControlState, patch: &ElementPatch) {
  match state.edit_mode_target {
    EditModeTarget::Slide => state.slide_update_element(patch),
    EditModeTarget::Template => state.template_update_element(patch),
  }
}

fn update_style(state: &mut ControlState, patch: &StylePatch) {
  match state.edit_mode_target {
    EditModeTarget::Slide => state.slide_update_style(patch),
    EditModeTarget::Template => state.template_update_style(patch),
  }
}

/// One number, select or switch of the inspector (`key` as in `EditBridge.value-edited`).
fn apply_value(state: &mut ControlState, key: &str, value: i32) {
  let number = f64::from(value);
  // The transition belongs to the template: it needs no selected layer.
  if state.edit_mode_target == EditModeTarget::Template {
    match key {
      "transition-type" => {
        let kind = if value == 1 {
          TransitionKind::None
        } else {
          TransitionKind::Fade
        };
        state.template_edit_transition(Some(kind), None);
      }
      "transition-ms" => state.template_edit_transition(None, Some(number)),
      _ => {}
    }
  }
  let Some(element) = selected_element(state) else {
    return;
  };
  let patch = ElementPatch::default();
  match key {
    "x" => update_element(
      state,
      &ElementPatch {
        x: Some(number / 100.0),
        ..patch
      },
    ),
    "y" => update_element(
      state,
      &ElementPatch {
        y: Some(number / 100.0),
        ..patch
      },
    ),
    "w" => update_element(
      state,
      &ElementPatch {
        w: Some(number / 100.0),
        ..patch
      },
    ),
    "h" => update_element(
      state,
      &ElementPatch {
        h: Some(number / 100.0),
        ..patch
      },
    ),
    // React: `rotation: val || undefined`.
    "rotation" => update_element(
      state,
      &ElementPatch {
        rotation: Some((value != 0).then_some(number)),
        ..patch
      },
    ),
    "opacity" => update_element(
      state,
      &ElementPatch {
        opacity: Some(number / 100.0),
        ..patch
      },
    ),
    "radius" => update_element(
      state,
      &ElementPatch {
        radius: Some(number),
        ..patch
      },
    ),
    // Row 0 is "Select from Media Bin…".
    "source" => {
      let files = files_for(state, &element);
      let src = match usize::try_from(value) {
        Ok(0) => Some(None),
        Ok(row) => files.get(row - 1).map(|file| Some(file.media_url.clone())),
        Err(_) => None,
      };
      if src.is_some() {
        update_element(state, &ElementPatch { src, ..patch });
      }
    }
    "background" => update_element(
      state,
      &ElementPatch {
        is_background: Some(value != 0),
        ..patch
      },
    ),
    "font-size" => update_style(
      state,
      &StylePatch {
        font_size: Some(number),
        ..StylePatch::default()
      },
    ),
    "line-height" => update_style(
      state,
      &StylePatch {
        line_height: Some(number / 100.0),
        ..StylePatch::default()
      },
    ),
    "min-size" => update_style(
      state,
      &StylePatch {
        min_size: Some(number),
        ..StylePatch::default()
      },
    ),
    "weight" => {
      let weight = usize::try_from(value)
        .ok()
        .and_then(|at| WEIGHTS.get(at).copied());
      if weight.is_some() {
        update_style(
          state,
          &StylePatch {
            font_weight: weight,
            ..StylePatch::default()
          },
        );
      }
    }
    "font" => {
      let current = primary_font_name(element.style.font_family.as_deref());
      let choices = font_choices(state, &current);
      let picked = usize::try_from(value).ok().and_then(|at| choices.get(at));
      if let Some((_, family)) = picked {
        update_style(
          state,
          &StylePatch {
            font_family: Some(css_font_family(family)),
            ..StylePatch::default()
          },
        );
      }
    }
    "align" => {
      let align = match value {
        0 => TextAlign::Left,
        2 => TextAlign::Right,
        _ => TextAlign::Center,
      };
      update_style(
        state,
        &StylePatch {
          align: Some(align),
          ..StylePatch::default()
        },
      );
    }
    "auto-shrink" => {
      // React sets `minSize` to the old one, or the library minimum, together with the switch.
      let min = element
        .style
        .min_size
        .unwrap_or_else(|| f64::from(state.settings.library.auto_shrink_min_pt));
      update_style(
        state,
        &StylePatch {
          auto_shrink: Some(value != 0),
          min_size: Some(min),
          ..StylePatch::default()
        },
      );
    }
    "uppercase" => update_style(
      state,
      &StylePatch {
        uppercase: Some(value != 0),
        ..StylePatch::default()
      },
    ),
    _ => {}
  }
}

/// One text field of the inspector (`key` as in `EditBridge.text-edited`). Shapes and media keep their colours
/// on the layer itself, text layers in their style.
fn apply_text(state: &mut ControlState, key: &str, text: &str) {
  let Some(element) = selected_element(state) else {
    return;
  };
  let boxed = matches!(
    element.element_type,
    LayoutElementType::Shape | LayoutElementType::Image | LayoutElementType::Media
  );
  let optional = (!text.is_empty()).then(|| text.to_string());
  match key {
    "text"
      if state.edit_mode_target == EditModeTarget::Slide
        && element.element_type == LayoutElementType::Content =>
    {
      state.slide_change_text(text);
    }
    "text" => update_element(
      state,
      &ElementPatch {
        text: Some(text.to_string()),
        ..ElementPatch::default()
      },
    ),
    "src" => {
      let src = js_trim(text);
      let src = (!src.is_empty()).then(|| src.to_string());
      update_element(
        state,
        &ElementPatch {
          src: Some(src),
          ..ElementPatch::default()
        },
      );
    }
    "color" if boxed => update_element(
      state,
      &ElementPatch {
        fill: Some(text.to_string()),
        ..ElementPatch::default()
      },
    ),
    "color" => update_style(
      state,
      &StylePatch {
        color: Some(text.to_string()),
        ..StylePatch::default()
      },
    ),
    "stroke" if boxed => update_element(
      state,
      &ElementPatch {
        stroke: Some(optional),
        ..ElementPatch::default()
      },
    ),
    "stroke" => update_style(
      state,
      &StylePatch {
        stroke: Some(optional),
        ..StylePatch::default()
      },
    ),
    "shadow" if boxed => update_element(
      state,
      &ElementPatch {
        shadow: Some(optional),
        ..ElementPatch::default()
      },
    ),
    "shadow" => update_style(
      state,
      &StylePatch {
        shadow: Some(optional),
        ..StylePatch::default()
      },
    ),
    _ => {}
  }
}

/// Connect the inspector's callbacks.
pub(super) fn wire(window: &ControlWindow, studio: &Rc<Studio>) {
  let bridge = window.global::<EditBridge>();
  let st = Rc::clone(studio);
  bridge.on_value_edited(move |key, value| {
    st.dispatch(move |state, _| apply_value(state, &key, value));
  });
  let st = Rc::clone(studio);
  bridge.on_text_edited(move |key, text| {
    st.dispatch(move |state, _| apply_text(state, &key, &text));
  });
  let st = Rc::clone(studio);
  bridge.on_align_clicked(move |action| {
    let action = match action.as_str() {
      "left" => AlignAction::Left,
      "centerH" => AlignAction::CenterH,
      "right" => AlignAction::Right,
      "top" => AlignAction::Top,
      "centerV" => AlignAction::CenterV,
      "bottom" => AlignAction::Bottom,
      _ => return,
    };
    st.dispatch(move |state, _| match state.edit_mode_target {
      EditModeTarget::Slide => state.slide_align_element(action),
      EditModeTarget::Template => state.template_align_element(action),
    });
  });
  let st = Rc::clone(studio);
  bridge.on_unlock_clicked(move || {
    st.dispatch(|state, _| {
      let locked = Some(false);
      update_element(
        state,
        &ElementPatch {
          locked,
          ..ElementPatch::default()
        },
      );
    });
  });
  let st = Rc::clone(studio);
  bridge.on_save_clicked(move || {
    st.dispatch(|state, be| match state.edit_mode_target {
      EditModeTarget::Slide => state.slide_save_override(be),
      EditModeTarget::Template => {
        let _ = state.template_save(be);
      }
    });
  });
  let st = Rc::clone(studio);
  bridge.on_apply_live_clicked(move || {
    st.dispatch(|state, be| state.template_apply_live(be));
  });
}

/// The section with the file of an image or video layer.
fn show_source(bridge: &EditBridge<'_>, state: &ControlState, element: &LayoutElement) {
  bridge.set_source_title(
    match element.element_type {
      LayoutElementType::Image => "IMAGE SOURCE",
      LayoutElementType::Media => "VIDEO / MEDIA SOURCE",
      _ => "",
    }
    .into(),
  );
  let files = files_for(state, element);
  let chosen = files
    .iter()
    .position(|file| element.src.as_ref() == Some(&file.media_url));
  let mut names: Vec<SharedString> = files
    .iter()
    .map(|file| file.record.name.as_str().into())
    .collect();
  if !names.is_empty() {
    names.insert(0, "Select from Media Bin…".into());
  }
  if let Some(model) = sync_rows(&bridge.get_source_options(), names) {
    bridge.set_source_options(model);
  }
  let row = chosen.map_or(0, |at| at + 1);
  bridge.set_source_index(i32::try_from(row).unwrap_or(0));
  bridge.set_source_url(element.src.clone().unwrap_or_default().into());
  bridge.set_is_background(element.is_background == Some(true));
}

/// `Math.round` for the inspector's whole numbers (clamped first, the cast cannot overflow).
fn rounded(value: f64) -> i32 {
  value.round().clamp(-1.0e6, 1.0e6) as i32
}

/// Copy the selected layer and the footer to the inspector's properties.
pub(super) fn refresh(window: &ControlWindow, state: &ControlState) {
  let bridge = window.global::<EditBridge>();
  bridge.set_bound(true);
  let slide = state.edit_mode_target == EditModeTarget::Slide;
  let dirty = if slide {
    state.slide_draft.is_dirty
  } else {
    state.template_draft.is_dirty
  };
  let name = if slide {
    "Save Slide Override"
  } else {
    "Save Template"
  };
  bridge.set_save_label(
    if dirty {
      format!("{name} *")
    } else {
      name.to_string()
    }
    .into(),
  );
  bridge.set_save_disabled(slide && state.library_lock.read_only);
  bridge.set_banner_text(
    if slide || state.output.output_state.template.id == state.template_draft.template.id {
      ""
    } else {
      "Draft \u{2014} click Save Template to persist"
    }
    .into(),
  );
  bridge.set_edit_target(i32::from(!slide));
  bridge.set_read_only(state.library_lock.read_only);
  bridge.set_safe_area_pct(rounded(state.settings.machine.safe_area_pct));
  let transition = &state.template_draft.template.transition;
  bridge.set_transition_type(i32::from(
    transition.transition_type == TransitionKind::None,
  ));
  bridge.set_transition_ms(rounded(transition.duration_ms));
  let transitions = vec![SharedString::from("Fade"), SharedString::from("Cut (None)")];
  if let Some(model) = sync_rows(&bridge.get_transition_options(), transitions) {
    bridge.set_transition_options(model);
  }

  let Some(element) = selected_element(state) else {
    bridge.set_has_element(false);
    bridge.set_kind_label("".into());
    return;
  };
  bridge.set_has_element(true);
  bridge.set_layer_locked(element.locked == Some(true));
  show_source(&bridge, state, &element);
  let kind = element.element_type;
  let text_like = matches!(
    kind,
    LayoutElementType::Content
      | LayoutElementType::Text
      | LayoutElementType::Copyright
      | LayoutElementType::Timer
  );
  let boxed = matches!(
    kind,
    LayoutElementType::Shape | LayoutElementType::Image | LayoutElementType::Media
  );
  bridge.set_kind_label(
    match kind {
      LayoutElementType::Content => "Lyric Content",
      LayoutElementType::Text => "Text Box",
      LayoutElementType::Shape => "Shape",
      LayoutElementType::Copyright => "Copyright",
      LayoutElementType::Timer => "Timer",
      LayoutElementType::Image => "Image",
      LayoutElementType::Media => "Media",
    }
    .into(),
  );
  bridge.set_pos_x_pct(rounded(element.x * 100.0));
  bridge.set_pos_y_pct(rounded(element.y * 100.0));
  bridge.set_pos_w_pct(rounded(element.w * 100.0));
  bridge.set_pos_h_pct(rounded(element.h * 100.0));
  bridge.set_rotation_deg(rounded(element.rotation.unwrap_or(0.0)));
  bridge.set_opacity_pct(rounded(element.opacity.unwrap_or(1.0) * 100.0));
  bridge.set_typography_visible(text_like);
  bridge.set_radius_visible(boxed);
  bridge.set_radius_px(rounded(element.radius.unwrap_or(0.0)));

  let style = &element.style;
  bridge.set_font_size_pt(rounded(style.font_size.unwrap_or(64.0)));
  bridge.set_line_height_pct(rounded(style.line_height.unwrap_or(1.25) * 100.0));
  bridge.set_auto_shrink(style.auto_shrink.unwrap_or(false));
  let min_size = style
    .min_size
    .unwrap_or_else(|| f64::from(state.settings.library.auto_shrink_min_pt));
  bridge.set_min_size_pt(rounded(min_size));
  bridge.set_uppercase(style.uppercase.unwrap_or(false));
  bridge.set_text_align(match style.align {
    Some(TextAlign::Left) => 0,
    Some(TextAlign::Right) => 2,
    _ => 1,
  });
  let weight = match &style.font_weight {
    Some(FontWeight::Number(number)) => number.as_u64(),
    Some(FontWeight::Text(_)) => None,
    None => Some(600),
  };
  let weight_at = weight.and_then(|w| WEIGHTS.iter().position(|known| u64::from(*known) == w));
  bridge.set_weight_idx(
    weight_at
      .and_then(|at| i32::try_from(at).ok())
      .unwrap_or(-1),
  );

  let current = primary_font_name(style.font_family.as_deref());
  let choices = font_choices(state, &current);
  let labels: Vec<SharedString> = choices
    .iter()
    .map(|(label, _)| label.as_str().into())
    .collect();
  if let Some(model) = sync_rows(&bridge.get_font_options(), labels) {
    bridge.set_font_options(model);
  }
  let at = choices
    .iter()
    .position(|(_, value)| value.to_lowercase() == current.to_lowercase());
  bridge.set_font_idx(at.and_then(|at| i32::try_from(at).ok()).unwrap_or(-1));

  // The slide text of a content layer has its own section.
  let slide_content = slide && kind == LayoutElementType::Content;
  bridge.set_slide_lines_visible(slide_content);
  if slide_content {
    bridge.set_slide_lines_draft(state.slide_draft.snapshot.lines.join("\n").into());
  }
  let has_text = matches!(kind, LayoutElementType::Text | LayoutElementType::Copyright);
  bridge.set_text_field_visible(has_text);
  bridge.set_element_text_draft(element.text.clone().unwrap_or_default().into());
  if boxed {
    bridge.set_color_visible(kind == LayoutElementType::Shape);
    bridge.set_color_label("Fill Color".into());
    bridge.set_stroke_label("Border Stroke".into());
    bridge.set_stroke_placeholder("#FFFFFF or rgba(...)".into());
    bridge.set_shadow_label("Box Shadow".into());
    bridge.set_shadow_placeholder("0 12px 32px rgba(0, 0, 0, 0.45)".into());
    bridge.set_text_color_draft(
      element
        .fill
        .clone()
        .unwrap_or_else(|| "rgba(13, 11, 8, 0.78)".to_string())
        .into(),
    );
    bridge.set_text_stroke_draft(element.stroke.clone().unwrap_or_default().into());
    bridge.set_text_shadow_draft(element.shadow.clone().unwrap_or_default().into());
  } else {
    bridge.set_color_visible(true);
    bridge.set_color_label("Text Color".into());
    bridge.set_stroke_label("Text Stroke".into());
    bridge.set_stroke_placeholder("2px #000000".into());
    bridge.set_shadow_label("Text Shadow".into());
    bridge.set_shadow_placeholder("0 4px 20px rgba(0, 0, 0, 0.75)".into());
    bridge.set_text_color_draft(
      style
        .color
        .clone()
        .unwrap_or_else(|| "#FFFFFF".to_string())
        .into(),
    );
    bridge.set_text_stroke_draft(style.stroke.clone().unwrap_or_default().into());
    bridge.set_text_shadow_draft(style.shadow.clone().unwrap_or_default().into());
  }
}
