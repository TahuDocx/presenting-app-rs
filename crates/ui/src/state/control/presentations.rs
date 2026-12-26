//! presenting_ui::state::control::presentations -- Presentations library load, select, create and save.
//! Layer: ui  Rank: 3 (pure state; `core` types and `core::ports` only; no Slint, services, or std::fs)
//! Invariant: matches React `control-store.ts` lines 1232-1304; errors report via toasts.

use presenting_core::content::Presentation;
use presenting_core::library_types::{
  CreatePresentationInput, CreatePresentationSlideInput, SavePresentationInput,
};
use presenting_core::ports::Backend;
use presenting_core::presentations::{
  QuickSlideInput, build_quick_slide_content, presentation_to_deck_item,
};
use presenting_core::workspace::BottomBinTabId;

use crate::state::output::PresentSlideOptions;
use crate::state::toasts::ToastTone;

use super::ControlState;

impl ControlState {
  /// Loads the presentations library from `be` (React `loadPresentations`).
  ///
  /// # Side Effects
  /// Replaces `presentations` on success; pushes a warning toast when corrupt files were skipped, or an error toast on failure.
  pub fn load_presentations(&mut self, be: &dyn Backend) {
    match be.list_presentations() {
      Err(err) => {
        self
          .toasts
          .report_app_error(be, &err, Some("Failed to load presentations"), self.now_ms);
      }
      Ok(list) => {
        self.presentations = list.presentations;
        if list.corrupt_count > 0 {
          self.toasts.push_toast(
            ToastTone::Warning,
            &format!("{} presentation file(s) flagged", list.corrupt_count),
            Some("Corrupt presentation entries were skipped without blocking the library."),
          );
        }
      }
    }
  }

  /// Opens presentation `slug` from `be` into the active deck (React `selectPresentation`); `present_first` presents slide 0.
  ///
  /// # Side Effects
  /// Replaces the active deck and presentation state, pushes an error toast on failure, and may present slide 0.
  pub fn select_presentation(&mut self, be: &dyn Backend, slug: &str, present_first: bool) {
    let presentation = match be.read_presentation(slug) {
      Ok(presentation) => presentation,
      Err(err) => {
        self.toasts.report_app_error(
          be,
          &err,
          Some(format!("Failed to open presentation \"{slug}\"").as_str()),
          self.now_ms,
        );
        return;
      }
    };

    let deck = presentation_to_deck_item(&presentation);
    let first_slide_index = if deck.sections.iter().any(|sec| !sec.slides.is_empty()) {
      Some(0)
    } else {
      None
    };

    self.active_song_slug = None;
    self.active_song = None;
    self.active_presentation_slug = Some(presentation.slug.clone());
    self.status_message = format!("Loaded: {}", presentation.title);
    self.active_bible_passage = None;
    self.active_template_override_id = presentation.default_template.clone();
    self.active_slide_index = None;
    self.selected_slide_index = first_slide_index;
    self.active_deck = Some(deck);
    self.active_presentation = Some(presentation);

    if present_first {
      self.present_slide_at(be, 0, &PresentSlideOptions::default());
    }
  }

  /// Creates a presentation via `be`, then loads the library and opens it (React `createPresentation`).
  ///
  /// # Side Effects
  /// On success closes the new presentation modal and sets the status line; on failure pushes an error toast.
  ///
  /// # Errors
  /// Returns `None` when `be` rejects the create; the error is reported as a toast.
  pub fn create_presentation(
    &mut self,
    be: &dyn Backend,
    input: &CreatePresentationInput,
  ) -> Option<Presentation> {
    let created = match be.create_presentation(input) {
      Ok(created) => created,
      Err(err) => {
        self
          .toasts
          .report_app_error(be, &err, Some("Failed to create presentation"), self.now_ms);
        return None;
      }
    };

    self.load_presentations(be);
    self.select_presentation(be, &created.slug, false);
    self.new_presentation_modal_open = false;
    self.status_message = format!("Created presentation: {}", created.title);
    Some(created)
  }

  /// Saves a presentation via `be` and refreshes the library (React `savePresentation`).
  ///
  /// # Side Effects
  /// When the saved presentation is the active one, updates the active presentation, deck, template override and status.
  ///
  /// # Errors
  /// Returns `None` when `be` rejects the save; the error is reported as a toast.
  pub fn save_presentation(
    &mut self,
    be: &dyn Backend,
    input: &SavePresentationInput,
  ) -> Option<Presentation> {
    let saved = match be.save_presentation(input) {
      Ok(saved) => saved,
      Err(err) => {
        self
          .toasts
          .report_app_error(be, &err, Some("Failed to save presentation"), self.now_ms);
        return None;
      }
    };

    self.load_presentations(be);
    if self.active_presentation_slug.as_deref() == Some(saved.slug.as_str()) {
      self.active_presentation = Some(saved.clone());
      self.active_deck = Some(presentation_to_deck_item(&saved));
      self.active_template_override_id = saved.default_template.clone();
      self.status_message = format!("Saved presentation: {}", saved.title);
    }
    Some(saved)
  }

  /// Duplicates presentation `slug` via `be` and refreshes the library (React `duplicatePresentation`).
  ///
  /// # Side Effects
  /// Sets the status line to `Duplicated: <title>`; on failure pushes an error toast.
  pub fn duplicate_presentation(&mut self, be: &dyn Backend, slug: &str) {
    match be.duplicate_presentation(slug) {
      Err(err) => {
        self.toasts.report_app_error(
          be,
          &err,
          Some("Failed to duplicate presentation"),
          self.now_ms,
        );
      }
      Ok(copy) => {
        self.load_presentations(be);
        self.status_message = format!("Duplicated: {}", copy.title);
      }
    }
  }

  /// Deletes presentation `slug` via `be` (React `deletePresentation`).
  ///
  /// # Side Effects
  /// Clears the active presentation, deck and slide indexes when `slug` was active; refreshes the library; on failure pushes an error toast.
  pub fn delete_presentation(&mut self, be: &dyn Backend, slug: &str) {
    if let Err(err) = be.delete_presentation(slug) {
      self
        .toasts
        .report_app_error(be, &err, Some("Failed to delete presentation"), self.now_ms);
      return;
    }

    let was_active = self.active_presentation_slug.as_deref() == Some(slug);
    self.load_presentations(be);
    if was_active {
      self.active_presentation_slug = None;
      self.active_presentation = None;
      self.active_deck = None;
      self.active_slide_index = None;
      self.selected_slide_index = None;
    }
    self.status_message = "Deleted presentation".to_string();
  }

  /// Saves the collections of presentation `slug` via `be` (React `setPresentationCollections`).
  ///
  /// # Side Effects
  /// Updates the matching summary and, when active, the active presentation; on failure pushes an error toast.
  pub fn set_presentation_collections(
    &mut self,
    be: &dyn Backend,
    slug: &str,
    collections: &[String],
  ) {
    let saved = match be.set_presentation_collections(slug, collections) {
      Ok(saved) => saved,
      Err(err) => {
        self.toasts.report_app_error(
          be,
          &err,
          Some("Failed to save presentation collections"),
          self.now_ms,
        );
        return;
      }
    };

    for item in self
      .presentations
      .iter_mut()
      .filter(|item| item.slug == slug)
    {
      item.collections = saved.collections.clone();
    }
    if self.active_presentation_slug.as_deref() == Some(slug) {
      self.active_presentation = Some(saved);
    }
  }

  /// Reveals presentation `slug`'s folder in the OS shell (React `revealPresentation`).
  ///
  /// # Side Effects
  /// On failure pushes an error toast.
  pub fn reveal_presentation(&mut self, be: &dyn Backend, slug: &str) {
    if let Err(err) = be.reveal_presentation(slug) {
      self.toasts.report_app_error(
        be,
        &err,
        Some("Failed to reveal presentation folder"),
        self.now_ms,
      );
    }
  }

  /// Converts song `song_slug` to a presentation via `be` and opens it (React `convertSongToPresentation`).
  ///
  /// # Side Effects
  /// Reloads the library, selects the new presentation, switches the bottom tab and sets the status line.
  ///
  /// # Errors
  /// Returns `None` when `be` rejects the conversion; the error is reported as a toast.
  pub fn convert_song_to_presentation(
    &mut self,
    be: &dyn Backend,
    song_slug: &str,
  ) -> Option<Presentation> {
    let created = match be.convert_song_to_presentation(song_slug) {
      Ok(created) => created,
      Err(err) => {
        self.toasts.report_app_error(
          be,
          &err,
          Some("Failed to convert song to presentation"),
          self.now_ms,
        );
        return None;
      }
    };

    self.load_presentations(be);
    self.select_presentation(be, &created.slug, false);
    self.set_bottom_tab(be, BottomBinTabId::Presentations);
    self.status_message = format!("Converted to presentation: {}", created.title);
    Some(created)
  }

  /// Opens the new presentation modal (React `openNewPresentationModal`).
  pub fn open_new_presentation_modal(&mut self) {
    self.new_presentation_modal_open = true;
  }

  /// Closes the new presentation modal (React `closeNewPresentationModal`).
  pub fn close_new_presentation_modal(&mut self) {
    self.new_presentation_modal_open = false;
  }

  /// Opens the quick slide modal (React `openQuickSlideModal`).
  pub fn open_quick_slide_modal(&mut self) {
    self.quick_slide_open = true;
  }

  /// Closes the quick slide modal (React `closeQuickSlideModal`).
  pub fn close_quick_slide_modal(&mut self) {
    self.quick_slide_open = false;
  }

  /// Presents a Quick Slide built from `title` and `body` (React `presentQuickSlide`).
  ///
  /// # Side Effects
  /// Does nothing when the built content has no lines. Otherwise presents the slide on the output
  /// (release clear), closes the quick slide modal and sets the status line.
  pub fn present_quick_slide(
    &mut self,
    be: &dyn Backend,
    title: &str,
    body: &str,
    template_id: Option<&str>,
  ) {
    let content = build_quick_slide_content(
      &QuickSlideInput { title, body },
      u64::try_from(self.now_ms).unwrap_or(0),
    );
    if content.lines.is_empty() {
      return;
    }
    let status = format!(
      "Quick Slide live: {}",
      content.title.as_deref().unwrap_or("Untitled")
    );
    let resolved_template = match template_id.filter(|id| !id.is_empty()) {
      Some(id) => self.templates.iter().find(|tpl| tpl.id == id).cloned(),
      None => {
        let default_id = &self.settings.library.default_templates.presentation;
        self
          .templates
          .iter()
          .find(|tpl| &tpl.id == default_id)
          .cloned()
      }
    };
    let options = PresentSlideOptions {
      release_clear: true,
      template: resolved_template,
      ..PresentSlideOptions::default()
    };
    self.output.present_slide(be, content, None, &options);
    self.quick_slide_open = false;
    self.status_message = status;
  }

  /// Saves a Quick Slide as a new presentation (React `saveQuickSlideAsPresentation`).
  ///
  /// # Side Effects
  /// Creates the presentation via `be` and closes the quick slide modal when the create succeeds.
  ///
  /// # Errors
  /// Returns `None` when the content is empty or `be` rejects the create; the error is reported as a toast.
  pub fn save_quick_slide_as_presentation(
    &mut self,
    be: &dyn Backend,
    title: &str,
    body: &str,
    template_id: Option<&str>,
  ) -> Option<Presentation> {
    let content = build_quick_slide_content(
      &QuickSlideInput { title, body },
      u64::try_from(self.now_ms).unwrap_or(0),
    );
    if content.lines.is_empty() {
      return None;
    }
    let non_empty = |text: &str| (!text.is_empty()).then(|| text.to_string());
    let input = CreatePresentationInput {
      title: content
        .title
        .clone()
        .filter(|text| !text.is_empty())
        .unwrap_or_else(|| "Quick Slide".to_string()),
      tags: Some(vec!["Quick Slide".to_string()]),
      collections: None,
      default_template: template_id.filter(|id| !id.is_empty()).map(str::to_string),
      slides: Some(vec![CreatePresentationSlideInput {
        section_label: Some("Quick Slide".to_string()),
        title: non_empty(title.trim()),
        body: non_empty(body.trim()),
      }]),
    };
    let created = self.create_presentation(be, &input);
    if created.is_some() {
      self.quick_slide_open = false;
    }
    created
  }
}
