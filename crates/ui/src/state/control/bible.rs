//! presenting_ui::state::control::bible -- Present scripture, Bible display settings, queue scripture to service, Bible import.
//! Layer: ui  Rank: 3 (pure state; `core` types and `core::ports` only; no Slint, services, or std::fs)
//! Invariant: matches React `control-store.ts` lines 2301-2413; optimistic settings patch on save error.

use presenting_core::bible::{BibleTranslationInfo, BibleVerse};
use presenting_core::error::AppResult;
use presenting_core::js_text::js_trim;
use presenting_core::ports::Backend;
use presenting_core::scripture::{
  VersesToDeckOptions, format_verse_range_ref, verses_to_deck_item,
};
use presenting_core::service::{ServiceBiblePayload, ServiceItem, ServiceItemKind};
use presenting_core::service_plan::insert_service_item_at;

use crate::state::output::PresentSlideOptions;
use crate::state::toasts::ToastTone;

use super::{ActiveBiblePassage, ControlState, PlaylistMutationOptions};

/// React `Partial<LibrarySettings>` for `versesPerSlide` / `showVerseNumbers` only.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct BibleDisplayPatch {
  /// Number of verses shown per slide.
  pub verses_per_slide: Option<u32>,
  /// Whether verse numbers are shown.
  pub show_verse_numbers: Option<bool>,
}

impl ControlState {
  /// Mark that a Bible import starts; `false` while another one runs or the library is read-only.
  pub fn begin_bible_import(&mut self) -> bool {
    if self.bible_import.is_some() || self.library_lock.read_only {
      return false;
    }
    self.bible_import = Some(0);
    true
  }

  /// Show how far the running import is; a late report after its end does nothing.
  pub fn handle_bible_import_progress(&mut self, percent: u8) {
    if let Some(shown) = &mut self.bible_import {
      *shown = percent;
    }
  }

  /// End the import with a toast; gives the id of the new translation.
  pub fn finish_bible_import(
    &mut self,
    be: &dyn Backend,
    result: AppResult<BibleTranslationInfo>,
  ) -> Option<String> {
    self.bible_import = None;
    match result {
      Ok(info) => {
        let detail = format!(
          "{} ({}) \u{b7} {} books",
          info.name, info.abbreviation, info.book_count
        );
        let toasts = &mut self.toasts;
        toasts.push_toast(ToastTone::Success, "Bible imported", Some(&detail));
        Some(info.id)
      }
      Err(err) => {
        let title = Some("Failed to import the Bible");
        self.toasts.report_app_error(be, &err, title, self.now_ms);
        None
      }
    }
  }

  /// Loads `verses` into a scripture deck and optionally presents the first slide (React `presentBibleVerses`).
  ///
  /// # Side Effects
  /// Clears active song/presentation/template-override state, replaces `active_deck`, and may present slide 0.
  pub fn present_bible_verses(
    &mut self,
    be: &dyn Backend,
    verses: &[BibleVerse],
    translation_id: &str,
    translation_abbr: &str,
    present_first: bool,
  ) {
    if verses.is_empty() {
      return;
    }
    let deck = verses_to_deck_item(
      verses,
      &VersesToDeckOptions {
        translation_id,
        translation_abbreviation: translation_abbr,
        verses_per_slide: self.settings.library.verses_per_slide,
        show_verse_numbers: self.settings.library.show_verse_numbers,
      },
    );
    let selected = deck
      .sections
      .first()
      .filter(|sec| !sec.slides.is_empty())
      .map(|_| 0);
    let status_message = format!("Loaded: {}", deck.title);

    self.active_song_slug = None;
    self.active_song = None;
    self.active_presentation_slug = None;
    self.active_presentation = None;
    self.active_bible_passage = Some(ActiveBiblePassage {
      translation_id: translation_id.to_string(),
      translation_abbreviation: translation_abbr.to_string(),
      verses: verses.to_vec(),
    });
    self.active_deck = Some(deck);
    self.active_template_override_id = None;
    self.active_slide_index = None;
    self.selected_slide_index = selected;
    self.status_message = status_message;

    if present_first {
      self.present_slide_at(be, 0, &PresentSlideOptions::default());
    }
  }

  /// Updates Bible display settings and rebuilds the active scripture deck (React `setBibleDisplaySettings`).
  ///
  /// # Side Effects
  /// Persists library settings via `be`, updates `active_deck`, and re-presents the clamped active slide if live.
  pub fn set_bible_display_settings(&mut self, be: &dyn Backend, patch: &BibleDisplayPatch) {
    let mut map = serde_json::Map::new();
    if let Some(verses_per_slide) = patch.verses_per_slide {
      map.insert(
        "versesPerSlide".to_string(),
        serde_json::json!(verses_per_slide),
      );
    }
    if let Some(show_verse_numbers) = patch.show_verse_numbers {
      map.insert(
        "showVerseNumbers".to_string(),
        serde_json::json!(show_verse_numbers),
      );
    }
    let patch_value = serde_json::Value::Object(map);

    if let Err(err) = self.settings.update_library_settings(be, &patch_value) {
      self.toasts.report_app_error(
        be,
        &err,
        Some("Failed to save Bible display settings"),
        self.now_ms,
      );
      return;
    }

    let Some(passage) = self.active_bible_passage.as_ref() else {
      return;
    };
    let deck = verses_to_deck_item(
      &passage.verses,
      &VersesToDeckOptions {
        translation_id: &passage.translation_id,
        translation_abbreviation: &passage.translation_abbreviation,
        verses_per_slide: self.settings.library.verses_per_slide,
        show_verse_numbers: self.settings.library.show_verse_numbers,
      },
    );
    let total: usize = deck.sections.iter().map(|sec| sec.slides.len()).sum();
    let prev_active = self.active_slide_index;
    let prev_selected = self.selected_slide_index;
    let next_selected = if total > 0 {
      Some(prev_selected.map_or(0, |s| s.min(total - 1)))
    } else {
      None
    };

    self.active_deck = Some(deck);
    self.selected_slide_index = next_selected;

    if let Some(active) = prev_active.filter(|_| total > 0) {
      self.present_slide_at(be, active.min(total - 1), &PresentSlideOptions::default());
    }
  }

  /// Adds `verses` as a `verse` item to the active Service Plan (React `queueBibleToService`).
  ///
  /// # Side Effects
  /// Creates a `"Sunday Service"` playlist if none is active, or mutates the active playlist with undo history.
  pub fn queue_bible_to_service(
    &mut self,
    be: &dyn Backend,
    verses: &[BibleVerse],
    translation_abbr: &str,
    translation_id: Option<&str>,
    insert_index: Option<usize>,
  ) {
    let ref_label = format_verse_range_ref(verses, Some(translation_abbr));
    if ref_label.is_empty() {
      return;
    }
    let raw_ref = format_verse_range_ref(verses, None);
    let resolved_translation_id = match translation_id {
      Some(id) => id.to_string(),
      None => {
        let trimmed = js_trim(translation_abbr).to_lowercase();
        if trimmed.is_empty() {
          "kjv".to_string()
        } else {
          trimmed
        }
      }
    };

    let verse_suffix = if verses.len() == 1 { "" } else { "s" };
    let item = ServiceItem {
      id: self.new_service_item_id(),
      kind: ServiceItemKind::Verse,
      title: raw_ref.clone(),
      subtitle: Some(format!(
        "{translation_abbr} \u{b7} {} verse{verse_suffix}",
        verses.len()
      )),
      bible_ref: Some(ServiceBiblePayload {
        translation_id: resolved_translation_id,
        translation_abbreviation: translation_abbr.to_string(),
        reference: raw_ref,
        verses: verses.to_vec(),
      }),
      ..ServiceItem::default()
    };

    let Some(target) = self.active_playlist.clone() else {
      let _ = self.create_playlist(be, "Sunday Service", &[item]);
      return;
    };
    let mut updated = target.clone();
    updated.items = insert_service_item_at(&target.items, item, insert_index);
    self.apply_playlist_mutation(
      be,
      &format!("Add {ref_label} to Service"),
      &target,
      updated,
      PlaylistMutationOptions {
        status_message: Some(format!("Added to service: {ref_label}")),
        ..PlaylistMutationOptions::default()
      },
    );
  }
}
