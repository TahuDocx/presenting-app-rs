//! presenting_ui::state::control::slide_draft -- Slide editor actions on the unsaved draft (React `SlideEditor.tsx`).
//! Layer: ui  Rank: 3 (pure state; `core` geometry, slide elements and `core::ports` only)
//! Invariant: every change of the draft goes through `commit_slide`, which also pushes the undo entry.

use presenting_core::content::DeckItemKind;
use presenting_core::geometry::{
  AlignAction, NormalizedRect, ZOrderDirection, align_rect, reorder_element_z,
};
use presenting_core::group_colors::{FlatDeckSlide, build_flat_deck_slides};
use presenting_core::media::MediaKind;
use presenting_core::ports::Backend;
use presenting_core::slide_elements::{
  CreateSlideElementOptions, ElementsPatch, SlideOverridePatch, add_slide_to_presentation,
  create_slide_element, duplicate_slide_element, duplicate_slide_in_presentation,
  has_slide_element_override, resolve_slide_elements, toggle_element_lock,
  toggle_element_visibility,
};
use presenting_core::types::{LayoutElementType, Template};

use super::{
  ControlState, DangerAction, DangerConfirmRequest, ElementPatch, HistoryAction,
  SLIDE_HISTORY_SCOPE, SlideDraft, SlideSnapshot, StylePatch, apply_element_patch,
  apply_style_patch,
};
use crate::state::history::HistoryCommand;

/// React's lower-case element type name (`Add ${type} layer`).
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

impl ControlState {
  /// The slide the Slide editor shows: the flat slide with `editing_slide_id`, else the first one; `None`
  /// (React's guard card) unless a presentation deck is open.
  #[must_use]
  pub fn slide_editor_slide(&self) -> Option<FlatDeckSlide> {
    let deck = self.active_deck.as_ref()?;
    if self.active_presentation.is_none() || deck.kind != DeckItemKind::Presentation {
      return None;
    }
    let flat = build_flat_deck_slides(Some(deck));
    let at = flat
      .iter()
      .position(|item| self.editing_slide_id.as_deref() == Some(item.slide.id.as_str()))
      .unwrap_or(0);
    flat.into_iter().nth(at)
  }

  /// Template of the open presentation: its own, else the default one for presentations, else the first
  /// template, else the live one (React `deck_template`).
  #[must_use]
  pub fn slide_deck_template(&self) -> Template {
    let preferred = self
      .active_presentation
      .as_ref()
      .and_then(|presentation| presentation.default_template.as_deref())
      .unwrap_or(
        self
          .settings
          .library
          .default_templates
          .presentation
          .as_str(),
      );
    self
      .templates
      .iter()
      .find(|template| template.id == preferred)
      .or_else(|| self.templates.first())
      .unwrap_or(&self.output.output_state.template)
      .clone()
  }

  /// Loads the draft when the open slide or its template changed, and drops it when no slide is open
  /// (React `useEffect` on `active_slide_key` and `deck_template.id`).
  ///
  /// # Side Effects
  /// Replaces `slide_draft` and clears the `slide-editor` undo scope when it loads or drops.
  pub fn sync_slide_draft(&mut self) {
    let Some(flat) = self.slide_editor_slide() else {
      if self.slide_draft.key.is_some() {
        self.slide_draft = SlideDraft::default();
        self.history.clear_scope(SLIDE_HISTORY_SCOPE);
      }
      return;
    };
    let template = self.slide_deck_template();
    let slug = self
      .active_presentation
      .as_ref()
      .map_or("", |presentation| presentation.slug.as_str());
    let key = format!("{slug}:{}|{}", flat.slide.id, template.id);
    if self.slide_draft.key.as_deref() == Some(key.as_str()) {
      return;
    }
    let elements = resolve_slide_elements(Some(&flat.slide), &template);
    self.slide_draft = SlideDraft {
      key: Some(key),
      selected_id: elements.first().map(|element| element.id.clone()),
      snapshot: SlideSnapshot {
        elements,
        lines: flat.slide.lines.clone(),
        has_override: has_slide_element_override(Some(&flat.slide)),
      },
      is_dirty: false,
    };
    self.history.clear_scope(SLIDE_HISTORY_SCOPE);
  }

  /// True while edits are allowed: a slide is loaded and the library is not read-only.
  fn slide_editable(&self) -> bool {
    self.slide_draft.key.is_some() && !self.library_lock.read_only
  }

  /// Applies `update` to a copy of the draft, selects `selected` when it is `Some`, marks the draft dirty and
  /// pushes the undo entry (React `commitMutation` + `pushSlideHistory`).
  pub(super) fn commit_slide(
    &mut self,
    label: &str,
    selected: Option<Option<String>>,
    update: impl FnOnce(&mut SlideSnapshot),
  ) {
    let before = self.slide_draft.snapshot.clone();
    let before_selected = self.slide_draft.selected_id.clone();
    let mut after = before.clone();
    update(&mut after);
    let after_selected = selected.unwrap_or_else(|| before_selected.clone());
    self.slide_draft.snapshot = after.clone();
    self.slide_draft.selected_id.clone_from(&after_selected);
    self.slide_draft.is_dirty = true;
    self.history.push(HistoryCommand {
      id: format!("slide-edit-{}-{}", self.now_ms, self.history.past.len()),
      label: label.to_string(),
      scope: Some(SLIDE_HISTORY_SCOPE.to_string()),
      undo: HistoryAction::SlideDraft {
        snapshot: Box::new(before),
        selected_id: before_selected,
      },
      redo: HistoryAction::SlideDraft {
        snapshot: Box::new(after),
        selected_id: after_selected,
      },
    });
  }

  /// Selects a layer, or none with `None` (a click on the empty canvas). An unknown id changes nothing.
  pub fn select_slide_layer(&mut self, element_id: Option<&str>) {
    match element_id {
      None => self.slide_draft.selected_id = None,
      Some(id) => {
        if self
          .slide_draft
          .snapshot
          .elements
          .iter()
          .any(|el| el.id == id)
        {
          self.slide_draft.selected_id = Some(id.to_string());
        }
      }
    }
  }

  /// Adds a layer of `element_type`; image and media layers take the first matching library item
  /// (React `handleAddElement`).
  pub fn slide_add_element(&mut self, element_type: LayoutElementType) {
    if !self.slide_editable() {
      return;
    }
    let wanted = match element_type {
      LayoutElementType::Image => Some(MediaKind::Image),
      LayoutElementType::Media => Some(MediaKind::Video),
      _ => None,
    };
    let src = wanted.and_then(|kind| {
      self
        .media_items
        .iter()
        .find(|item| item.record.kind == kind && !item.missing_on_disk)
        .map(|item| item.media_url.clone())
    });
    let created = create_slide_element(
      element_type,
      &self.slide_draft.snapshot.elements,
      &CreateSlideElementOptions {
        src,
        ..CreateSlideElementOptions::default()
      },
    );
    let id = created.id.clone();
    self.commit_slide(
      &format!("Add {} layer", type_name(element_type)),
      Some(Some(id)),
      |snapshot| {
        snapshot.has_override = true;
        snapshot.elements.push(created);
      },
    );
  }

  /// The selected layer of the draft, when there is one.
  fn selected_slide_element(&self) -> Option<presenting_core::types::LayoutElement> {
    let id = self.slide_draft.selected_id.as_deref()?;
    self
      .slide_draft
      .snapshot
      .elements
      .iter()
      .find(|el| el.id == id)
      .cloned()
  }

  /// Edits the selected layer; a locked layer refuses position, size and rotation (React disables those
  /// inputs). Label `Edit layer properties`.
  pub fn slide_update_element(&mut self, patch: &ElementPatch) {
    let Some(target) = self.selected_slide_element() else {
      return;
    };
    if !self.slide_editable() || (target.locked == Some(true) && patch.changes_geometry()) {
      return;
    }
    self.commit_slide("Edit layer properties", None, |snapshot| {
      snapshot.has_override = true;
      for el in &mut snapshot.elements {
        if el.id == target.id {
          *el = apply_element_patch(el, patch);
        }
      }
    });
  }

  /// Edits the typography of the selected layer. Label `Edit layer typography`.
  pub fn slide_update_style(&mut self, patch: &StylePatch) {
    let Some(target) = self.selected_slide_element() else {
      return;
    };
    if !self.slide_editable() {
      return;
    }
    self.commit_slide("Edit layer typography", None, |snapshot| {
      snapshot.has_override = true;
      for el in &mut snapshot.elements {
        if el.id == target.id {
          *el = apply_style_patch(el, patch);
        }
      }
    });
  }

  /// Aligns the selected layer inside the title-safe area; a locked layer stays. Label `Align layer`.
  pub fn slide_align_element(&mut self, action: AlignAction) {
    let Some(target) = self.selected_slide_element() else {
      return;
    };
    if !self.slide_editable() || target.locked == Some(true) {
      return;
    }
    let safe_area_pct = self.settings.machine.safe_area_pct;
    self.commit_slide("Align layer", None, |snapshot| {
      snapshot.has_override = true;
      for el in &mut snapshot.elements {
        if el.id == target.id {
          let rect = align_rect(
            NormalizedRect {
              x: el.x,
              y: el.y,
              w: el.w,
              h: el.h,
            },
            action,
            safe_area_pct,
          );
          (el.x, el.y, el.w, el.h) = (rect.x, rect.y, rect.w, rect.h);
        }
      }
    });
  }

  /// Moves a layer in the stacking order and renumbers `z`. Label `Reorder layer`.
  pub fn slide_reorder_layer(&mut self, element_id: &str, direction: ZOrderDirection) {
    if !self.slide_editable() {
      return;
    }
    self.commit_slide("Reorder layer", None, |snapshot| {
      snapshot.has_override = true;
      snapshot.elements = reorder_element_z(&snapshot.elements, element_id, direction);
    });
  }

  /// Copies a layer and selects the copy (`handleDuplicateLayer`). Label `Duplicate layer`.
  pub fn slide_duplicate_layer(&mut self, element_id: &str) {
    if !self.slide_editable() {
      return;
    }
    let result = duplicate_slide_element(&self.slide_draft.snapshot.elements, element_id);
    let Some(copy_id) = result.duplicated_id else {
      return;
    };
    self.commit_slide("Duplicate layer", Some(Some(copy_id)), |snapshot| {
      snapshot.has_override = true;
      snapshot.elements = result.elements;
    });
  }

  /// Locks or unlocks a layer. Label `Toggle layer lock`.
  pub fn slide_toggle_lock(&mut self, element_id: &str) {
    if !self.slide_editable() {
      return;
    }
    self.commit_slide("Toggle layer lock", None, |snapshot| {
      snapshot.has_override = true;
      snapshot.elements = toggle_element_lock(&snapshot.elements, element_id);
    });
  }

  /// Hides or shows a layer. Label `Toggle layer visibility`.
  pub fn slide_toggle_visibility(&mut self, element_id: &str) {
    if !self.slide_editable() {
      return;
    }
    self.commit_slide("Toggle layer visibility", None, |snapshot| {
      snapshot.has_override = true;
      snapshot.elements = toggle_element_visibility(&snapshot.elements, element_id);
    });
  }

  /// Deletes a layer; the last layer stays. When the deleted layer was selected the first remaining one is.
  /// Label `Delete layer`.
  pub fn slide_delete_layer(&mut self, element_id: &str) {
    if !self.slide_editable() || self.slide_draft.snapshot.elements.len() <= 1 {
      return;
    }
    let next_selected = if self.slide_draft.selected_id.as_deref() == Some(element_id) {
      self
        .slide_draft
        .snapshot
        .elements
        .iter()
        .find(|el| el.id != element_id)
        .map(|el| el.id.clone())
    } else {
      self.slide_draft.selected_id.clone()
    };
    self.commit_slide("Delete layer", Some(next_selected), |snapshot| {
      snapshot.has_override = true;
      snapshot.elements.retain(|el| el.id != element_id);
    });
  }

  /// Sets the slide text from the inspector's text area, one line per row (`split(/\r?\n/)`); does not touch
  /// `has_override`. Label `Edit slide text`.
  pub fn slide_change_text(&mut self, text: &str) {
    if !self.slide_editable() {
      return;
    }
    let lines: Vec<String> = text
      .split('\n')
      .map(|line| line.strip_suffix('\r').unwrap_or(line).to_string())
      .collect();
    self.commit_slide("Edit slide text", None, |snapshot| snapshot.lines = lines);
  }

  /// Saves the draft as the slide's override (React `handleSaveSlideOverride`): the layers when
  /// `has_override`, otherwise `elements: null`, and the lines.
  ///
  /// # Side Effects
  /// Saves the presentation through `be`; clears `is_dirty` when that worked.
  pub fn slide_save_override(&mut self, be: &dyn Backend) {
    if !self.slide_editable() {
      return;
    }
    let (Some(flat), Some(slug)) = (
      self.slide_editor_slide(),
      self.active_presentation.as_ref().map(|p| p.slug.clone()),
    ) else {
      return;
    };
    let snapshot = self.slide_draft.snapshot.clone();
    let patch = SlideOverridePatch {
      elements: if snapshot.has_override {
        ElementsPatch::Set(snapshot.elements)
      } else {
        ElementsPatch::Reset
      },
      lines: Some(snapshot.lines),
    };
    if self
      .save_presentation_slide_override(be, &slug, &flat.slide.id, &patch)
      .is_some()
    {
      self.slide_draft.is_dirty = false;
    }
  }

  /// The draft half of "Reset Slide to Template": when `slide_id` is the open slide, the draft takes the
  /// template's layers, keeps its lines and selects the first layer, with an undo entry `Reset slide to
  /// template`. Card 200's `reset_slide_to_template` calls it first.
  ///
  /// # Side Effects
  /// Replaces the draft; `is_dirty` keeps its value (React clears it only after the save, which this
  /// method cannot see).
  pub fn reset_slide_draft(&mut self, slide_id: &str) {
    if !self.slide_editable() {
      return;
    }
    if self
      .slide_editor_slide()
      .is_none_or(|flat| flat.slide.id != slide_id)
    {
      return;
    }
    let elements = self.slide_deck_template().elements;
    let first = elements.first().map(|el| el.id.clone());
    let was_dirty = self.slide_draft.is_dirty;
    self.commit_slide("Reset slide to template", Some(first), |snapshot| {
      snapshot.elements = elements;
      snapshot.has_override = false;
    });
    self.slide_draft.is_dirty = was_dirty;
  }

  /// Adds a blank slide after the open one, saves the presentation and opens the new slide
  /// (`handleAddPresentationSlide`).
  ///
  /// # Side Effects
  /// Saves the presentation through `be`; sets `editing_slide_id` when that worked.
  pub fn slide_add_presentation_slide(&mut self, be: &dyn Backend) {
    if self.library_lock.read_only {
      return;
    }
    let (Some(flat), Some(presentation)) =
      (self.slide_editor_slide(), self.active_presentation.clone())
    else {
      return;
    };
    let result = add_slide_to_presentation(&presentation, Some(&flat.slide.id));
    let saved =
      self.save_presentation_sections(be, &presentation.slug, result.presentation.sections);
    if saved.is_some() {
      self.editing_slide_id = Some(result.new_slide_id);
    }
  }

  /// Copies slide `slide_id`, saves the presentation and opens the copy (`handleDuplicatePresentationSlide`).
  ///
  /// # Side Effects
  /// Saves the presentation through `be`; sets `editing_slide_id` when that worked.
  pub fn slide_duplicate_presentation_slide(&mut self, be: &dyn Backend, slide_id: &str) {
    if self.library_lock.read_only {
      return;
    }
    let (Some(_), Some(presentation)) =
      (self.slide_editor_slide(), self.active_presentation.clone())
    else {
      return;
    };
    let result = duplicate_slide_in_presentation(&presentation, slide_id);
    let Some(copy_id) = result.duplicated_slide_id else {
      return;
    };
    let saved =
      self.save_presentation_sections(be, &presentation.slug, result.presentation.sections);
    if saved.is_some() {
      self.editing_slide_id = Some(copy_id);
    }
  }

  /// Asks before resetting a slide to its template (`requestResetSlideToTemplate`).
  pub fn request_reset_slide_to_template(&mut self, be: &dyn Backend, slide_id: &str) {
    let Some(active) = self.slide_editor_slide() else {
      return;
    };
    if self.library_lock.read_only {
      return;
    }
    let flat = build_flat_deck_slides(self.active_deck.as_ref());
    let number = flat
      .iter()
      .find(|item| item.slide.id == slide_id)
      .map_or(active.flat_index, |item| item.flat_index)
      + 1;
    let template_name = self.slide_deck_template().name;
    self.request_danger_confirm_and_run(
      be,
      DangerConfirmRequest {
        title: "Reset Slide to Template".to_string(),
        description: format!(
          "Do you really want to reset Slide {number} back to \"{template_name}\"?"
        ),
        detail: Some(
          "All custom layers, shapes, images, and geometry overrides on this slide will be cleared."
            .to_string(),
        ),
        confirm_label: "Reset Slide".to_string(),
        cancel_label: None,
        always_prompt: false,
        action: DangerAction::ResetSlideToTemplate {
          slide_id: slide_id.to_string(),
        },
      },
    );
  }

  /// Asks before deleting a slide of the presentation (`requestDeletePresentationSlide`); the last slide stays.
  pub fn request_delete_presentation_slide(&mut self, be: &dyn Backend, slide_id: &str) {
    let Some(active) = self.slide_editor_slide() else {
      return;
    };
    let flat = build_flat_deck_slides(self.active_deck.as_ref());
    if self.library_lock.read_only || flat.len() <= 1 {
      return;
    }
    let number = flat
      .iter()
      .find(|item| item.slide.id == slide_id)
      .map_or(active.flat_index, |item| item.flat_index)
      + 1;
    let title = self
      .active_presentation
      .as_ref()
      .map_or(String::new(), |p| p.title.clone());
    self.request_danger_confirm_and_run(
      be,
      DangerConfirmRequest {
        title: "Delete Slide".to_string(),
        description: format!(
          "Do you really want to permanently delete Slide {number} from \"{title}\"?"
        ),
        detail: Some(
          "This saves the updated presentation to disk and removes any custom layout on this slide."
            .to_string(),
        ),
        confirm_label: "Delete Slide".to_string(),
        cancel_label: None,
        always_prompt: false,
        action: DangerAction::DeletePresentationSlide {
          slide_id: slide_id.to_string(),
        },
      },
    );
  }
}
