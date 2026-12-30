//! presenting_ui::state::control::songs -- Songs library load, smart filter, and collection actions.
//! Layer: ui  Rank: 3 (pure state; `core` types and `core::ports` only; no Slint, services, or std::fs)
//! Invariant: matches React `control-store.ts` lines 927-947 and 1216-1231; errors report via toasts.

use presenting_core::content::Song;
use presenting_core::group_colors::build_flat_deck_slides;
use presenting_core::library_change::{LibraryChange, LibraryChangeKind};
use presenting_core::library_types::{CreateSongInput, ImportSongInput, UpdateSongPropertiesInput};
use presenting_core::lyrics::{SongToDeckOptions, song_to_deck_item};
use presenting_core::ports::Backend;
use presenting_core::presentations::presentation_to_deck_item;
use presenting_core::settings::SongEmptySlideMode;

use crate::filters::LibrarySmartFilter;
use crate::state::output::PresentSlideOptions;
use crate::state::toasts::ToastTone;

use super::{ControlState, NewSongDraft};

impl ControlState {
  /// Sets the active songs library smart filter.
  pub fn set_library_smart_filter(&mut self, filter: LibrarySmartFilter) {
    self.library_smart_filter = filter;
  }

  /// Sets or clears the active songs library collection filter.
  pub fn set_library_collection(&mut self, collection: Option<String>) {
    self.library_collection = collection;
  }

  /// Persists song collections via `be` and updates the matching song summary on success.
  pub fn set_song_collections(&mut self, be: &dyn Backend, slug: &str, collections: &[String]) {
    match be.set_song_collections(slug, collections) {
      Err(err) => {
        self.toasts.report_app_error(
          be,
          &err,
          Some("Failed to save song collections"),
          self.now_ms,
        );
      }
      Ok(updated) => {
        for item in &mut self.songs {
          if item.slug == slug {
            item.collections = updated.collections.clone();
          }
        }
      }
    }
  }

  /// Loads songs from `be`, updating `songs` and pushing a warning toast if corrupt files were skipped.
  pub fn load_songs(&mut self, be: &dyn Backend) {
    match be.list_songs() {
      Err(err) => {
        self
          .toasts
          .report_app_error(be, &err, Some("Failed to load songs library"), self.now_ms);
      }
      Ok(list) => {
        self.songs = list.songs;
        if list.corrupt_count > 0 {
          self.toasts.push_toast(
            ToastTone::Warning,
            &format!("{} song file(s) flagged", list.corrupt_count),
            Some("Corrupt song entries were skipped without blocking the library."),
          );
        }
      }
    }
  }

  /// Opens song `slug` from `be` into the active deck (React `selectSong`); `present_first` presents slide 0.
  ///
  /// # Side Effects
  /// Replaces the active deck and song state, pushes an error or warning toast on failure, and may present slide 0.
  pub fn select_song(&mut self, be: &dyn Backend, slug: &str, present_first: bool) {
    let corrupt_summary = self
      .songs
      .iter()
      .find(|item| item.slug == slug && item.corrupt == Some(true))
      .cloned();
    if let Some(summary) = corrupt_summary {
      let detail = summary
        .error_message
        .clone()
        .unwrap_or_else(|| "Song metadata or lyrics file is corrupt.".to_string());
      self.toasts.push_toast(
        ToastTone::Warning,
        &format!("Cannot open \"{}\"", summary.title),
        Some(detail.as_str()),
      );
      return;
    }

    let song = match be.read_song(slug) {
      Ok(song) => song,
      Err(err) => {
        self.toasts.report_app_error(
          be,
          &err,
          Some(format!("Failed to open song \"{slug}\"").as_str()),
          self.now_ms,
        );
        return;
      }
    };

    let deck = song_to_deck_item(
      &song,
      &SongToDeckOptions {
        empty_slide: Some(self.settings.library.default_song_empty_slide),
      },
    );
    // Reopening the song that is on air keeps its live slide; under a live video no slide is on air.
    let restored_index = match &self.live_slide {
      Some(live)
        if !self.is_video_live()
          && live.song_slug.as_deref() == Some(song.slug.as_str())
          && live.index < build_flat_deck_slides(Some(&deck)).len() =>
      {
        Some(live.index)
      }
      _ => None,
    };
    let first_slide_index = if deck.sections.iter().any(|sec| !sec.slides.is_empty()) {
      Some(0)
    } else {
      None
    };

    self.active_song_slug = Some(song.slug.clone());
    self.status_message = format!("Loaded: {}", song.title);
    self.active_song = Some(song);
    self.active_presentation_slug = None;
    self.active_presentation = None;
    self.active_bible_passage = None;
    self.active_deck = Some(deck);
    self.active_template_override_id = None;
    self.active_slide_index = restored_index;
    self.selected_slide_index = restored_index.or(first_slide_index);

    if present_first {
      self.present_slide_at(be, 0, &PresentSlideOptions::default());
    }
  }

  /// Saves the default song empty-slide mode via `be` and rebuilds the active song deck (React `setDefaultSongEmptySlide`).
  ///
  /// # Side Effects
  /// Persists the library setting; on success rebuilds the active deck and clears the live slide index.
  pub fn set_default_song_empty_slide(&mut self, be: &dyn Backend, mode: SongEmptySlideMode) {
    let patch = serde_json::json!({ "defaultSongEmptySlide": mode });
    if let Err(err) = self.settings.update_library_settings(be, &patch) {
      self.toasts.report_app_error(
        be,
        &err,
        Some("Failed to save empty slide setting"),
        self.now_ms,
      );
      return;
    }

    if let Some(song) = self.active_song.clone() {
      let deck = song_to_deck_item(
        &song,
        &SongToDeckOptions {
          empty_slide: Some(mode),
        },
      );
      let first_slide_index = if deck.sections.iter().any(|sec| !sec.slides.is_empty()) {
        Some(0)
      } else {
        None
      };
      self.active_deck = Some(deck);
      self.active_slide_index = None;
      self.selected_slide_index = first_slide_index;
    }
  }

  /// Imports a song from raw lyrics via `be` (React `importSong`).
  ///
  /// # Side Effects
  /// On success replaces the active song and deck, closes the New Song modal, and reloads the library.
  pub fn import_song(&mut self, be: &dyn Backend, input: &ImportSongInput) -> bool {
    let song = match be.import_song(input) {
      Ok(song) => song,
      Err(err) => {
        self
          .toasts
          .report_app_error(be, &err, Some("Failed to import song"), self.now_ms);
        return false;
      }
    };
    let status = format!("Imported: {}", song.title);
    self.adopt_new_song(song, status);
    self.load_songs(be);
    true
  }

  /// Opens the New Song modal, optionally seeded with lyrics (React `openNewSongModal`).
  pub fn open_new_song_modal(&mut self, draft: Option<NewSongDraft>) {
    self.new_song_modal_open = true;
    self.new_song_draft = draft;
  }

  /// Closes the New Song modal and clears its draft (React `closeNewSongModal`).
  pub fn close_new_song_modal(&mut self) {
    self.new_song_modal_open = false;
    self.new_song_draft = None;
  }

  /// Creates a song via `be` and makes it active (React `createSong`); `None` on failure.
  ///
  /// # Side Effects
  /// On success replaces the active song and deck, closes the New Song modal, and reloads the library.
  pub fn create_song(&mut self, be: &dyn Backend, input: &CreateSongInput) -> Option<Song> {
    let song = match be.create_song(input) {
      Ok(song) => song,
      Err(err) => {
        self
          .toasts
          .report_app_error(be, &err, Some("Failed to create song"), self.now_ms);
        return None;
      }
    };
    let status = format!("Created: {}", song.title);
    let created = song.clone();
    self.adopt_new_song(song, status);
    self.load_songs(be);
    Some(created)
  }

  /// Opens the song properties modal for `slug` (React `openSongPropertiesModal`).
  ///
  /// # Side Effects
  /// Pushes a warning toast for a corrupt song; otherwise sets the properties target, reading the song if needed.
  pub fn open_song_properties_modal(&mut self, be: &dyn Backend, slug: &str) {
    let summary = self.songs.iter().find(|item| item.slug == slug).cloned();
    if let Some(summary) = summary.filter(|item| item.corrupt == Some(true)) {
      let detail = summary
        .error_message
        .clone()
        .unwrap_or_else(|| "Song metadata or lyrics file is corrupt.".to_string());
      self.toasts.push_toast(
        ToastTone::Warning,
        &format!("Cannot edit \"{}\"", summary.title),
        Some(detail.as_str()),
      );
      return;
    }

    if let Some(active) = self.active_song.as_ref().filter(|song| song.slug == slug) {
      self.song_properties_target = Some(active.clone());
      return;
    }

    match be.read_song(slug) {
      Ok(song) => self.song_properties_target = Some(song),
      Err(err) => {
        self.toasts.report_app_error(
          be,
          &err,
          Some(format!("Failed to open properties for \"{slug}\"").as_str()),
          self.now_ms,
        );
      }
    }
  }

  /// Closes the song properties modal (React `closeSongPropertiesModal`).
  pub fn close_song_properties_modal(&mut self) {
    self.song_properties_target = None;
  }

  /// Saves song properties via `be` (React `updateSongProperties`); `false` on failure.
  ///
  /// # Side Effects
  /// On success rebuilds the active deck when the song is active, clamps indexes, and reloads the library.
  pub fn update_song_properties(
    &mut self,
    be: &dyn Backend,
    input: &UpdateSongPropertiesInput,
  ) -> bool {
    let song = match be.update_song_properties(input) {
      Ok(song) => song,
      Err(err) => {
        self.toasts.report_app_error(
          be,
          &err,
          Some("Failed to update song properties"),
          self.now_ms,
        );
        return false;
      }
    };

    if self.active_song_slug.as_deref() == Some(song.slug.as_str()) {
      let deck = song_to_deck_item(
        &song,
        &SongToDeckOptions {
          empty_slide: Some(self.settings.library.default_song_empty_slide),
        },
      );
      let total: usize = deck.sections.iter().map(|sec| sec.slides.len()).sum();
      let prev_active = self.active_slide_index;
      let prev_selected = self.selected_slide_index;
      self.active_slide_index = match prev_active {
        Some(prev) if total > 0 => Some(prev.min(total - 1)),
        _ => None,
      };
      self.selected_slide_index = match prev_selected {
        Some(prev) if total > 0 => Some(prev.min(total - 1)),
        _ if total > 0 => Some(0),
        _ => None,
      };
      self.active_song = Some(song.clone());
      self.active_deck = Some(deck);
    }

    self.song_properties_target = None;
    self.status_message = format!("Updated properties: {}", song.title);
    self.load_songs(be);
    true
  }

  /// Duplicates song `slug` via `be` (React `duplicateSong`).
  ///
  /// # Side Effects
  /// Sets the duplicate status message and reloads the library; errors go to a toast.
  pub fn duplicate_song(&mut self, be: &dyn Backend, slug: &str) {
    match be.duplicate_song(slug) {
      Ok(song) => {
        self.status_message = format!("Duplicated: {}", song.title);
        self.load_songs(be);
      }
      Err(err) => {
        self.toasts.report_app_error(
          be,
          &err,
          Some(format!("Failed to duplicate song \"{slug}\"").as_str()),
          self.now_ms,
        );
      }
    }
  }

  /// Deletes song `slug` via `be` and reselects a valid song when the active one was deleted (React `deleteSong`).
  ///
  /// # Side Effects
  /// Reloads the library; reselects the first valid song or empties the Slides panel.
  pub fn delete_song(&mut self, be: &dyn Backend, slug: &str) {
    if let Err(err) = be.delete_song(slug) {
      self.toasts.report_app_error(
        be,
        &err,
        Some(format!("Failed to delete song \"{slug}\"").as_str()),
        self.now_ms,
      );
      return;
    }

    let was_active = self.active_song_slug.as_deref() == Some(slug);
    self.load_songs(be);
    if !was_active {
      return;
    }

    let next_valid = self
      .songs
      .iter()
      .find(|item| item.corrupt != Some(true))
      .map(|item| item.slug.clone());
    match next_valid {
      Some(next) => self.select_song(be, &next, false),
      None => {
        self.active_song_slug = None;
        self.active_song = None;
        self.active_deck = None;
        self.active_slide_index = None;
        self.selected_slide_index = None;
        self.status_message = "Ready".to_string();
      }
    }
  }

  /// React `handleLibraryChanged`.
  pub fn handle_library_changed(&mut self, be: &dyn Backend, change: &LibraryChange) {
    if change.kinds.contains(&LibraryChangeKind::Templates) {
      self.load_templates(be);
    }
    if change.kinds.contains(&LibraryChangeKind::Presentations) {
      self.load_presentations(be);
      if let Some(slug) = self.active_presentation_slug.clone() {
        let prefix = format!("presentations/{slug}/");
        if change.paths.iter().any(|path| path.starts_with(&prefix))
          && let Ok(presentation) = be.read_presentation(&slug)
        {
          self.active_deck = Some(presentation_to_deck_item(&presentation));
          self.status_message = format!("Reloaded from disk: {}", presentation.title);
          self.active_presentation = Some(presentation);
        }
      }
    }
    if change.paths.iter().any(|path| path == "messages.json") {
      self.load_messages(be);
    }
    if !change.kinds.contains(&LibraryChangeKind::Songs) {
      return;
    }
    self.load_songs(be);

    // Only the open deck is refreshed; Output keeps the projected slide.
    let Some(slug) = self.active_song_slug.clone() else {
      return;
    };
    let prefix = format!("songs/{slug}/");
    if !change.paths.iter().any(|path| path.starts_with(&prefix)) {
      return;
    }
    let Ok(song) = be.read_song(&slug) else {
      return;
    };
    self.active_deck = Some(song_to_deck_item(
      &song,
      &SongToDeckOptions {
        empty_slide: Some(self.settings.library.default_song_empty_slide),
      },
    ));
    self.status_message = format!("Reloaded from disk: {}", song.title);
    self.active_song = Some(song);
  }

  /// Reveals song `slug`'s folder in the OS shell (React `revealSong`).
  pub fn reveal_song(&mut self, be: &dyn Backend, slug: &str) {
    if let Err(err) = be.reveal_song(slug) {
      self
        .toasts
        .report_app_error(be, &err, Some("Failed to reveal song folder"), self.now_ms);
    }
  }

  /// Makes a freshly created or imported `song` active with its deck (shared by import and create).
  fn adopt_new_song(&mut self, song: Song, status: String) {
    let deck = song_to_deck_item(
      &song,
      &SongToDeckOptions {
        empty_slide: Some(self.settings.library.default_song_empty_slide),
      },
    );
    let first_slide_index = if deck.sections.iter().any(|sec| !sec.slides.is_empty()) {
      Some(0)
    } else {
      None
    };
    self.active_song_slug = Some(song.slug.clone());
    self.active_song = Some(song);
    self.active_presentation_slug = None;
    self.active_presentation = None;
    self.active_bible_passage = None;
    self.active_deck = Some(deck);
    self.active_slide_index = None;
    self.selected_slide_index = first_slide_index;
    self.new_song_modal_open = false;
    self.new_song_draft = None;
    self.status_message = status;
  }
}
