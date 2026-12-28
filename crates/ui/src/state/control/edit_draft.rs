//! presenting_ui::state::control::edit_draft -- Unsaved drafts of the Edit mode (React `SlideEditor.tsx`, `EditMode.tsx`).
//! Layer: ui  Rank: 3 (pure state; `core` geometry and types only)
//! Invariant: a draft changes only through the slide/template draft actions, which push the undo entry.

use presenting_core::geometry::{NormalizedRect, clamp_rect};
use presenting_core::types::{FontWeight, LayoutElement, Template, TextAlign, default_template};

use super::ControlState;

/// History scope of the Slide editor (React `SLIDE_HISTORY_SCOPE`).
pub const SLIDE_HISTORY_SCOPE: &str = "slide-editor";
/// History scope of the Template editor (React `EDIT_HISTORY_SCOPE`).
pub const EDIT_HISTORY_SCOPE: &str = "edit-mode";

/// The editable part of one slide (React `SlideDraftSnapshot`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SlideSnapshot {
  /// Layers of the slide.
  pub elements: Vec<LayoutElement>,
  /// Text lines of the slide.
  pub lines: Vec<String>,
  /// True when `elements` differ from the template's (saved as an override).
  pub has_override: bool,
}

/// Unsaved state of the Slide editor (React `useState` of `SlideEditor`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SlideDraft {
  /// `slug:slide-id|template-id` the draft was loaded for; `None` while no slide is open.
  pub key: Option<String>,
  /// The edited slide.
  pub snapshot: SlideSnapshot,
  /// Selected layer id.
  pub selected_id: Option<String>,
  /// True after an edit that was not saved yet.
  pub is_dirty: bool,
}

/// Unsaved state of the Template editor (React `useState` of `EditMode`).
#[derive(Debug, Clone, PartialEq)]
pub struct TemplateDraft {
  /// The stored template the draft was copied from; `None` while the editor is closed.
  pub source: Option<Template>,
  /// The edited copy.
  pub template: Template,
  /// Selected layer id.
  pub selected_id: Option<String>,
  /// True after an edit that was not saved yet.
  pub is_dirty: bool,
}

impl Default for TemplateDraft {
  fn default() -> Self {
    Self {
      source: None,
      template: default_template(),
      selected_id: None,
      is_dirty: false,
    }
  }
}

/// Change to one layer (React `Partial<LayoutElement>`); `None` leaves a field as it is.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ElementPatch {
  /// Left edge, 0..1.
  pub x: Option<f64>,
  /// Top edge, 0..1.
  pub y: Option<f64>,
  /// Width, 0..1.
  pub w: Option<f64>,
  /// Height, 0..1.
  pub h: Option<f64>,
  /// Rotation; `Some(None)` clears it (React `val || undefined`).
  pub rotation: Option<Option<f64>>,
  /// Opacity.
  pub opacity: Option<f64>,
  /// Text of a text or copyright layer.
  pub text: Option<String>,
  /// Fill of a shape.
  pub fill: Option<String>,
  /// Border; `Some(None)` clears it.
  pub stroke: Option<Option<String>>,
  /// Box shadow; `Some(None)` clears it.
  pub shadow: Option<Option<String>>,
  /// Corner radius of a shape, image or video.
  pub radius: Option<f64>,
  /// Lock of the layer.
  pub locked: Option<bool>,
  /// Address of an image or video; `Some(None)` clears it.
  pub src: Option<Option<String>>,
  /// Use as the background of the slide: it then fills the slide and lies below the other layers.
  pub is_background: Option<bool>,
}

/// Change to the style of one layer (React `Partial<TextStyle>`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct StylePatch {
  /// CSS font family.
  pub font_family: Option<String>,
  /// Size in pt.
  pub font_size: Option<f64>,
  /// Numeric weight.
  pub font_weight: Option<u32>,
  /// Line height multiplier.
  pub line_height: Option<f64>,
  /// Text colour.
  pub color: Option<String>,
  /// Text stroke; `Some(None)` clears it.
  pub stroke: Option<Option<String>>,
  /// Text shadow; `Some(None)` clears it.
  pub shadow: Option<Option<String>>,
  /// Horizontal alignment.
  pub align: Option<TextAlign>,
  /// Upper case.
  pub uppercase: Option<bool>,
  /// Shrink to fit.
  pub auto_shrink: Option<bool>,
  /// Smallest size of the shrink, pt.
  pub min_size: Option<f64>,
}

impl ElementPatch {
  /// True when the patch moves, resizes or rotates the layer (React disables those inputs on a locked layer).
  #[must_use]
  pub fn changes_geometry(&self) -> bool {
    self.x.is_some()
      || self.y.is_some()
      || self.w.is_some()
      || self.h.is_some()
      || self.rotation.is_some()
  }
}

/// `{ ...element, ...patch }` followed by `clampRect` on x, y, w and h (both editors' update handlers).
#[must_use]
pub fn apply_element_patch(element: &LayoutElement, patch: &ElementPatch) -> LayoutElement {
  let mut next = element.clone();
  if let Some(rotation) = patch.rotation {
    next.rotation = rotation;
  }
  if let Some(opacity) = patch.opacity {
    next.opacity = Some(opacity);
  }
  if let Some(radius) = patch.radius {
    next.radius = Some(radius);
  }
  if let Some(locked) = patch.locked {
    next.locked = Some(locked);
  }
  if let Some(src) = &patch.src {
    next.src.clone_from(src);
  }
  if let Some(text) = &patch.text {
    next.text = Some(text.clone());
  }
  if let Some(fill) = &patch.fill {
    next.fill = Some(fill.clone());
  }
  if let Some(stroke) = &patch.stroke {
    next.stroke.clone_from(stroke);
  }
  if let Some(shadow) = &patch.shadow {
    next.shadow.clone_from(shadow);
  }
  let rect = clamp_rect(NormalizedRect {
    x: patch.x.unwrap_or(element.x),
    y: patch.y.unwrap_or(element.y),
    w: patch.w.unwrap_or(element.w),
    h: patch.h.unwrap_or(element.h),
  });
  next.x = rect.x;
  next.y = rect.y;
  next.w = rect.w;
  next.h = rect.h;
  if let Some(is_background) = patch.is_background {
    next.is_background = Some(is_background);
    if is_background {
      (next.x, next.y, next.w, next.h, next.z) = (0.0, 0.0, 1.0, 1.0, 0.0);
    }
  }
  next
}

/// `{ ...element, style: { ...element.style, ...patch } }`.
#[must_use]
pub fn apply_style_patch(element: &LayoutElement, patch: &StylePatch) -> LayoutElement {
  let mut next = element.clone();
  let style = &mut next.style;
  if let Some(family) = &patch.font_family {
    style.font_family = Some(family.clone());
  }
  if let Some(size) = patch.font_size {
    style.font_size = Some(size);
  }
  if let Some(weight) = patch.font_weight {
    style.font_weight = Some(FontWeight::Number(serde_json::Number::from(weight)));
  }
  if let Some(line_height) = patch.line_height {
    style.line_height = Some(line_height);
  }
  if let Some(color) = &patch.color {
    style.color = Some(color.clone());
  }
  if let Some(stroke) = &patch.stroke {
    style.stroke.clone_from(stroke);
  }
  if let Some(shadow) = &patch.shadow {
    style.shadow.clone_from(shadow);
  }
  if let Some(align) = patch.align {
    style.align = Some(align);
  }
  if let Some(uppercase) = patch.uppercase {
    style.uppercase = Some(uppercase);
  }
  if let Some(auto_shrink) = patch.auto_shrink {
    style.auto_shrink = Some(auto_shrink);
  }
  if let Some(min_size) = patch.min_size {
    style.min_size = Some(min_size);
  }
  next
}

impl ControlState {
  /// Undo or redo of a Slide editor edit: puts the stored snapshot and selection back and marks the draft dirty.
  ///
  /// # Side Effects
  /// Replaces `slide_draft.snapshot` and `slide_draft.selected_id`; sets `slide_draft.is_dirty`.
  pub fn apply_slide_history(&mut self, snapshot: &SlideSnapshot, selected_id: Option<&str>) {
    self.slide_draft.snapshot = snapshot.clone();
    self.slide_draft.selected_id = selected_id.map(str::to_string);
    self.slide_draft.is_dirty = true;
  }

  /// Undo or redo of a Template editor edit: puts the stored template and selection back and marks the draft dirty.
  ///
  /// # Side Effects
  /// Replaces `template_draft.template` and `template_draft.selected_id`; sets `template_draft.is_dirty`.
  pub fn apply_template_history(&mut self, template: &Template, selected_id: Option<&str>) {
    self.template_draft.template = template.clone();
    self.template_draft.selected_id = selected_id.map(str::to_string);
    self.template_draft.is_dirty = true;
  }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
  use super::*;
  use serde_json::json;

  fn element(rect: [f64; 4]) -> LayoutElement {
    serde_json::from_value(json!({
      "id": "a", "type": "text", "x": rect[0], "y": rect[1], "w": rect[2], "h": rect[3], "z": 1,
      "style": {"fontSize": 40.0, "color": "#FFFFFF", "align": "left", "stroke": "2px #000000"}
    }))
    .unwrap()
  }

  #[test]
  fn edit_draft_element_patch_clamps() {
    // Values computed with `clampRect` of render/geometry.ts (node, 2026-12-22).
    let base = element([0.2, 0.1, 0.5, 0.2]);
    let moved = apply_element_patch(
      &base,
      &ElementPatch {
        x: Some(2.0),
        ..ElementPatch::default()
      },
    );
    assert_eq!((moved.x, moved.y, moved.w, moved.h), (0.5, 0.1, 0.5, 0.2));
    let thin = apply_element_patch(
      &element([0.2, 0.2, 0.5, 0.9]),
      &ElementPatch {
        w: Some(0.01),
        ..ElementPatch::default()
      },
    );
    assert_eq!((thin.x, thin.y, thin.w, thin.h), (0.2, 0.1, 0.04, 0.9));
    // A legacy rectangle is clamped and rounded even by an edit that does not touch it.
    let legacy = apply_element_patch(
      &element([0.123_456, 0.9, 0.3, 0.3]),
      &ElementPatch {
        opacity: Some(0.5),
        ..ElementPatch::default()
      },
    );
    assert_eq!(
      (legacy.x, legacy.y, legacy.w, legacy.h),
      (0.1235, 0.7, 0.3, 0.3)
    );
    assert_eq!(legacy.opacity, Some(0.5));
  }

  #[test]
  fn edit_draft_element_patch_fields() {
    let base = element([0.2, 0.1, 0.5, 0.2]);
    let patch = ElementPatch {
      rotation: Some(Some(15.0)),
      text: Some("Hi".to_string()),
      fill: Some("#000".to_string()),
      stroke: Some(None),
      shadow: Some(Some("0 1px #000".to_string())),
      ..ElementPatch::default()
    };
    assert!(patch.changes_geometry());
    assert!(
      !ElementPatch {
        text: Some("x".to_string()),
        ..ElementPatch::default()
      }
      .changes_geometry()
    );
    let next = apply_element_patch(&base, &patch);
    assert_eq!(next.rotation, Some(15.0));
    assert_eq!(next.text.as_deref(), Some("Hi"));
    assert_eq!(next.fill.as_deref(), Some("#000"));
    assert_eq!(next.stroke, None);
    assert_eq!(next.shadow.as_deref(), Some("0 1px #000"));
    let cleared = apply_element_patch(
      &next,
      &ElementPatch {
        rotation: Some(None),
        ..ElementPatch::default()
      },
    );
    assert_eq!(cleared.rotation, None);
  }

  #[test]
  fn edit_draft_style_patch() {
    let base = element([0.2, 0.1, 0.5, 0.2]);
    let next = apply_style_patch(
      &base,
      &StylePatch {
        font_size: Some(52.0),
        font_weight: Some(700),
        align: Some(TextAlign::Right),
        stroke: Some(None),
        auto_shrink: Some(true),
        min_size: Some(16.0),
        ..StylePatch::default()
      },
    );
    assert_eq!(next.style.font_size, Some(52.0));
    assert_eq!(
      serde_json::to_value(&next.style.font_weight).unwrap(),
      json!(700)
    );
    assert_eq!(next.style.align, Some(TextAlign::Right));
    assert_eq!(next.style.stroke, None);
    assert_eq!(next.style.auto_shrink, Some(true));
    assert_eq!(next.style.min_size, Some(16.0));
    assert_eq!(next.style.color.as_deref(), Some("#FFFFFF"));
    assert_eq!((next.x, next.w), (base.x, base.w));
  }

  #[test]
  fn edit_draft_history_restores_snapshot_and_selection() {
    let mut state = ControlState::new();
    assert_eq!(state.slide_draft, SlideDraft::default());
    assert_eq!(state.template_draft.source, None);
    let snapshot = SlideSnapshot {
      elements: vec![element([0.2, 0.1, 0.5, 0.2])],
      lines: vec!["One".to_string()],
      has_override: true,
    };
    state.apply_slide_history(&snapshot, Some("a"));
    assert_eq!(state.slide_draft.snapshot, snapshot);
    assert_eq!(state.slide_draft.selected_id.as_deref(), Some("a"));
    assert!(state.slide_draft.is_dirty);
    let mut template = default_template();
    template.name = "Back".to_string();
    state.apply_template_history(&template, None);
    assert_eq!(state.template_draft.template.name, "Back");
    assert_eq!(state.template_draft.selected_id, None);
    assert!(state.template_draft.is_dirty);
  }
}
