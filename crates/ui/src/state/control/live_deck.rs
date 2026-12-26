//! presenting_ui::state::control::live_deck -- set the active deck and present a slide live (React `setActiveDeck`, `presentSlideAt`).
//! Layer: ui  Rank: 3 (pure state; `core` types and `core::ports` only; no Slint, services, or std::fs)
//! Invariant: matches React `control-store.ts` lines 2593-2697 and `stage-helpers.ts` 79-116; a locked output only moves the selection.

use std::collections::BTreeMap;

use presenting_core::content::{DeckItem, DeckItemKind};
use presenting_core::group_colors::{
  FlatDeckSlide, TransportDecision, TransportDirection, build_flat_deck_slides,
  build_output_deck_arrangement, build_output_deck_sections, compute_next_slide_action,
};
use presenting_core::ports::Backend;
use presenting_core::service::ServiceItem;
use presenting_core::service_plan::find_next_presentable_service_item;
use presenting_core::settings::CrossItemNext;
use presenting_core::types::{SlideContent, Template};

use crate::state::output::{ClearLayerTarget, PresentSlideOptions};

use super::{ControlState, LiveSlide};

impl ControlState {
  /// Sets the active deck and clears the song, presentation, Bible and template-override state (React `setActiveDeck`).
  pub fn set_active_deck(&mut self, deck: Option<DeckItem>) {
    let selected = deck.as_ref().filter(|d| !d.sections.is_empty()).map(|_| 0);
    self.active_song_slug = None;
    self.active_song = None;
    self.active_presentation_slug = None;
    self.active_presentation = None;
    self.active_bible_passage = None;
    self.active_template_override_id = None;
    self.active_slide_index = None;
    self.selected_slide_index = selected;
    self.active_deck = deck;
  }

  /// The chosen template of the active deck, else the default one for its kind; `None` when the
  /// library does not have it.
  fn preferred_template(&self) -> Option<&Template> {
    let defaults = &self.settings.library.default_templates;
    let default_id = match self.active_deck.as_ref().map(|deck| &deck.kind) {
      Some(DeckItemKind::Bible) => &defaults.scripture,
      Some(DeckItemKind::Presentation) => &defaults.presentation,
      _ => &defaults.song,
    };
    let chosen = self.active_template_override_id.as_ref();
    let id = chosen.unwrap_or(default_id);
    self.templates.iter().find(|template| template.id == *id)
  }

  /// The template the slide grid shows the active deck with (React `SlidesPanel`).
  #[must_use]
  pub fn deck_template(&self) -> &Template {
    let live = &self.output.output_state.template;
    self.preferred_template().unwrap_or(live)
  }

  /// Presents flat slide `index` of the active deck (React `presentSlideAt`).
  ///
  /// # Side Effects
  /// Broadcasts the output state through `be`, updates `live_slide`, and marks the live song presented once.
  pub fn present_slide_at(
    &mut self,
    be: &dyn Backend,
    index: usize,
    options: &PresentSlideOptions,
  ) {
    let slides = build_flat_deck_slides(self.active_deck.as_ref());
    if index >= slides.len() {
      return;
    }
    if self.output_locked {
      self.selected_slide_index = Some(index);
      self.status_message = "Output locked \u{2014} unlock to change live slide".to_string();
      return;
    }

    let next_service_item = self.active_playlist.as_ref().and_then(|playlist| {
      find_next_presentable_service_item(&playlist.items, self.active_service_item_id.as_deref())
    });
    let (next_preview, next_item_title) = build_cross_item_next_preview(
      &slides,
      index,
      self.settings.library.cross_item_next,
      next_service_item,
    );

    let resolved_template = options
      .template
      .clone()
      .or_else(|| self.preferred_template().cloned());

    self.active_slide_index = Some(index);
    self.selected_slide_index = Some(index);
    self.status_message = format!("Live: Slide {}/{}", index + 1, slides.len());

    let deck_sections =
      build_output_deck_sections(self.active_deck.as_ref(), &self.section_types, Some(index));
    let deck_arrangement = match (self.active_deck.as_ref(), self.active_song.as_ref()) {
      (Some(deck), Some(song))
        if matches!(deck.kind, DeckItemKind::Song) && deck.id == song.slug =>
      {
        build_output_deck_arrangement(Some(song), &self.section_types, self.library_lock.read_only)
      }
      _ => None,
    };

    let merged = PresentSlideOptions {
      template: resolved_template,
      next_item_title,
      deck_sections: Some(deck_sections),
      deck_arrangement: Some(deck_arrangement),
      ..options.clone()
    };
    let target_content = slides[index].content.clone();
    self
      .output
      .present_slide(be, target_content, next_preview, &merged);

    let live_song_slug = self.active_song_slug.clone();
    self.live_slide = self
      .active_deck
      .as_ref()
      .filter(|deck| !deck.id.is_empty())
      .map(|deck| LiveSlide {
        deck_id: deck.id.clone(),
        song_slug: live_song_slug.clone(),
        index,
      });

    if let Some(slug) = live_song_slug
      && self.last_marked_song_slug.as_deref() != Some(slug.as_str())
    {
      self.last_marked_song_slug = Some(slug.clone());
      if let Ok(song) = be.mark_song_presented(&slug) {
        for item in &mut self.songs {
          if item.slug == slug {
            item.last_presented_at = song.last_presented_at.clone();
          }
        }
      }
    }
  }

  /// Steps through the active deck in `direction` (React `stepSlide`).
  pub fn step_slide(&mut self, be: &dyn Backend, direction: TransportDirection) {
    if self.output_locked {
      self.status_message = "Output locked \u{2014} unlock to advance".to_string();
      return;
    }

    // While a service video is live, Next/Prev never touch it; only Next Group moves on to the next item.
    if self
      .output
      .output_state
      .video_playback
      .as_ref()
      .is_some_and(Option::is_some)
    {
      if direction == TransportDirection::NextGroup {
        self.video_advance_item(be);
      } else {
        self.status_message =
          "Video playing \u{2014} use the player controls (Space, \u{2190}/\u{2192})".to_string();
      }
      return;
    }

    let slides = build_flat_deck_slides(self.active_deck.as_ref());
    let current = self.active_slide_index.and_then(|i| i64::try_from(i).ok());
    let decision = compute_next_slide_action(
      &slides,
      current,
      direction,
      self.settings.library.end_of_deck_action,
    );

    match decision {
      TransportDecision::Present { target_index } => {
        self.present_slide_at(be, target_index, &PresentSlideOptions::default());
      }
      TransportDecision::Clear => {
        self.output.clear_layer(be, ClearLayerTarget::Content);
        self.active_slide_index = None;
        self.live_slide = None;
        self.status_message = "End of deck (cleared)".to_string();
      }
      TransportDecision::AdvanceItem => {
        let next_item = self
          .active_playlist
          .as_ref()
          .and_then(|playlist| {
            find_next_presentable_service_item(
              &playlist.items,
              self.active_service_item_id.as_deref(),
            )
          })
          .map(|item| (item.id.clone(), item.title.clone()));
        if let Some((id, title)) = next_item {
          self.status_message = format!("Advanced to: {title}");
          self.select_service_item(be, &id, true);
        } else {
          self.status_message = "End of service playlist".to_string();
        }
      }
      TransportDecision::Stop => {
        self.status_message = if direction == TransportDirection::Prev {
          "At first slide".to_string()
        } else {
          "End of deck".to_string()
        };
      }
    }
  }

  /// Jumps to the first slide of `section_id` in the active deck (React `jumpToSection`).
  pub fn jump_to_section(&mut self, be: &dyn Backend, section_id: &str) {
    let slides = build_flat_deck_slides(self.active_deck.as_ref());
    if let Some(target) = slides
      .into_iter()
      .find(|item| item.section_id == section_id)
    {
      self.present_slide_at(be, target.flat_index, &PresentSlideOptions::default());
    }
  }

  /// Changes the type of section `section_id` in the active deck and, for a saved song, persists it (React `setSectionType`).
  ///
  /// # Side Effects
  /// Updates the active song's `section_types` and calls `set_song_section_type` when the song is saved.
  pub fn set_section_type(&mut self, be: &dyn Backend, section_id: &str, type_id: &str) {
    let Some(deck) = self.active_deck.as_mut() else {
      return;
    };
    let Some(target) = deck.sections.iter_mut().find(|s| s.id == section_id) else {
      return;
    };
    let label = target.label.clone();
    target.section_type = type_id.to_string();
    let is_blank = section_id.starts_with("sec-blank-");

    if let Some(song) = self.active_song.as_mut() {
      for section in &mut song.sections {
        if section.id == section_id {
          section.section_type = type_id.to_string();
        }
      }
      if !is_blank {
        song
          .section_types
          .get_or_insert_with(BTreeMap::new)
          .insert(label.clone(), type_id.to_string());
      }
    }

    if is_blank {
      return;
    }
    let Some(slug) = self.active_song_slug.clone() else {
      return;
    };
    if let Err(err) = be.set_song_section_type(&slug, &label, type_id) {
      self
        .toasts
        .report_app_error(be, &err, Some("Failed to save section type"), self.now_ms);
    }
  }

  /// Inserts a copy of slide `slide_id` after the original, with a unique `-copy-n` id (React `duplicateSlide`).
  pub fn duplicate_slide(&mut self, slide_id: &str) {
    let Some(deck) = self.active_deck.as_ref() else {
      return;
    };
    let prev = build_flat_deck_slides(Some(deck));
    let existing: Vec<String> = deck
      .sections
      .iter()
      .flat_map(|s| s.slides.iter().map(|sl| sl.id.clone()))
      .collect();
    let mut next_deck = deck.clone();
    let mut inserted = false;
    for section in &mut next_deck.sections {
      if inserted {
        break;
      }
      let Some(idx) = section.slides.iter().position(|sl| sl.id == slide_id) else {
        continue;
      };
      let mut copy = section.slides[idx].clone();
      let base = copy.id.clone();
      let mut n = 1;
      copy.id = loop {
        let candidate = format!("{base}-copy-{n}");
        if !existing.contains(&candidate) {
          break candidate;
        }
        n += 1;
      };
      section.slides.insert(idx + 1, copy);
      inserted = true;
    }
    if !inserted {
      return;
    }

    let next_slides = build_flat_deck_slides(Some(&next_deck));
    let map_index = |old: Option<usize>| -> Option<usize> {
      match old.and_then(|i| prev.get(i)) {
        Some(item) => next_slides.iter().position(|n| n.slide.id == item.slide.id),
        None => old,
      }
    };
    self.active_slide_index = map_index(self.active_slide_index);
    self.selected_slide_index = map_index(self.selected_slide_index);
    self.active_deck = Some(next_deck);
  }

  /// Removes slide `slide_id` from the active deck and moves the live and selected indices (React `deleteSlide`).
  pub fn delete_slide(&mut self, slide_id: &str) {
    let Some(deck) = self.active_deck.as_ref() else {
      return;
    };
    let removed = deck
      .sections
      .iter()
      .any(|s| s.slides.iter().any(|sl| sl.id == slide_id));
    if !removed {
      return;
    }
    let prev = build_flat_deck_slides(Some(deck));
    let mut next_deck = deck.clone();
    for section in &mut next_deck.sections {
      section.slides.retain(|sl| sl.id != slide_id);
    }
    let next_slides = build_flat_deck_slides(Some(&next_deck));
    let new_len = next_slides.len();
    let old_active = self.active_slide_index;
    let old_selected = self.selected_slide_index;

    let mut next_active = None;
    if new_len > 0
      && let Some(i) = old_active
      && let Some(item) = prev.get(i)
      && item.slide.id != slide_id
    {
      next_active = next_slides.iter().position(|n| n.slide.id == item.slide.id);
    }

    let mut next_selected = None;
    if new_len > 0
      && let Some(i) = old_selected
      && let Some(item) = prev.get(i)
    {
      next_selected = Some(if item.slide.id == slide_id {
        i.min(new_len - 1)
      } else {
        next_slides
          .iter()
          .position(|n| n.slide.id == item.slide.id)
          .unwrap_or_else(|| i.min(new_len - 1))
      });
    }

    self.active_slide_index = next_active;
    self.selected_slide_index = next_selected;
    self.active_deck = Some(next_deck);
  }

  /// Toggles the output lock and freezes or unfreezes the output (React `toggleOutputLock`).
  ///
  /// # Side Effects
  /// Sets `output_state.freeze` through `be`.
  pub fn toggle_output_lock(&mut self, be: &dyn Backend) {
    let next = !self.output_locked;
    self.output_locked = next;
    self.status_message = if next {
      "Output locked".to_string()
    } else {
      "Output unlocked".to_string()
    };
    self.output.set_output(be, |s| s.freeze = Some(next));
  }
}

/// React `buildCrossItemNextPreview`: (next_preview, next_item_title).
pub(crate) fn build_cross_item_next_preview(
  flat_slides: &[FlatDeckSlide],
  current_index: usize,
  cross_item_next: CrossItemNext,
  next_service_item: Option<&ServiceItem>,
) -> (Option<SlideContent>, Option<String>) {
  let next_item = match (cross_item_next, next_service_item) {
    (CrossItemNext::NextItem, Some(item)) => Some(item),
    _ => None,
  };

  if current_index + 1 < flat_slides.len() {
    let title = next_item
      .map(|item| item.title.clone())
      .filter(|title| !title.is_empty());
    return (Some(flat_slides[current_index + 1].content.clone()), title);
  }

  let Some(item) = next_item else {
    return (None, None);
  };

  let mut lines = vec![item.title.clone()];
  if let Some(subtitle) = item
    .subtitle
    .as_deref()
    .map(str::trim)
    .filter(|s| !s.is_empty())
  {
    lines.push(subtitle.to_string());
  }

  let preview = SlideContent {
    id: format!("next-item-{}", item.id),
    title: Some(item.title.clone()),
    section_label: Some("Next Item".to_string()),
    section_type: Some("other".to_string()),
    lines,
    is_next_item_preview: Some(true),
    ..Default::default()
  };
  (Some(preview), Some(item.title.clone()))
}
