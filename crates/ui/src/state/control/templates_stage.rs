//! presenting_ui::state::control::templates_stage -- Templates and stage layouts loading and selection.
//! Layer: ui  Rank: 3 (pure state; `core` types and `core::ports` only; no Slint, services, or std::fs)
//! Invariant: matches React `control-store.ts` lines 3062-3119; errors report via toasts.

use presenting_core::blank_drafts::{create_blank_stage_layout, create_blank_template};
use presenting_core::content::{DeckItemKind, Presentation, Section};
use presenting_core::error::{AppError, AppErrorCode};
use presenting_core::group_colors::build_flat_deck_slides;
use presenting_core::js_text::js_trim;
use presenting_core::library_types::CorruptFileSummary;
use presenting_core::library_types::SavePresentationInput;
use presenting_core::ports::Backend;
use presenting_core::slide_elements::{SlideOverridePatch, apply_slide_override_to_presentation};
use presenting_core::types::{StageLayout, Template, default_stage_layout, default_template};
use presenting_core::workspace::{EditModeTarget, StudioMode, TemplateContentType};
use serde_json::json;

use crate::state::toasts::ToastTone;

use super::ControlState;

impl ControlState {
  fn push_corrupt_warning(&mut self, kind: &str, corrupt: &[CorruptFileSummary]) {
    if corrupt.is_empty() {
      return;
    }
    let names = corrupt
      .iter()
      .map(|c| c.file_name.as_str())
      .collect::<Vec<_>>()
      .join(", ");
    self.toasts.push_toast(
      ToastTone::Warning,
      &format!("{} corrupt {kind} file(s) skipped", corrupt.len()),
      Some(&names),
    );
  }

  /// Loads templates from `be`, keeping `editing_template_id` or falling back to the first item (React `loadTemplates`).
  ///
  /// # Side Effects
  /// Updates `templates`, `editing_template_id`, pushes a warning toast for corrupt files, and syncs live output template if matched.
  pub fn load_templates(&mut self, be: &dyn Backend) {
    let list = match be.list_templates() {
      Ok(list) => list,
      Err(err) => {
        self
          .toasts
          .report_app_error(be, &err, Some("Failed to load templates"), self.now_ms);
        return;
      }
    };

    let templates = if list.templates.is_empty() {
      vec![default_template()]
    } else {
      list.templates
    };
    let next_edit = if templates.iter().any(|t| t.id == self.editing_template_id) {
      self.editing_template_id.clone()
    } else if let Some(first) = templates.first() {
      first.id.clone()
    } else {
      String::new()
    };
    self.templates = templates;
    self.editing_template_id = next_edit;

    self.push_corrupt_warning("template", &list.corrupt);

    let live_id = self.output.output_state.template.id.as_str();
    if let Some(updated_live) = self.templates.iter().find(|t| t.id == live_id).cloned() {
      self.output.set_template(be, updated_live);
    }
  }

  /// Loads stage layouts from `be` and pushes the active layout to live output (React `loadStageLayouts`).
  ///
  /// # Side Effects
  /// Updates `stage_layouts`, `active_stage_layout_id`, `output.stage_layout`, and pushes a warning toast for corrupt files.
  pub fn load_stage_layouts(&mut self, be: &dyn Backend) {
    let list = match be.list_stage_layouts() {
      Ok(list) => list,
      Err(err) => {
        self
          .toasts
          .report_app_error(be, &err, Some("Failed to load stage layouts"), self.now_ms);
        return;
      }
    };

    let layouts = if list.layouts.is_empty() {
      vec![default_stage_layout()]
    } else {
      list.layouts
    };
    if let Some(active) = layouts
      .iter()
      .find(|item| item.id == self.active_stage_layout_id)
      .or_else(|| layouts.first())
      .cloned()
    {
      self.active_stage_layout_id.clone_from(&active.id);
      self.stage_layouts = layouts;
      self.output.set_stage_layout(be, active);
    }

    self.push_corrupt_warning("stage layout", &list.corrupt);
  }

  /// Selects stage layout `layout_id` and pushes it to live output (React `selectStageLayout`).
  ///
  /// # Side Effects
  /// Updates `active_stage_layout_id`, `status_message`, and `output.stage_layout` when `layout_id` exists.
  pub fn select_stage_layout(&mut self, be: &dyn Backend, layout_id: &str) {
    let Some(found) = self
      .stage_layouts
      .iter()
      .find(|item| item.id == layout_id)
      .cloned()
    else {
      return;
    };
    self.active_stage_layout_id.clone_from(&found.id);
    self.status_message = format!("Stage layout: {}", found.name);
    self.output.set_stage_layout(be, found);
  }

  /// Ids of the flat slides of the active presentation deck; empty for other deck kinds.
  fn flat_slide_ids(&self) -> Vec<String> {
    if !self
      .active_deck
      .as_ref()
      .is_some_and(|deck| deck.kind == DeckItemKind::Presentation)
    {
      return Vec::new();
    }
    build_flat_deck_slides(self.active_deck.as_ref())
      .into_iter()
      .map(|item| item.slide.id)
      .collect()
  }

  /// Id of the selected flat slide when the selection index is in range.
  fn selected_flat_slide_id(&self, flat: &[String]) -> Option<String> {
    self
      .selected_slide_index
      .and_then(|idx| flat.get(idx))
      .cloned()
  }

  /// Sets the template id shown in Edit mode (React `setEditingTemplateId`).
  pub fn set_editing_template_id(&mut self, template_id: &str) {
    self.editing_template_id = template_id.to_string();
  }

  /// Sets which element Edit mode targets (React `setEditModeTarget`).
  pub fn set_edit_mode_target(&mut self, target: EditModeTarget) {
    if target == EditModeTarget::Slide {
      let flat = self.flat_slide_ids();
      let keep = self
        .editing_slide_id
        .as_ref()
        .is_some_and(|id| flat.contains(id));
      if !keep {
        self.editing_slide_id = self
          .selected_flat_slide_id(&flat)
          .or_else(|| flat.first().cloned());
      }
    }
    self.edit_mode_target = target;
  }

  /// Sets the slide id shown in the slide editor (React `setEditingSlideId`).
  pub fn set_editing_slide_id(&mut self, slide_id: Option<&str>) {
    self.editing_slide_id = slide_id.map(str::to_string);
  }

  /// Opens a template in Edit mode (React `openTemplateInEditMode`).
  pub fn open_template_in_edit_mode(&mut self, template_id: &str) {
    self.editing_template_id = template_id.to_string();
    self.edit_mode_target = EditModeTarget::Template;
    self.mode = StudioMode::Edit;
  }

  /// Opens the slide editor for a presentation slide (React `openSlideEditor`).
  ///
  /// # Side Effects
  /// Loads `presentation_slug` first when it differs from the open presentation; a load failure is only a toast.
  pub fn open_slide_editor(
    &mut self,
    be: &dyn Backend,
    presentation_slug: Option<&str>,
    slide_id: Option<&str>,
  ) {
    if let Some(slug) = presentation_slug.filter(|s| !s.is_empty())
      && self.active_presentation_slug.as_deref() != Some(slug)
    {
      self.select_presentation(be, slug, false);
    }
    let flat = self.flat_slide_ids();
    let resolved = slide_id
      .filter(|id| !id.is_empty() && flat.iter().any(|s| s.as_str() == *id))
      .map(str::to_string)
      .or_else(|| self.selected_flat_slide_id(&flat))
      .or_else(|| flat.first().cloned());
    self.edit_mode_target = EditModeTarget::Slide;
    self.editing_slide_id = resolved;
    self.mode = StudioMode::Edit;
  }

  /// Creates a blank template named `name` (React `createTemplate`).
  pub fn create_template(&mut self, be: &dyn Backend, name: Option<&str>) -> Option<Template> {
    let trimmed = js_trim(name.unwrap_or(""));
    let name = if trimmed.is_empty() {
      "New Template"
    } else {
      trimmed
    };
    let draft = create_blank_template(name);
    let created = match be.save_template(&draft) {
      Ok(created) => created,
      Err(err) => {
        self
          .toasts
          .report_app_error(be, &err, Some("Failed to create template"), self.now_ms);
        return None;
      }
    };
    self.templates.retain(|t| t.id != created.id);
    self.templates.push(created.clone());
    self.editing_template_id = created.id.clone();
    self.edit_mode_target = EditModeTarget::Template;
    self.mode = StudioMode::Edit;
    self.status_message = format!("Created template: {}", created.name);
    Some(created)
  }

  /// Saves `template` and replaces or appends it in the list (React `saveTemplate`).
  pub fn save_template(&mut self, be: &dyn Backend, template: &Template) -> Option<Template> {
    let saved = match be.save_template(template) {
      Ok(saved) => saved,
      Err(err) => {
        self
          .toasts
          .report_app_error(be, &err, Some("Failed to save template"), self.now_ms);
        return None;
      }
    };
    if let Some(slot) = self.templates.iter_mut().find(|t| t.id == saved.id) {
      *slot = saved.clone();
    } else {
      self.templates.push(saved.clone());
    }
    self.editing_template_id = saved.id.clone();
    self.status_message = format!("Saved template: {}", saved.name);
    if self.output.output_state.template.id == saved.id {
      self.output.set_template(be, saved.clone());
    }
    Some(saved)
  }

  /// Duplicates template `template_id` and opens the copy (React `duplicateTemplate`).
  pub fn duplicate_template(&mut self, be: &dyn Backend, template_id: &str) -> Option<Template> {
    let copy = match be.duplicate_template(template_id) {
      Ok(copy) => copy,
      Err(err) => {
        self
          .toasts
          .report_app_error(be, &err, Some("Failed to duplicate template"), self.now_ms);
        return None;
      }
    };
    self.templates.retain(|t| t.id != copy.id);
    self.templates.push(copy.clone());
    self.editing_template_id = copy.id.clone();
    self.status_message = format!("Duplicated template: {}", copy.name);
    Some(copy)
  }

  /// Deletes template `template_id` (React `deleteTemplate`).
  pub fn delete_template(&mut self, be: &dyn Backend, template_id: &str) -> bool {
    if let Err(err) = be.delete_template(template_id) {
      self
        .toasts
        .report_app_error(be, &err, Some("Failed to delete template"), self.now_ms);
      return false;
    }
    let remaining: Vec<Template> = self
      .templates
      .iter()
      .filter(|t| t.id != template_id)
      .cloned()
      .collect();
    let safe_list = if remaining.is_empty() {
      vec![default_template()]
    } else {
      remaining
    };
    if self.editing_template_id == template_id {
      self.editing_template_id = safe_list[0].id.clone();
    }
    if self.active_template_override_id.as_deref() == Some(template_id) {
      self.active_template_override_id = None;
    }
    self.templates = safe_list;
    self.status_message = "Deleted template".to_string();
    true
  }

  /// Creates a blank stage layout named `name` (React `createStageLayout`).
  pub fn create_stage_layout(
    &mut self,
    be: &dyn Backend,
    name: Option<&str>,
  ) -> Option<StageLayout> {
    let trimmed = js_trim(name.unwrap_or(""));
    let name = if trimmed.is_empty() {
      "Custom Stage"
    } else {
      trimmed
    };
    let draft = create_blank_stage_layout(name, self.now_ms);
    let created = match be.save_stage_layout(&draft) {
      Ok(created) => created,
      Err(err) => {
        self
          .toasts
          .report_app_error(be, &err, Some("Failed to create stage layout"), self.now_ms);
        return None;
      }
    };
    self.stage_layouts.retain(|l| l.id != created.id);
    self.stage_layouts.push(created.clone());
    self.active_stage_layout_id.clone_from(&created.id);
    self.status_message = format!("Created stage layout: {}", created.name);
    self.output.set_stage_layout(be, created.clone());
    Some(created)
  }

  /// Saves `layout` and replaces or appends it (React `saveStageLayout`).
  pub fn save_stage_layout(
    &mut self,
    be: &dyn Backend,
    layout: &StageLayout,
  ) -> Option<StageLayout> {
    let saved = match be.save_stage_layout(layout) {
      Ok(saved) => saved,
      Err(err) => {
        self
          .toasts
          .report_app_error(be, &err, Some("Failed to save stage layout"), self.now_ms);
        return None;
      }
    };
    if let Some(slot) = self.stage_layouts.iter_mut().find(|l| l.id == saved.id) {
      *slot = saved.clone();
    } else {
      self.stage_layouts.push(saved.clone());
    }
    self.active_stage_layout_id.clone_from(&saved.id);
    self.status_message = format!("Saved stage layout: {}", saved.name);
    self.output.set_stage_layout(be, saved.clone());
    Some(saved)
  }

  /// Duplicates stage layout `layout_id` (React `duplicateStageLayout`).
  pub fn duplicate_stage_layout(
    &mut self,
    be: &dyn Backend,
    layout_id: &str,
  ) -> Option<StageLayout> {
    let copy = match be.duplicate_stage_layout(layout_id) {
      Ok(copy) => copy,
      Err(err) => {
        self.toasts.report_app_error(
          be,
          &err,
          Some("Failed to duplicate stage layout"),
          self.now_ms,
        );
        return None;
      }
    };
    self.stage_layouts.retain(|l| l.id != copy.id);
    self.stage_layouts.push(copy.clone());
    self.active_stage_layout_id.clone_from(&copy.id);
    self.status_message = format!("Duplicated stage layout: {}", copy.name);
    self.output.set_stage_layout(be, copy.clone());
    Some(copy)
  }

  /// Deletes stage layout `layout_id` (React `deleteStageLayout`).
  pub fn delete_stage_layout(&mut self, be: &dyn Backend, layout_id: &str) -> bool {
    if let Err(err) = be.delete_stage_layout(layout_id) {
      self
        .toasts
        .report_app_error(be, &err, Some("Failed to delete stage layout"), self.now_ms);
      return false;
    }
    let remaining: Vec<StageLayout> = self
      .stage_layouts
      .iter()
      .filter(|l| l.id != layout_id)
      .cloned()
      .collect();
    let safe_list = if remaining.is_empty() {
      vec![default_stage_layout()]
    } else {
      remaining
    };
    let next_active = if self.active_stage_layout_id == layout_id {
      safe_list[0].clone()
    } else {
      safe_list
        .iter()
        .find(|l| l.id == self.active_stage_layout_id)
        .unwrap_or(&safe_list[0])
        .clone()
    };
    self.stage_layouts = safe_list;
    self.active_stage_layout_id.clone_from(&next_active.id);
    self.status_message = "Deleted stage layout".to_string();
    self.output.set_stage_layout(be, next_active);
    true
  }

  /// Applies template `template_id` to live output (React `applyTemplateToLive`).
  pub fn apply_template_to_live(&mut self, be: &dyn Backend, template_id: &str) {
    let Some(found) = self.templates.iter().find(|t| t.id == template_id).cloned() else {
      return;
    };
    self.active_template_override_id = Some(found.id.clone());
    self.status_message = format!("Applied template: {}", found.name);
    self.output.set_template(be, found);
  }

  /// Presentation `slug` from the open one or from `be`; a missing one is reported as a toast.
  fn presentation_for_save(
    &mut self,
    be: &dyn Backend,
    slug: &str,
    fallback: &str,
  ) -> Option<Presentation> {
    let current = match &self.active_presentation {
      Some(active) if active.slug == slug => Some(active.clone()),
      _ => be.read_presentation(slug).ok(),
    };
    if current.is_none() {
      let err = AppError::new(
        AppErrorCode::NotFound,
        format!("Presentation \"{slug}\" not found."),
      );
      self
        .toasts
        .report_app_error(be, &err, Some(fallback), self.now_ms);
    }
    current
  }

  /// Saves a slide override of presentation `slug` (React `savePresentationSlideOverride`).
  ///
  /// # Side Effects
  /// Reads the presentation when it is not the open one, saves it, and toasts on failure.
  pub fn save_presentation_slide_override(
    &mut self,
    be: &dyn Backend,
    slug: &str,
    slide_id: &str,
    patch: &SlideOverridePatch,
  ) -> Option<Presentation> {
    let current = self.presentation_for_save(be, slug, "Failed to save slide override")?;
    let updated = apply_slide_override_to_presentation(&current, slide_id, patch);
    self.save_presentation(
      be,
      &SavePresentationInput {
        slug: updated.slug,
        title: updated.title,
        tags: updated.tags,
        collections: updated.collections,
        default_template: updated.default_template,
        sections: updated.sections,
      },
    )
  }

  /// Replaces the sections of presentation `slug` (React `savePresentationSections`).
  ///
  /// # Side Effects
  /// Reads the presentation when it is not the open one, saves it, and toasts on failure.
  pub fn save_presentation_sections(
    &mut self,
    be: &dyn Backend,
    slug: &str,
    sections: Vec<Section>,
  ) -> Option<Presentation> {
    let current = self.presentation_for_save(be, slug, "Failed to update presentation slides")?;
    self.save_presentation(
      be,
      &SavePresentationInput {
        slug: current.slug,
        title: current.title,
        tags: current.tags,
        collections: current.collections,
        default_template: current.default_template,
        sections,
      },
    )
  }

  /// Sets the default template for `content_type` (React `setDefaultTemplate`).
  ///
  /// # Side Effects
  /// Saves library settings; sets the status message, or toasts on failure.
  pub fn set_default_template(
    &mut self,
    be: &dyn Backend,
    content_type: TemplateContentType,
    template_id: &str,
  ) {
    let key = match content_type {
      TemplateContentType::Song => "song",
      TemplateContentType::Scripture => "scripture",
      TemplateContentType::Presentation => "presentation",
      TemplateContentType::MediaText => "mediaText",
    };
    let mut defaults =
      serde_json::to_value(&self.settings.library.default_templates).unwrap_or_else(|_| json!({}));
    defaults[key] = json!(template_id);
    match self
      .settings
      .update_library_settings(be, &json!({ "defaultTemplates": defaults }))
    {
      Err(err) => {
        self.toasts.report_app_error(
          be,
          &err,
          Some("Failed to save default template"),
          self.now_ms,
        );
      }
      Ok(_) => self.status_message = format!("Set default {key} template"),
    }
  }

  /// Sets the title-safe area percentage (React `setSafeAreaPct`).
  ///
  /// # Side Effects
  /// Saves machine settings, then updates live output; toasts on failure.
  pub fn set_safe_area_pct(&mut self, be: &dyn Backend, safe_area_pct: f64) {
    let finite = if safe_area_pct.is_finite() {
      safe_area_pct
    } else {
      0.0
    };
    let clamped = finite.clamp(0.0, 15.0);
    match self
      .settings
      .update_machine_settings(be, &json!({ "safeAreaPct": clamped }))
    {
      Err(err) => {
        self.toasts.report_app_error(
          be,
          &err,
          Some("Failed to save title-safe area"),
          self.now_ms,
        );
      }
      Ok(_) => self.output.set_safe_area_pct(be, clamped),
    }
  }
}
