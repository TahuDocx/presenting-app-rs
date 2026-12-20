//! presenting_core::slide_elements -- Per-slide layout element resolution, editing and slide CRUD.
//! Layer: core  Rank: 1  (uses content, types, geometry; pure, immutable helpers)
//! Invariant: helpers never mutate their inputs; fractional coordinates stay inside [0, 1].

use std::collections::BTreeSet;

use crate::content::{Presentation, Section, Slide};
use crate::geometry::{clamp, round4};
use crate::types::{FontWeight, LayoutElement, LayoutElementType, Template, TextAlign, TextStyle};

/// True when the slide has a non-empty `elements` list (`hasSlideElementOverride`).
#[must_use]
pub fn has_slide_element_override(slide: Option<&Slide>) -> bool {
  slide.is_some_and(|s| s.elements.as_ref().is_some_and(|e| !e.is_empty()))
}

/// Editable elements of a slide: a clone of its own `elements` when it has an override, otherwise a
/// clone of `template.elements` (`resolveSlideElements`).
#[must_use]
pub fn resolve_slide_elements(slide: Option<&Slide>, template: &Template) -> Vec<LayoutElement> {
  match slide.and_then(|s| s.elements.as_ref()) {
    Some(elements) if has_slide_element_override(slide) => elements.clone(),
    _ => template.elements.clone(),
  }
}

/// Options of `create_slide_element` (`CreateSlideElementOptions` in React).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CreateSlideElementOptions {
  /// Media source for image and media elements; an empty string counts as missing.
  pub src: Option<String>,
  /// Text for text and copyright elements (an empty string is kept).
  pub text: Option<String>,
  /// Create a full-stage background element (image and media only).
  pub is_background: bool,
}

/// Result of `duplicate_slide_element` (`DuplicateElementResult` in React).
#[derive(Debug, Clone, PartialEq)]
pub struct DuplicateElementResult {
  /// All elements including the copy (last), or a plain clone when the id was not found.
  pub elements: Vec<LayoutElement>,
  /// Id of the copy, `None` when the id was not found.
  pub duplicated_id: Option<String>,
}

/// `<prefix>-1`, `<prefix>-2`, ... : the first one not in `existing_ids` (`allocateUniqueId`).
fn allocate_unique_id(prefix: &str, existing_ids: &BTreeSet<String>) -> String {
  let mut suffix: u32 = 1;
  while existing_ids.contains(&format!("{prefix}-{suffix}")) {
    suffix += 1;
  }
  format!("{prefix}-{suffix}")
}

/// TS name of an element type: content, text, copyright, image, shape, media, timer.
fn type_name(element_type: LayoutElementType) -> &'static str {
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

/// Element with every optional field `None`; `rect` is `[x, y, w, h]`.
fn blank_element(
  id: String,
  element_type: LayoutElementType,
  rect: [f64; 4],
  z: f64,
  style: TextStyle,
) -> LayoutElement {
  LayoutElement {
    id,
    element_type,
    x: rect[0],
    y: rect[1],
    w: rect[2],
    h: rect[3],
    z,
    rotation: None,
    opacity: None,
    fill: None,
    stroke: None,
    shadow: None,
    radius: None,
    src: None,
    is_background: None,
    locked: None,
    hidden: None,
    style,
    text: None,
  }
}

/// New element with id `el-<type>-N` (first free N) and the defaults of React `createSlideElement`:
/// `z` = highest existing `z` (0 when none or all lower) + 1, except background image/media
/// (z 0, x 0, y 0, w 1, h 1, radius 0, `is_background` Some(true)). `src` is set only when not
/// empty. Every value is the one in the JSON of `element_create_defaults_for_each_type` below.
#[must_use]
pub fn create_slide_element(
  element_type: LayoutElementType,
  existing: &[LayoutElement],
  options: &CreateSlideElementOptions,
) -> LayoutElement {
  let existing_ids: BTreeSet<String> = existing.iter().map(|el| el.id.clone()).collect();
  let id = allocate_unique_id(&format!("el-{}", type_name(element_type)), &existing_ids);
  let max_z = existing.iter().fold(0.0_f64, |acc, el| acc.max(el.z));
  let z = max_z + 1.0;
  let background = options.is_background;
  let src = options.src.clone().filter(|s| !s.is_empty());
  let style = |font_family: &str, font_size: i32, font_weight: i32| TextStyle {
    font_family: Some(font_family.to_string()),
    font_size: Some(f64::from(font_size)),
    font_weight: Some(FontWeight::Number(serde_json::Number::from(font_weight))),
    ..TextStyle::default()
  };
  match element_type {
    LayoutElementType::Text => {
      let mut el = blank_element(
        id,
        element_type,
        [0.15, 0.1, 0.7, 0.14],
        z,
        TextStyle {
          color: Some("#FFFFFF".to_string()),
          align: Some(TextAlign::Center),
          line_height: Some(1.2),
          auto_shrink: Some(true),
          min_size: Some(16.0),
          ..style("Inter, sans-serif", 48, 700)
        },
      );
      el.text = Some(
        options
          .text
          .clone()
          .unwrap_or_else(|| "Heading Text".to_string()),
      );
      el
    }
    LayoutElementType::Shape => {
      let mut el = blank_element(
        id,
        element_type,
        [0.1, 0.2, 0.8, 0.56],
        z,
        TextStyle::default(),
      );
      el.fill = Some("rgba(13, 11, 8, 0.68)".to_string());
      el.stroke = Some("rgba(255, 255, 255, 0.18)".to_string());
      el.shadow = Some("0 12px 32px rgba(0, 0, 0, 0.45)".to_string());
      el.radius = Some(16.0);
      el
    }
    LayoutElementType::Image | LayoutElementType::Media => {
      let rect = match (element_type, background) {
        (_, true) => [0.0, 0.0, 1.0, 1.0],
        (LayoutElementType::Image, false) => [0.2, 0.18, 0.6, 0.54],
        _ => [0.18, 0.18, 0.64, 0.56],
      };
      let mut el = blank_element(
        id,
        element_type,
        rect,
        if background { 0.0 } else { z },
        TextStyle::default(),
      );
      el.radius = Some(if background { 0.0 } else { 10.0 });
      el.src = src;
      el.is_background = if background { Some(true) } else { None };
      el
    }
    LayoutElementType::Copyright => {
      let mut el = blank_element(
        id,
        element_type,
        [0.06, 0.88, 0.88, 0.08],
        z,
        TextStyle {
          color: Some("rgba(255, 255, 255, 0.72)".to_string()),
          align: Some(TextAlign::Left),
          line_height: Some(1.2),
          auto_shrink: Some(true),
          min_size: Some(12.0),
          ..style("Inter, sans-serif", 22, 500)
        },
      );
      el.text = Some(
        options
          .text
          .clone()
          .unwrap_or_else(|| "CCLI Song #22025 \u{b7} Public Domain".to_string()),
      );
      el
    }
    LayoutElementType::Timer => blank_element(
      id,
      element_type,
      [0.72, 0.06, 0.22, 0.1],
      z,
      TextStyle {
        color: Some("#F2BB2D".to_string()),
        align: Some(TextAlign::Right),
        line_height: Some(1.1),
        ..style("JetBrains Mono, monospace", 44, 700)
      },
    ),
    LayoutElementType::Content => blank_element(
      id,
      element_type,
      [0.08, 0.14, 0.84, 0.72],
      z,
      TextStyle {
        color: Some("#FFFFFF".to_string()),
        align: Some(TextAlign::Center),
        line_height: Some(1.25),
        shadow: Some("0 4px 20px rgba(0, 0, 0, 0.75)".to_string()),
        auto_shrink: Some(true),
        min_size: Some(16.0),
        ..style("Inter, sans-serif", 64, 600)
      },
    ),
  }
}

/// Copy of `element_id` appended last: id `<id>-copy-N` (first free N), `x` and `y` + 0.02 then clamped
/// to `0..max(0, 1 - w|h)` and `round4`, `z` = highest `z` + 1 (0 when none), `locked` = `Some(false)`.
/// Unknown id: plain clone and `duplicated_id: None`.
#[must_use]
pub fn duplicate_slide_element(
  elements: &[LayoutElement],
  element_id: &str,
) -> DuplicateElementResult {
  let Some(source) = elements.iter().find(|el| el.id == element_id) else {
    return DuplicateElementResult {
      elements: elements.to_vec(),
      duplicated_id: None,
    };
  };
  let existing_ids: BTreeSet<String> = elements.iter().map(|el| el.id.clone()).collect();
  let new_id = allocate_unique_id(&format!("{}-copy", source.id), &existing_ids);
  let max_z = elements.iter().fold(0.0_f64, |acc, el| acc.max(el.z));
  let mut copy = source.clone();
  copy.id = new_id.clone();
  copy.x = round4(clamp(source.x + 0.02, 0.0, (1.0 - source.w).max(0.0)));
  copy.y = round4(clamp(source.y + 0.02, 0.0, (1.0 - source.h).max(0.0)));
  copy.z = max_z + 1.0;
  copy.locked = Some(false);
  let mut out = elements.to_vec();
  out.push(copy);
  DuplicateElementResult {
    elements: out,
    duplicated_id: Some(new_id),
  }
}

/// Clones with `locked` flipped on the matching element (a missing flag counts as false).
#[must_use]
pub fn toggle_element_lock(elements: &[LayoutElement], element_id: &str) -> Vec<LayoutElement> {
  elements
    .iter()
    .map(|el| {
      let mut cloned = el.clone();
      if cloned.id == element_id {
        cloned.locked = Some(!cloned.locked.unwrap_or(false));
      }
      cloned
    })
    .collect()
}

/// Clones with `hidden` flipped on the matching element (a missing flag counts as false).
#[must_use]
pub fn toggle_element_visibility(
  elements: &[LayoutElement],
  element_id: &str,
) -> Vec<LayoutElement> {
  elements
    .iter()
    .map(|el| {
      let mut cloned = el.clone();
      if cloned.id == element_id {
        cloned.hidden = Some(!cloned.hidden.unwrap_or(false));
      }
      cloned
    })
    .collect()
}

/// How a patch changes a slide's `elements`.
#[derive(Debug, Clone, Default, PartialEq)]
pub enum ElementsPatch {
  /// Leave `elements` as they are (field missing in React).
  #[default]
  Keep,
  /// Remove the override so the slide uses the template again (`elements: null` in React).
  Reset,
  /// Replace the override with these elements.
  Set(Vec<LayoutElement>),
}

/// Change to apply to one slide (`SlideOverridePatch` in React).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SlideOverridePatch {
  /// Element override change.
  pub elements: ElementsPatch,
  /// New lines; `None` keeps the current lines (`Some(vec![])` sets no lines).
  pub lines: Option<Vec<String>>,
}

/// Result of `add_slide_to_presentation` (`AddSlideResult` in React).
#[derive(Debug, Clone, PartialEq)]
pub struct AddSlideResult {
  /// Presentation with the new slide.
  pub presentation: Presentation,
  /// Id of the new slide.
  pub new_slide_id: String,
}

/// Result of `duplicate_slide_in_presentation` (`DuplicateSlideResult` in React).
#[derive(Debug, Clone, PartialEq)]
pub struct DuplicateSlideResult {
  /// Presentation with the copy.
  pub presentation: Presentation,
  /// Id of the copy, `None` when the slide was not found.
  pub duplicated_slide_id: Option<String>,
}

/// Result of `delete_slide_from_presentation` (`DeleteSlideResult` in React).
#[derive(Debug, Clone, PartialEq)]
pub struct DeleteSlideResult {
  /// Presentation without the slide.
  pub presentation: Presentation,
  /// Slide to select next, `None` when the presentation has no slides.
  pub next_slide_id: Option<String>,
}

/// Clone of the presentation where the slide `slide_id` got the patch (`lines` first, then `elements`).
#[must_use]
pub fn apply_slide_override_to_presentation(
  presentation: &Presentation,
  slide_id: &str,
  patch: &SlideOverridePatch,
) -> Presentation {
  let sections = presentation
    .sections
    .iter()
    .map(|section| Section {
      slides: section
        .slides
        .iter()
        .map(|slide| {
          let mut next = slide.clone();
          if slide.id == slide_id {
            if let Some(lines) = &patch.lines {
              next.lines = lines.clone();
            }
            match &patch.elements {
              ElementsPatch::Keep => {}
              ElementsPatch::Reset => next.elements = None,
              ElementsPatch::Set(elements) => next.elements = Some(elements.clone()),
            }
          }
          next
        })
        .collect(),
      ..section.clone()
    })
    .collect();
  Presentation {
    sections,
    ..presentation.clone()
  }
}

/// Insert a blank slide (`lines` = `["Slide <total + 1>"]`, id `slide-N` with the first free N among all
/// slide ids) right after `after_slide_id`; an empty, missing or unknown id appends to the last section.
/// No sections: create `sec-1` / label `Slide 1` / type `intro` holding the new slide.
#[must_use]
pub fn add_slide_to_presentation(
  presentation: &Presentation,
  after_slide_id: Option<&str>,
) -> AddSlideResult {
  let existing_ids: BTreeSet<String> = presentation
    .sections
    .iter()
    .flat_map(|section| section.slides.iter().map(|slide| slide.id.clone()))
    .collect();
  let new_slide_id = allocate_unique_id("slide", &existing_ids);
  let total_slides: usize = presentation.sections.iter().map(|s| s.slides.len()).sum();
  let new_slide = Slide {
    id: new_slide_id.clone(),
    lines: vec![format!("Slide {}", total_slides + 1)],
    ..Slide::default()
  };
  let mut out = presentation.clone();
  if out.sections.is_empty() {
    out.sections.push(Section {
      id: "sec-1".to_string(),
      label: "Slide 1".to_string(),
      section_type: "intro".to_string(),
      slides: vec![new_slide],
    });
    return AddSlideResult {
      presentation: out,
      new_slide_id,
    };
  }
  let position = after_slide_id
    .filter(|id| !id.is_empty())
    .and_then(|after| {
      out.sections.iter().enumerate().find_map(|(si, section)| {
        section
          .slides
          .iter()
          .position(|slide| slide.id == after)
          .map(|idx| (si, idx))
      })
    });
  match position {
    Some((si, idx)) => {
      if let Some(section) = out.sections.get_mut(si) {
        section.slides.insert(idx + 1, new_slide);
      }
    }
    None => {
      if let Some(last) = out.sections.last_mut() {
        last.slides.push(new_slide);
      }
    }
  }
  AddSlideResult {
    presentation: out,
    new_slide_id,
  }
}

/// Copy slide `slide_id` right after itself with id `<slide_id>-copy-N` (first free N among all slide
/// ids); unknown id: unchanged clone and `None`. Only the first matching slide is copied.
#[must_use]
pub fn duplicate_slide_in_presentation(
  presentation: &Presentation,
  slide_id: &str,
) -> DuplicateSlideResult {
  let existing_ids: BTreeSet<String> = presentation
    .sections
    .iter()
    .flat_map(|section| section.slides.iter().map(|slide| slide.id.clone()))
    .collect();
  let mut out = presentation.clone();
  let mut duplicated_slide_id = None;
  for section in &mut out.sections {
    if duplicated_slide_id.is_some() {
      break;
    }
    let Some(idx) = section.slides.iter().position(|slide| slide.id == slide_id) else {
      continue;
    };
    if let Some(mut copy) = section.slides.get(idx).cloned() {
      let new_id = allocate_unique_id(&format!("{slide_id}-copy"), &existing_ids);
      copy.id = new_id.clone();
      section.slides.insert(idx + 1, copy);
      duplicated_slide_id = Some(new_id);
    }
  }
  DuplicateSlideResult {
    presentation: out,
    duplicated_slide_id,
  }
}

/// Remove the slide and every section left without slides. With at most 1 slide, or an unknown id,
/// nothing changes (even empty sections stay) and `next_slide_id` is the first slide (`None` if none).
/// Otherwise `next_slide_id` is the remaining slide at `min(deleted flat index, remaining - 1)`.
#[must_use]
pub fn delete_slide_from_presentation(
  presentation: &Presentation,
  slide_id: &str,
) -> DeleteSlideResult {
  let flat_ids: Vec<String> = presentation
    .sections
    .iter()
    .flat_map(|section| section.slides.iter().map(|slide| slide.id.clone()))
    .collect();
  let unchanged = DeleteSlideResult {
    presentation: presentation.clone(),
    next_slide_id: flat_ids.first().cloned(),
  };
  let Some(deleted_idx) = flat_ids.iter().position(|id| id.as_str() == slide_id) else {
    return unchanged;
  };
  if flat_ids.len() <= 1 {
    return unchanged;
  }
  let remaining: Vec<&String> = flat_ids
    .iter()
    .filter(|id| id.as_str() != slide_id)
    .collect();
  let next_index = deleted_idx.min(remaining.len().saturating_sub(1));
  let next_slide_id = remaining.get(next_index).map(|id| id.to_string());
  let sections = presentation
    .sections
    .iter()
    .map(|section| Section {
      slides: section
        .slides
        .iter()
        .filter(|slide| slide.id.as_str() != slide_id)
        .cloned()
        .collect(),
      ..section.clone()
    })
    .filter(|section| !section.slides.is_empty())
    .collect();
  DeleteSlideResult {
    presentation: Presentation {
      sections,
      ..presentation.clone()
    },
    next_slide_id,
  }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
  use super::*;
  use crate::content::Presentation;
  use crate::types::default_template;
  use serde_json::json;

  fn presentation() -> Presentation {
    serde_json::from_value(json!({
      "schemaVersion": 1, "slug": "sunday-sermon", "title": "Sunday Sermon",
      "tags": ["Sermon"], "collections": ["Teaching"],
      "createdAt": "2026-12-14T00:00:00.000Z", "updatedAt": "2026-12-14T00:00:00.000Z",
      "sections": [{ "id": "sec-1", "label": "Intro", "type": "intro", "slides": [
        { "id": "slide-1", "lines": ["Welcome Home", "Grace & Peace"] },
        { "id": "slide-2", "lines": ["Point 1"], "elements": [
          { "id": "custom-box", "type": "shape", "x": 0.1, "y": 0.2, "w": 0.8, "h": 0.6, "z": 1,
            "fill": "rgba(13, 11, 8, 0.72)", "radius": 16, "style": {} } ] } ] }]
    }))
    .unwrap()
  }

  fn slide(value: serde_json::Value) -> Slide {
    serde_json::from_value(value).unwrap()
  }

  #[test]
  fn resolve_template_elements_when_slide_has_no_override() {
    let plain = slide(json!({"id": "slide-1", "lines": ["Hello"]}));
    let template = default_template();
    assert!(!has_slide_element_override(Some(&plain)));
    assert!(!has_slide_element_override(None));

    let mut resolved = resolve_slide_elements(Some(&plain), &template);
    assert_eq!(resolved.len(), template.elements.len());
    assert_eq!(resolved[0].id, template.elements[0].id);

    resolved[0].x = 0.42;
    resolved[0].style.font_size = Some(99.0);
    assert_eq!(template.elements[0].x, 0.08);
    assert_eq!(template.elements[0].style.font_size, Some(64.0));

    assert_eq!(resolve_slide_elements(None, &template), template.elements);
  }

  #[test]
  fn resolve_per_slide_override_when_present() {
    let deck = presentation();
    let overridden = &deck.sections[0].slides[1];
    assert!(has_slide_element_override(Some(overridden)));

    let resolved = resolve_slide_elements(Some(overridden), &default_template());
    assert_eq!(resolved.len(), 1);
    assert_eq!(resolved[0].id, "custom-box");
    assert_eq!(resolved, overridden.elements.clone().unwrap());
  }

  #[test]
  fn resolve_empty_override_list_counts_as_no_override() {
    let empty = slide(json!({"id": "s", "lines": [], "elements": []}));
    let template = default_template();
    assert!(!has_slide_element_override(Some(&empty)));
    assert_eq!(
      resolve_slide_elements(Some(&empty), &template),
      template.elements
    );
  }

  fn parse(json: &str) -> LayoutElement {
    serde_json::from_str(json).unwrap()
  }

  fn create(element_type: LayoutElementType) -> LayoutElement {
    create_slide_element(element_type, &[], &Default::default())
  }

  #[test]
  fn element_create_defaults_for_each_type() {
    assert_eq!(
      create(LayoutElementType::Content),
      parse(
        r##"{"id":"el-content-1","type":"content","x":0.08,"y":0.14,"w":0.84,"h":0.72,"z":1,"style":{"fontFamily":"Inter, sans-serif","fontSize":64,"fontWeight":600,"color":"#FFFFFF","align":"center","lineHeight":1.25,"shadow":"0 4px 20px rgba(0, 0, 0, 0.75)","autoShrink":true,"minSize":16}}"##
      )
    );
    assert_eq!(
      create(LayoutElementType::Text),
      parse(
        r##"{"id":"el-text-1","type":"text","x":0.15,"y":0.1,"w":0.7,"h":0.14,"z":1,"text":"Heading Text","style":{"fontFamily":"Inter, sans-serif","fontSize":48,"fontWeight":700,"color":"#FFFFFF","align":"center","lineHeight":1.2,"autoShrink":true,"minSize":16}}"##
      )
    );
    assert_eq!(
      create(LayoutElementType::Shape),
      parse(
        r##"{"id":"el-shape-1","type":"shape","x":0.1,"y":0.2,"w":0.8,"h":0.56,"z":1,"fill":"rgba(13, 11, 8, 0.68)","stroke":"rgba(255, 255, 255, 0.18)","shadow":"0 12px 32px rgba(0, 0, 0, 0.45)","radius":16,"style":{}}"##
      )
    );
    assert_eq!(
      create(LayoutElementType::Image),
      parse(
        r##"{"id":"el-image-1","type":"image","x":0.2,"y":0.18,"w":0.6,"h":0.54,"z":1,"radius":10,"style":{}}"##
      )
    );
    assert_eq!(
      create(LayoutElementType::Media),
      parse(
        r##"{"id":"el-media-1","type":"media","x":0.18,"y":0.18,"w":0.64,"h":0.56,"z":1,"radius":10,"style":{}}"##
      )
    );
    assert_eq!(
      create(LayoutElementType::Timer),
      parse(
        r##"{"id":"el-timer-1","type":"timer","x":0.72,"y":0.06,"w":0.22,"h":0.1,"z":1,"style":{"fontFamily":"JetBrains Mono, monospace","fontSize":44,"fontWeight":700,"color":"#F2BB2D","align":"right","lineHeight":1.1}}"##
      )
    );
    assert_eq!(
      create(LayoutElementType::Copyright),
      parse(
        r##"{"id":"el-copyright-1","type":"copyright","x":0.06,"y":0.88,"w":0.88,"h":0.08,"z":1,"text":"CCLI Song #22025 · Public Domain","style":{"fontFamily":"Inter, sans-serif","fontSize":22,"fontWeight":500,"color":"rgba(255, 255, 255, 0.72)","align":"left","lineHeight":1.2,"autoShrink":true,"minSize":12}}"##
      )
    );
  }

  #[test]
  fn element_create_with_src_background_and_text_options() {
    let with_src = CreateSlideElementOptions {
      src: Some("media:///photo.png".to_string()),
      ..Default::default()
    };
    assert_eq!(
      create_slide_element(LayoutElementType::Image, &[], &with_src),
      parse(
        r##"{"id":"el-image-1","type":"image","x":0.2,"y":0.18,"w":0.6,"h":0.54,"z":1,"src":"media:///photo.png","radius":10,"style":{}}"##
      )
    );

    let bg_with_src = CreateSlideElementOptions {
      src: Some("media:///photo.png".to_string()),
      is_background: true,
      ..Default::default()
    };
    assert_eq!(
      create_slide_element(LayoutElementType::Image, &[], &bg_with_src),
      parse(
        r##"{"id":"el-image-1","type":"image","x":0,"y":0,"w":1,"h":1,"z":0,"src":"media:///photo.png","isBackground":true,"radius":0,"style":{}}"##
      )
    );

    let bg_no_src = CreateSlideElementOptions {
      is_background: true,
      ..Default::default()
    };
    assert_eq!(
      create_slide_element(LayoutElementType::Image, &[], &bg_no_src),
      parse(
        r##"{"id":"el-image-1","type":"image","x":0,"y":0,"w":1,"h":1,"z":0,"isBackground":true,"radius":0,"style":{}}"##
      )
    );

    let bg_media = CreateSlideElementOptions {
      src: Some("media:///clip.mp4".to_string()),
      is_background: true,
      ..Default::default()
    };
    assert_eq!(
      create_slide_element(LayoutElementType::Media, &[], &bg_media),
      parse(
        r##"{"id":"el-media-1","type":"media","x":0,"y":0,"w":1,"h":1,"z":0,"src":"media:///clip.mp4","isBackground":true,"radius":0,"style":{}}"##
      )
    );

    let empty_src = CreateSlideElementOptions {
      src: Some(String::new()),
      ..Default::default()
    };
    assert_eq!(
      create_slide_element(LayoutElementType::Media, &[], &empty_src),
      parse(
        r##"{"id":"el-media-1","type":"media","x":0.18,"y":0.18,"w":0.64,"h":0.56,"z":1,"radius":10,"style":{}}"##
      )
    );

    let text_hi = CreateSlideElementOptions {
      text: Some("Hi".to_string()),
      ..Default::default()
    };
    assert_eq!(
      create_slide_element(LayoutElementType::Text, &[], &text_hi).text,
      Some("Hi".to_string())
    );

    let text_empty = CreateSlideElementOptions {
      text: Some(String::new()),
      ..Default::default()
    };
    assert_eq!(
      create_slide_element(LayoutElementType::Text, &[], &text_empty).text,
      Some(String::new())
    );

    let copyright_x = CreateSlideElementOptions {
      text: Some("X".to_string()),
      ..Default::default()
    };
    assert_eq!(
      create_slide_element(LayoutElementType::Copyright, &[], &copyright_x).text,
      Some("X".to_string())
    );
  }

  #[test]
  fn element_create_unique_ids_and_next_z() {
    let types = [
      LayoutElementType::Content,
      LayoutElementType::Text,
      LayoutElementType::Shape,
      LayoutElementType::Image,
      LayoutElementType::Media,
      LayoutElementType::Timer,
      LayoutElementType::Copyright,
    ];
    let mut list: Vec<LayoutElement> = Vec::new();
    for element_type in types {
      let created = create_slide_element(element_type, &list, &Default::default());
      list.push(created);
    }
    let ids: BTreeSet<String> = list.iter().map(|el| el.id.clone()).collect();
    assert_eq!(ids.len(), 7);
    for el in &list {
      assert!(el.w >= 0.04);
      assert!(el.h >= 0.04);
    }
    let zs: Vec<f64> = list.iter().map(|el| el.z).collect();
    assert_eq!(zs, vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0]);

    let existing = vec![
      parse(
        r##"{"id":"el-text-1","type":"text","x":0.1,"y":0.1,"w":0.2,"h":0.1,"z":5,"style":{}}"##,
      ),
      parse(
        r##"{"id":"el-text-2","type":"text","x":0.1,"y":0.3,"w":0.2,"h":0.1,"z":2,"style":{}}"##,
      ),
    ];
    let new_text = create_slide_element(LayoutElementType::Text, &existing, &Default::default());
    assert_eq!(new_text.id, "el-text-3");
    assert_eq!(new_text.z, 6.0);

    let bg = CreateSlideElementOptions {
      is_background: true,
      ..Default::default()
    };
    let background = create_slide_element(LayoutElementType::Image, &existing, &bg);
    assert_eq!(background.z, 0.0);

    let negative = vec![parse(
      r##"{"id":"el-text-1","type":"text","x":0.1,"y":0.1,"w":0.2,"h":0.1,"z":-3,"style":{}}"##,
    )];
    let shape = create_slide_element(LayoutElementType::Shape, &negative, &Default::default());
    assert_eq!(shape.z, 1.0);
  }

  #[test]
  fn element_duplicate_offsets_clamps_and_unlocks() {
    let base = parse(
      r##"{"id":"el-1","type":"text","x":0.2,"y":0.2,"w":0.5,"h":0.2,"z":1,"locked":true,"text":"Title","style":{"fontSize":48}}"##,
    );
    let result = duplicate_slide_element(std::slice::from_ref(&base), "el-1");
    assert_eq!(result.duplicated_id.as_deref(), Some("el-1-copy-1"));
    assert_eq!(result.elements.len(), 2);
    assert_eq!(result.elements[0], base);
    assert_eq!(
      result.elements[1],
      parse(
        r##"{"id":"el-1-copy-1","type":"text","x":0.22,"y":0.22,"w":0.5,"h":0.2,"z":2,"locked":false,"text":"Title","style":{"fontSize":48}}"##
      )
    );
    assert_eq!(base.locked, Some(true));

    let edge = vec![
      parse(r##"{"id":"a","type":"shape","x":0.95,"y":0.95,"w":0.1,"h":0.1,"z":3,"style":{}}"##),
      parse(r##"{"id":"a-copy-1","type":"shape","x":0,"y":0,"w":0.1,"h":0.1,"z":1,"style":{}}"##),
    ];
    let edge_result = duplicate_slide_element(&edge, "a");
    assert_eq!(edge_result.duplicated_id.as_deref(), Some("a-copy-2"));
    assert_eq!(edge_result.elements.len(), 3);
    assert_eq!(edge_result.elements[0], edge[0]);
    assert_eq!(edge_result.elements[1], edge[1]);
    assert_eq!(
      edge_result.elements[2],
      parse(
        r##"{"id":"a-copy-2","type":"shape","x":0.9,"y":0.9,"w":0.1,"h":0.1,"z":4,"style":{},"locked":false}"##
      )
    );

    let wide = vec![parse(
      r##"{"id":"w","type":"shape","x":0.5,"y":0.5,"w":1.2,"h":1.5,"z":1,"style":{}}"##,
    )];
    let wide_result = duplicate_slide_element(&wide, "w");
    assert_eq!(wide_result.duplicated_id.as_deref(), Some("w-copy-1"));
    let wide_copy = wide_result.elements.last().unwrap();
    assert_eq!(wide_copy.x, 0.0);
    assert_eq!(wide_copy.y, 0.0);
    assert_eq!(wide_copy.z, 2.0);
    assert_eq!(wide_copy.id, "w-copy-1");

    let unknown = duplicate_slide_element(&wide, "missing");
    assert_eq!(unknown.duplicated_id, None);
    assert_eq!(unknown.elements, wide);
  }

  #[test]
  fn element_toggle_lock_and_visibility_flip_one_element() {
    let input = vec![parse(
      r##"{"id":"p","type":"text","x":0.1,"y":0.1,"w":0.2,"h":0.1,"z":1,"style":{}}"##,
    )];
    assert_eq!(input[0].locked, None);
    assert_eq!(input[0].hidden, None);

    let locked = toggle_element_lock(&input, "p");
    assert_eq!(locked[0].locked, Some(true));
    let unlocked = toggle_element_lock(&locked, "p");
    assert_eq!(unlocked[0].locked, Some(false));
    assert_eq!(input[0].locked, None);

    let hidden = toggle_element_visibility(&input, "p");
    assert_eq!(hidden[0].hidden, Some(true));
    let shown = toggle_element_visibility(&hidden, "p");
    assert_eq!(shown[0].hidden, Some(false));
    assert_eq!(input[0].hidden, None);

    assert_eq!(toggle_element_lock(&input, "missing"), input);
    assert_eq!(toggle_element_visibility(&input, "missing"), input);
  }

  fn ids(p: &Presentation) -> Vec<Vec<String>> {
    p.sections
      .iter()
      .map(|s| s.slides.iter().map(|sl| sl.id.clone()).collect())
      .collect()
  }

  fn grid(rows: &[&[&str]]) -> Vec<Vec<String>> {
    rows
      .iter()
      .map(|r| r.iter().map(|s| s.to_string()).collect())
      .collect()
  }

  fn two_sections() -> Presentation {
    let mut deck = presentation();
    let body = json!({ "id": "sec-2", "label": "Body", "type": "verse",
      "slides": [{ "id": "slide-3", "lines": ["B"] }] });
    deck.sections.push(serde_json::from_value(body).unwrap());
    deck
  }

  #[test]
  fn presentation_apply_override_sets_resets_and_keeps() {
    let deck = presentation();
    let slide2_elements = deck.sections[0].slides[1].elements.clone().unwrap();

    let set = SlideOverridePatch {
      elements: ElementsPatch::Set(slide2_elements.clone()),
      lines: Some(vec!["A".to_string(), "B".to_string()]),
    };
    let out = apply_slide_override_to_presentation(&deck, "slide-1", &set);
    let s1 = &out.sections[0].slides[0];
    assert_eq!(s1.lines, vec!["A".to_string(), "B".to_string()]);
    assert_eq!(s1.elements, Some(slide2_elements));
    assert_eq!(
      deck.sections[0].slides[0].lines,
      vec!["Welcome Home".to_string(), "Grace & Peace".to_string()]
    );

    let reset = SlideOverridePatch {
      elements: ElementsPatch::Reset,
      ..Default::default()
    };
    let out = apply_slide_override_to_presentation(&deck, "slide-2", &reset);
    let s2 = &out.sections[0].slides[1];
    assert_eq!(s2.elements, None);
    assert!(!has_slide_element_override(Some(s2)));
    assert_eq!(
      deck.sections[0].slides[1].elements.as_ref().unwrap().len(),
      1
    );

    let default_patch = SlideOverridePatch::default();
    assert_eq!(
      apply_slide_override_to_presentation(&deck, "slide-1", &default_patch),
      deck
    );

    let empty_lines = SlideOverridePatch {
      lines: Some(vec![]),
      ..Default::default()
    };
    let out = apply_slide_override_to_presentation(&deck, "slide-1", &empty_lines);
    assert!(out.sections[0].slides[0].lines.is_empty());

    let unknown = SlideOverridePatch {
      elements: ElementsPatch::Reset,
      lines: Some(vec!["Z".to_string()]),
    };
    assert_eq!(
      apply_slide_override_to_presentation(&deck, "nope", &unknown),
      deck
    );
  }

  #[test]
  fn presentation_add_slide_after_given_slide_or_at_end() {
    let deck = presentation();

    let after_first = add_slide_to_presentation(&deck, Some("slide-1"));
    assert_eq!(
      ids(&after_first.presentation),
      grid(&[&["slide-1", "slide-3", "slide-2"]])
    );
    assert_eq!(after_first.new_slide_id, "slide-3");
    assert_eq!(
      after_first.presentation.sections[0].slides[1].lines,
      vec!["Slide 3".to_string()]
    );

    for after in [Some("nope"), None, Some("")] {
      let at_end = add_slide_to_presentation(&deck, after);
      assert_eq!(
        ids(&at_end.presentation),
        grid(&[&["slide-1", "slide-2", "slide-3"]])
      );
      assert_eq!(at_end.new_slide_id, "slide-3");
    }

    assert_eq!(ids(&deck), grid(&[&["slide-1", "slide-2"]]));
  }

  #[test]
  fn presentation_add_slide_ids_sections_and_empty_deck() {
    let mut deck = presentation();
    deck.sections[0]
      .slides
      .push(slide(json!({"id": "slide-1-x", "lines": ["X"]})));
    deck.sections[0]
      .slides
      .push(slide(json!({"id": "slide-3", "lines": ["X"]})));
    let after_last = add_slide_to_presentation(&deck, Some("slide-3"));
    assert_eq!(
      ids(&after_last.presentation),
      grid(&[&["slide-1", "slide-2", "slide-1-x", "slide-3", "slide-4"]])
    );
    assert_eq!(after_last.new_slide_id, "slide-4");
    assert_eq!(
      after_last.presentation.sections[0].slides[4].lines,
      vec!["Slide 5".to_string()]
    );

    let split = two_sections();
    let after_second = add_slide_to_presentation(&split, Some("slide-2"));
    assert_eq!(
      ids(&after_second.presentation),
      grid(&[&["slide-1", "slide-2", "slide-4"], &["slide-3"]])
    );

    let at_end = add_slide_to_presentation(&split, None);
    assert_eq!(
      ids(&at_end.presentation),
      grid(&[&["slide-1", "slide-2"], &["slide-3", "slide-4"]])
    );
    assert_eq!(
      at_end.presentation.sections[1].slides[1].lines,
      vec!["Slide 4".to_string()]
    );

    let mut empty = presentation();
    empty.sections.clear();
    let created = add_slide_to_presentation(&empty, Some("x"));
    assert_eq!(created.new_slide_id, "slide-1");
    assert_eq!(created.presentation.sections.len(), 1);
    let section: &Section = &created.presentation.sections[0];
    assert_eq!(section.id, "sec-1");
    assert_eq!(section.label, "Slide 1");
    assert_eq!(section.section_type, "intro");
    assert_eq!(section.slides.len(), 1);
    assert_eq!(section.slides[0].lines, vec!["Slide 1".to_string()]);
  }

  #[test]
  fn presentation_duplicate_slide_after_itself() {
    let deck = presentation();
    let dup = duplicate_slide_in_presentation(&deck, "slide-2");
    assert_eq!(
      ids(&dup.presentation),
      grid(&[&["slide-1", "slide-2", "slide-2-copy-1"]])
    );
    assert_eq!(dup.duplicated_slide_id.as_deref(), Some("slide-2-copy-1"));
    let copy = &dup.presentation.sections[0].slides[2];
    assert_eq!(copy.lines, vec!["Point 1".to_string()]);
    assert_eq!(copy.elements, deck.sections[0].slides[1].elements);

    let unknown = duplicate_slide_in_presentation(&deck, "nope");
    assert_eq!(unknown.duplicated_slide_id, None);
    assert_eq!(unknown.presentation, deck);

    let mut taken = presentation();
    taken.sections[0]
      .slides
      .push(slide(json!({"id": "slide-2-copy-1", "lines": ["X"]})));
    let second = duplicate_slide_in_presentation(&taken, "slide-2");
    assert_eq!(
      ids(&second.presentation),
      grid(&[&["slide-1", "slide-2", "slide-2-copy-2", "slide-2-copy-1"]])
    );
    assert_eq!(
      second.duplicated_slide_id.as_deref(),
      Some("slide-2-copy-2")
    );

    let split = duplicate_slide_in_presentation(&two_sections(), "slide-3");
    assert_eq!(
      ids(&split.presentation),
      grid(&[&["slide-1", "slide-2"], &["slide-3", "slide-3-copy-1"]])
    );
  }

  #[test]
  fn presentation_delete_slide_and_pick_next() {
    let deck = two_sections();

    let first = delete_slide_from_presentation(&deck, "slide-1");
    assert_eq!(
      ids(&first.presentation),
      grid(&[&["slide-2"], &["slide-3"]])
    );
    assert_eq!(first.next_slide_id.as_deref(), Some("slide-2"));

    let second = delete_slide_from_presentation(&deck, "slide-2");
    assert_eq!(
      ids(&second.presentation),
      grid(&[&["slide-1"], &["slide-3"]])
    );
    assert_eq!(second.next_slide_id.as_deref(), Some("slide-3"));

    let last = delete_slide_from_presentation(&deck, "slide-3");
    assert_eq!(ids(&last.presentation), grid(&[&["slide-1", "slide-2"]]));
    assert_eq!(last.presentation.sections.len(), 1);
    assert_eq!(last.next_slide_id.as_deref(), Some("slide-2"));

    assert_eq!(ids(&deck).len(), 2);
  }

  #[test]
  fn presentation_delete_guards_and_drops_empty_sections() {
    let split = two_sections();
    let missing = delete_slide_from_presentation(&split, "nope");
    assert_eq!(missing.presentation, split);
    assert_eq!(missing.next_slide_id.as_deref(), Some("slide-1"));

    let mut one = presentation();
    one.sections[0].slides.truncate(1);
    let guarded = delete_slide_from_presentation(&one, "slide-1");
    assert_eq!(guarded.presentation, one);
    assert_eq!(guarded.next_slide_id.as_deref(), Some("slide-1"));

    let mut with_empty = presentation();
    let empty_section = json!({"id": "sec-e", "label": "E", "type": "tag", "slides": []});
    with_empty
      .sections
      .push(serde_json::from_value(empty_section).unwrap());
    let removed = delete_slide_from_presentation(&with_empty, "slide-1");
    assert_eq!(ids(&removed.presentation), grid(&[&["slide-2"]]));
    let kept = delete_slide_from_presentation(&with_empty, "nope");
    let section_ids: Vec<String> = kept
      .presentation
      .sections
      .iter()
      .map(|s| s.id.clone())
      .collect();
    assert_eq!(section_ids, vec!["sec-1".to_string(), "sec-e".to_string()]);

    let mut no_sections = presentation();
    no_sections.sections.clear();
    assert_eq!(
      delete_slide_from_presentation(&no_sections, "any").next_slide_id,
      None
    );
  }
}
