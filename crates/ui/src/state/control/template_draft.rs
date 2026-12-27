//! presenting_ui::state::control::template_draft -- Template editor actions on the unsaved draft (React `EditMode.tsx`).
//! Layer: ui  Rank: 3 (pure state; `core` geometry and types only)
//! Invariant: every change of the draft goes through `commit_template`, which also pushes the undo entry.

use presenting_core::geometry::{
  AlignAction, NormalizedRect, ZOrderDirection, align_rect, move_rect, reorder_element_z,
};
use presenting_core::ports::Backend;
use presenting_core::types::{
  FontWeight, LayoutElement, LayoutElementType, Template, TextAlign, TextStyle, TransitionKind,
};
use presenting_core::workspace::{EditModeTarget, StudioMode, TemplateContentType};

use super::{
  ControlState, EDIT_HISTORY_SCOPE, ElementPatch, HistoryAction, SLIDE_HISTORY_SCOPE, SlideDraft,
  StylePatch, TemplateDraft, apply_element_patch, apply_style_patch,
};
use crate::state::history::HistoryCommand;

/// The last `count` base-36 digits of `value` (JS `value.toString(36).slice(-count)`).
fn base36_tail(value: i64, count: usize) -> String {
  let mut rest = value.unsigned_abs();
  let mut digits = Vec::new();
  while rest > 0 {
    digits.push(char::from_digit(u32::try_from(rest % 36).unwrap_or(0), 36).unwrap_or('0'));
    rest /= 36;
  }
  if digits.is_empty() {
    digits.push('0');
  }
  digits.reverse();
  let skip = digits.len().saturating_sub(count);
  digits.into_iter().skip(skip).collect()
}

/// React's lower-case element type name (`Add ${type}`).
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

fn text_style(
  family: &str,
  size: f64,
  weight: u32,
  color: &str,
  align: TextAlign,
  line: f64,
) -> TextStyle {
  TextStyle {
    font_family: Some(family.to_string()),
    font_size: Some(size),
    font_weight: Some(FontWeight::Number(serde_json::Number::from(weight))),
    color: Some(color.to_string()),
    align: Some(align),
    line_height: Some(line),
    ..TextStyle::default()
  }
}

/// React `createNewElement(type, max_z)` of `EditMode.tsx`: image and media layers become a content layer
/// (its `default` branch). `now_ms` is `Date.now()` for the id.
#[must_use]
pub fn create_template_element(
  element_type: LayoutElementType,
  max_z: f64,
  now_ms: i64,
) -> LayoutElement {
  let z = max_z + 1.0;
  // The id carries the requested type, also when the layer becomes a content layer.
  let id = || format!("el-{}-{}", type_name(element_type), base36_tail(now_ms, 4));
  let shrink = |mut style: TextStyle, min: f64| {
    style.auto_shrink = Some(true);
    style.min_size = Some(min);
    style
  };
  let blank =
    |id: String, kind: LayoutElementType, rect: [f64; 4], z: f64, style: TextStyle| LayoutElement {
      id,
      element_type: kind,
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
    };
  match element_type {
    LayoutElementType::Text => {
      let style = text_style(
        "Inter, sans-serif",
        44.0,
        700,
        "#FFFFFF",
        TextAlign::Center,
        1.2,
      );
      let mut el = blank(
        id(),
        element_type,
        [0.15, 0.08, 0.7, 0.12],
        z,
        shrink(style, 16.0),
      );
      el.text = Some("Heading Text".to_string());
      el
    }
    LayoutElementType::Shape => {
      let mut el = blank(
        id(),
        element_type,
        [0.1, 0.2, 0.8, 0.6],
        (z - 1.0).max(0.0),
        TextStyle::default(),
      );
      el.fill = Some("rgba(13, 11, 8, 0.65)".to_string());
      el.stroke = Some("rgba(255, 255, 255, 0.16)".to_string());
      el.radius = Some(16.0);
      el
    }
    LayoutElementType::Copyright => {
      let style = text_style(
        "Inter, sans-serif",
        22.0,
        500,
        "rgba(255, 255, 255, 0.72)",
        TextAlign::Left,
        1.2,
      );
      let mut el = blank(
        id(),
        element_type,
        [0.08, 0.88, 0.84, 0.08],
        z,
        shrink(style, 12.0),
      );
      el.text = Some("CCLI Song #22025 \u{b7} Public Domain".to_string());
      el
    }
    LayoutElementType::Timer => blank(
      id(),
      element_type,
      [0.74, 0.06, 0.2, 0.1],
      z,
      text_style(
        "JetBrains Mono, monospace",
        44.0,
        700,
        "#F2BB2D",
        TextAlign::Right,
        1.1,
      ),
    ),
    LayoutElementType::Content | LayoutElementType::Image | LayoutElementType::Media => {
      let style = text_style(
        "Inter, sans-serif",
        64.0,
        600,
        "#FFFFFF",
        TextAlign::Center,
        1.25,
      );
      blank(
        id(),
        LayoutElementType::Content,
        [0.08, 0.14, 0.84, 0.72],
        z,
        shrink(style, 16.0),
      )
    }
  }
}

impl ControlState {
  /// The template the editor copies: the one with `editing_template_id`, else the first one (React `source_template`).
  #[must_use]
  pub fn template_editor_source(&self) -> Option<Template> {
    self
      .templates
      .iter()
      .find(|template| template.id == self.editing_template_id)
      .or_else(|| self.templates.first())
      .cloned()
  }

  /// Loads the draft when the stored template changed (another one picked, or the same one saved) and
  /// drops it when there is none (React `useEffect` on `source_template`).
  ///
  /// # Side Effects
  /// Replaces `template_draft` and clears the `edit-mode` undo scope when it loads or drops.
  pub fn sync_template_draft(&mut self) {
    let source = self.template_editor_source();
    if self.template_draft.source == source {
      return;
    }
    self.template_draft = match source {
      None => TemplateDraft::default(),
      Some(template) => TemplateDraft {
        selected_id: template.elements.first().map(|el| el.id.clone()),
        source: Some(template.clone()),
        template,
        is_dirty: false,
      },
    };
    self.history.clear_scope(EDIT_HISTORY_SCOPE);
  }

  /// Applies `update` to a copy of the draft, selects `selected` when it is `Some`, marks the draft dirty and
  /// pushes the undo entry (React `commitDraftMutation` + `pushEditHistory`).
  pub(super) fn commit_template(
    &mut self,
    label: &str,
    selected: Option<Option<String>>,
    update: impl FnOnce(&mut Template),
  ) {
    let before = self.template_draft.template.clone();
    let before_selected = self.template_draft.selected_id.clone();
    let mut after = before.clone();
    update(&mut after);
    let after_selected = selected.unwrap_or_else(|| before_selected.clone());
    self.template_draft.template = after.clone();
    self.template_draft.selected_id.clone_from(&after_selected);
    self.template_draft.is_dirty = true;
    self.history.push(HistoryCommand {
      id: format!("edit-{}-{}", self.now_ms, self.history.past.len()),
      label: label.to_string(),
      scope: Some(EDIT_HISTORY_SCOPE.to_string()),
      undo: HistoryAction::TemplateDraft {
        template: Box::new(before),
        selected_id: before_selected,
      },
      redo: HistoryAction::TemplateDraft {
        template: Box::new(after),
        selected_id: after_selected,
      },
    });
  }

  /// True while a template is loaded in the editor.
  fn template_loaded(&self) -> bool {
    self.template_draft.source.is_some()
  }

  /// Selects a layer of the template; an unknown id changes nothing.
  pub fn select_template_layer(&mut self, element_id: &str) {
    if self
      .template_draft
      .template
      .elements
      .iter()
      .any(|el| el.id == element_id)
    {
      self.template_draft.selected_id = Some(element_id.to_string());
    }
  }

  /// The selected layer of the draft, when there is one.
  fn selected_template_element(&self) -> Option<LayoutElement> {
    let id = self.template_draft.selected_id.as_deref()?;
    self
      .template_draft
      .template
      .elements
      .iter()
      .find(|el| el.id == id)
      .cloned()
  }

  /// Edits the selected layer; a locked layer refuses position, size and rotation. Label `Edit element`.
  pub fn template_update_element(&mut self, patch: &ElementPatch) {
    let Some(target) = self.selected_template_element() else {
      return;
    };
    if !self.template_loaded() || (target.locked == Some(true) && patch.changes_geometry()) {
      return;
    }
    self.commit_template("Edit element", None, |template| {
      for el in &mut template.elements {
        if el.id == target.id {
          *el = apply_element_patch(el, patch);
        }
      }
    });
  }

  /// Edits the typography of the selected layer. Label `Edit style`.
  pub fn template_update_style(&mut self, patch: &StylePatch) {
    let Some(target) = self.selected_template_element() else {
      return;
    };
    if !self.template_loaded() {
      return;
    }
    self.commit_template("Edit style", None, |template| {
      for el in &mut template.elements {
        if el.id == target.id {
          *el = apply_style_patch(el, patch);
        }
      }
    });
  }

  /// Aligns the selected layer inside the title-safe area (an `Edit element` change); a locked layer stays.
  pub fn template_align_element(&mut self, action: AlignAction) {
    let Some(target) = self.selected_template_element() else {
      return;
    };
    let rect = align_rect(
      NormalizedRect {
        x: target.x,
        y: target.y,
        w: target.w,
        h: target.h,
      },
      action,
      self.settings.machine.safe_area_pct,
    );
    self.template_update_element(&ElementPatch {
      x: Some(rect.x),
      y: Some(rect.y),
      w: Some(rect.w),
      h: Some(rect.h),
      ..ElementPatch::default()
    });
  }

  /// Adds a layer and selects it (`handleAddElement`). Label `Add <type>`.
  pub fn template_add_element(&mut self, element_type: LayoutElementType) {
    if !self.template_loaded() {
      return;
    }
    let max_z = self
      .template_draft
      .template
      .elements
      .iter()
      .fold(0.0_f64, |acc, el| acc.max(el.z));
    let created = create_template_element(element_type, max_z, self.now_ms);
    let id = created.id.clone();
    self.commit_template(
      &format!("Add {}", type_name(element_type)),
      Some(Some(id)),
      |template| template.elements.push(created),
    );
  }

  /// Copies a layer, 0.02 down and right, on top, and selects the copy (`handleDuplicateLayer`).
  /// Label `Duplicate layer`.
  pub fn template_duplicate_layer(&mut self, element_id: &str) {
    let Some(source) = self
      .template_draft
      .template
      .elements
      .iter()
      .find(|el| el.id == element_id)
      .cloned()
    else {
      return;
    };
    let max_z = self
      .template_draft
      .template
      .elements
      .iter()
      .fold(0.0_f64, |acc, el| acc.max(el.z));
    let shifted = move_rect(
      NormalizedRect {
        x: source.x,
        y: source.y,
        w: source.w,
        h: source.h,
      },
      0.02,
      0.02,
    );
    let copy = LayoutElement {
      id: format!("{}-copy-{}", source.id, base36_tail(self.now_ms, 3)),
      x: shifted.x,
      y: shifted.y,
      w: shifted.w,
      h: shifted.h,
      z: max_z + 1.0,
      ..source
    };
    let id = copy.id.clone();
    self.commit_template("Duplicate layer", Some(Some(id)), |template| {
      template.elements.push(copy);
    });
  }

  /// Deletes a layer; the last layer stays. When the deleted layer was selected the first remaining one is.
  /// Label `Delete layer`.
  pub fn template_delete_layer(&mut self, element_id: &str) {
    if self.template_draft.template.elements.len() <= 1 {
      return;
    }
    let next_selected = if self.template_draft.selected_id.as_deref() == Some(element_id) {
      self
        .template_draft
        .template
        .elements
        .iter()
        .find(|el| el.id != element_id)
        .map(|el| el.id.clone())
    } else {
      self.template_draft.selected_id.clone()
    };
    self.commit_template("Delete layer", Some(next_selected), |template| {
      template.elements.retain(|el| el.id != element_id);
    });
  }

  /// Moves a layer in the stacking order and renumbers `z`. Label `Reorder layer`.
  pub fn template_reorder_layer(&mut self, element_id: &str, direction: ZOrderDirection) {
    if !self.template_loaded() {
      return;
    }
    self.commit_template("Reorder layer", None, |template| {
      template.elements = reorder_element_z(&template.elements, element_id, direction);
    });
  }

  /// Renames the draft (one undo entry per change, like React's `onChange`). Label `Rename template`.
  pub fn template_rename(&mut self, name: &str) {
    if !self.template_loaded() {
      return;
    }
    self.commit_template("Rename template", None, |template| {
      template.name = name.to_string();
    });
  }

  /// Changes the transition type and/or duration of the draft. Label `Edit template`.
  pub fn template_edit_transition(
    &mut self,
    kind: Option<TransitionKind>,
    duration_ms: Option<f64>,
  ) {
    if !self.template_loaded() {
      return;
    }
    self.commit_template("Edit template", None, |template| {
      if let Some(kind) = kind {
        template.transition.transition_type = kind;
      }
      if let Some(duration_ms) = duration_ms {
        template.transition.duration_ms = duration_ms;
      }
    });
  }

  /// Saves the draft (React `handleSave`); on success the draft becomes the saved template and is clean.
  /// A read-only library never writes (React leaves that to the main process).
  ///
  /// # Side Effects
  /// Saves the template through `be` (`save_template` of card 110).
  pub fn template_save(&mut self, be: &dyn Backend) -> Option<Template> {
    if self.library_lock.read_only || !self.template_loaded() {
      return None;
    }
    let draft = self.template_draft.template.clone();
    let saved = self.save_template(be, &draft)?;
    self.template_draft.template = saved.clone();
    self.template_draft.is_dirty = false;
    Some(saved)
  }

  /// "Apply to Live Output" (React `handleApplyLive`): a dirty draft is saved first and only a saved
  /// template goes live; a clean one goes live at once.
  ///
  /// # Side Effects
  /// May save the template; sets the live template (`apply_template_to_live` of card 110).
  pub fn template_apply_live(&mut self, be: &dyn Backend) {
    if !self.template_loaded() {
      return;
    }
    if self.template_draft.is_dirty {
      if let Some(saved) = self.template_save(be) {
        self.apply_template_to_live(be, &saved.id);
        self.template_draft.is_dirty = false;
      }
      return;
    }
    let id = self.template_draft.template.id.clone();
    self.apply_template_to_live(be, &id);
  }

  /// "+ New": creates a blank template (`create_template` of card 110); not on a read-only library.
  pub fn template_new(&mut self, be: &dyn Backend) {
    if !self.library_lock.read_only {
      let _ = self.create_template(be, None);
    }
  }

  /// "Copy": duplicates the template of the draft (`duplicate_template` of card 110); not on a read-only library.
  pub fn template_copy(&mut self, be: &dyn Backend) {
    if self.library_lock.read_only || !self.template_loaded() {
      return;
    }
    let id = self.template_draft.template.id.clone();
    let _ = self.duplicate_template(be, &id);
  }

  /// The content type whose default template is the draft (first of song, scripture, presentation, media).
  #[must_use]
  pub fn template_default_for(&self) -> Option<TemplateContentType> {
    let defaults = &self.settings.library.default_templates;
    let id = self.template_draft.template.id.as_str();
    [
      (TemplateContentType::Song, &defaults.song),
      (TemplateContentType::Scripture, &defaults.scripture),
      (TemplateContentType::Presentation, &defaults.presentation),
      (TemplateContentType::MediaText, &defaults.media_text),
    ]
    .into_iter()
    .find(|(_, default_id)| default_id.as_str() == id)
    .map(|(content_type, _)| content_type)
  }

  /// "Default For": makes the draft's template the default of `content_type`; `None` ("None") does nothing.
  /// A read-only library never writes.
  pub fn template_set_default_for(
    &mut self,
    be: &dyn Backend,
    content_type: Option<TemplateContentType>,
  ) {
    let Some(content_type) = content_type else {
      return;
    };
    if self.library_lock.read_only || !self.template_loaded() {
      return;
    }
    let id = self.template_draft.template.id.clone();
    self.set_default_template(be, content_type, &id);
  }

  /// Keeps both drafts in step with the state, like React mounting and unmounting the two editors: a draft
  /// exists only while Edit mode shows its target. Call after every action.
  ///
  /// # Side Effects
  /// Loads, reloads or drops `slide_draft` and `template_draft`, and clears their undo scopes.
  pub fn sync_edit_drafts(&mut self) {
    let open = self.mode == StudioMode::Edit;
    if open && self.edit_mode_target == EditModeTarget::Slide {
      self.sync_slide_draft();
    } else if self.slide_draft.key.is_some() {
      self.slide_draft = SlideDraft::default();
      self.history.clear_scope(SLIDE_HISTORY_SCOPE);
    }
    if open && self.edit_mode_target == EditModeTarget::Template {
      self.sync_template_draft();
    } else if self.template_draft.source.is_some() {
      self.template_draft = TemplateDraft::default();
      self.history.clear_scope(EDIT_HISTORY_SCOPE);
    }
  }
}
