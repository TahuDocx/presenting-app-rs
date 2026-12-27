//! presenting_ui::state::control::song_edit -- Quick Edit lyrics, song arrangement, and slide background actions.
//! Layer: ui  Rank: 3 (pure state; `core` types and `core::ports` only; no Slint, services, or std::fs)
//! Invariant: matches React `control-store.ts` lines 3536-3729; errors report via toasts.

use presenting_core::content::{Song, SongMeta};
use presenting_core::error::{AppError, AppErrorCode};
use presenting_core::library_types::SaveSongInput;
use presenting_core::lyrics::{
  ParseLyricsOptions, SongToDeckOptions, parse_lyrics_text, song_to_deck_item,
};
use presenting_core::ports::Backend;
use presenting_core::types::BackgroundSpec;

use crate::state::history::HistoryCommand;

use super::{ControlState, HistoryAction};

impl ControlState {
  fn sync_active_song(&mut self, slug: &str, saved: &Song) {
    if self.active_song_slug.as_deref() == Some(slug) {
      let empty_mode = self.settings.library.default_song_empty_slide;
      self.active_song = Some(saved.clone());
      self.active_deck = Some(song_to_deck_item(
        saved,
        &SongToDeckOptions {
          empty_slide: Some(empty_mode),
        },
      ));
    }
  }

  fn apply_saved_song(
    &mut self,
    be: &dyn Backend,
    target_lyrics: &str,
    base_song: &Song,
  ) -> Option<Song> {
    let parsed = parse_lyrics_text(
      target_lyrics,
      &ParseLyricsOptions {
        max_lines_per_slide: base_song.max_lines_per_slide,
        section_types: base_song.section_types.as_ref(),
        title_fallback: Some(&base_song.title),
      },
    );
    let title = if parsed.title.is_empty() {
      base_song.title.clone()
    } else {
      parsed.title
    };
    let meta = SongMeta {
      schema_version: base_song.schema_version,
      slug: base_song.slug.clone(),
      title,
      author: parsed
        .author
        .or_else(|| base_song.author.clone())
        .filter(|s| !s.is_empty()),
      ccli: parsed
        .ccli
        .or_else(|| base_song.ccli.clone())
        .filter(|s| !s.is_empty()),
      key: parsed
        .key
        .or_else(|| base_song.key.clone())
        .filter(|s| !s.is_empty()),
      copyright: parsed
        .copyright
        .or_else(|| base_song.copyright.clone())
        .filter(|s| !s.is_empty()),
      transpose: base_song.transpose,
      capo: base_song.capo,
      tags: base_song.tags.clone(),
      collections: base_song.collections.clone(),
      default_template: base_song.default_template.clone().filter(|s| !s.is_empty()),
      arrangement: base_song.arrangement.clone(),
      last_background: base_song.last_background.clone(),
      slide_backgrounds: base_song.slide_backgrounds.clone(),
      last_presented_at: base_song
        .last_presented_at
        .clone()
        .filter(|s| !s.is_empty()),
      max_lines_per_slide: base_song.max_lines_per_slide,
      section_types: base_song.section_types.clone(),
    };
    let input = SaveSongInput {
      slug: base_song.slug.clone(),
      meta,
      lyrics_raw: target_lyrics.to_string(),
    };
    match be.save_song(&input) {
      Err(err) => {
        self
          .toasts
          .report_app_error(be, &err, Some("Failed to save lyrics"), self.now_ms);
        None
      }
      Ok(saved) => {
        let slide_count = u32::try_from(
          saved
            .sections
            .iter()
            .map(|sec| sec.slides.len())
            .sum::<usize>(),
        )
        .unwrap_or(u32::MAX);
        for item in &mut self.songs {
          if item.slug == saved.slug {
            item.title = saved.title.clone();
            item.author = saved.author.clone();
            item.key = saved.key.clone();
            item.ccli = saved.ccli.clone();
            item.slide_count = slide_count;
          }
        }
        self.sync_active_song(&saved.slug, &saved);
        self.quick_edit_song_target = None;
        self.status_message = format!("Saved lyrics: {}", saved.title);
        Some(saved)
      }
    }
  }

  fn apply_arrangement(
    &mut self,
    be: &dyn Backend,
    slug: &str,
    next_arr: Option<&[String]>,
  ) -> Option<Song> {
    match be.set_song_arrangement(slug, next_arr) {
      Err(err) => {
        self.toasts.report_app_error(
          be,
          &err,
          Some("Failed to save song arrangement"),
          self.now_ms,
        );
        None
      }
      Ok(saved) => {
        self.sync_active_song(slug, &saved);
        self.status_message = match saved.arrangement.as_ref() {
          Some(arr) if !arr.is_empty() => {
            format!("Updated arrangement ({} sections)", arr.len())
          }
          _ => "Reset song arrangement to default order".to_string(),
        };
        Some(saved)
      }
    }
  }

  /// Opens the Quick Edit modal for `slug`, reusing `active_song` if it matches or reading via `be`.
  pub fn open_quick_edit_modal(&mut self, be: &dyn Backend, slug: &str) {
    if self.active_song.as_ref().is_some_and(|s| s.slug == slug) {
      self.quick_edit_song_target = self.active_song.clone();
      return;
    }
    match be.read_song(slug) {
      Err(err) => {
        self
          .toasts
          .report_app_error(be, &err, Some("Failed to open Quick Edit"), self.now_ms);
      }
      Ok(song) => {
        self.quick_edit_song_target = Some(song);
      }
    }
  }

  /// Closes the Quick Edit modal.
  pub fn close_quick_edit_modal(&mut self) {
    self.quick_edit_song_target = None;
  }

  /// Saves edited lyrics for `slug` via `be`, updating state and pushing a history entry if changed.
  pub fn save_quick_edit_lyrics(&mut self, be: &dyn Backend, slug: &str, lyrics_raw: &str) -> bool {
    let existing = self
      .active_song
      .as_ref()
      .filter(|s| s.slug == slug)
      .cloned()
      .or_else(|| {
        self
          .quick_edit_song_target
          .as_ref()
          .filter(|s| s.slug == slug)
          .cloned()
      });
    let current_song = existing.or_else(|| be.read_song(slug).ok());
    let Some(current_song) = current_song else {
      let err = AppError::new(
        AppErrorCode::NotFound,
        format!("Song \"{slug}\" not found."),
      );
      self
        .toasts
        .report_app_error(be, &err, Some("Failed to save lyrics"), self.now_ms);
      return false;
    };

    let prev_lyrics = current_song.lyrics_raw.clone();
    let Some(saved) = self.apply_saved_song(be, lyrics_raw, &current_song) else {
      return false;
    };
    if prev_lyrics != lyrics_raw {
      self.history.push(HistoryCommand {
        id: format!("quick-edit-{slug}-{}", self.now_ms),
        label: format!("Quick Edit {}", saved.title),
        scope: Some("song".to_string()),
        undo: HistoryAction::QuickEditLyrics {
          slug: slug.to_string(),
          lyrics_raw: prev_lyrics,
          base: Box::new(saved),
        },
        redo: HistoryAction::QuickEditLyrics {
          slug: slug.to_string(),
          lyrics_raw: lyrics_raw.to_string(),
          base: Box::new(current_song),
        },
      });
    }
    true
  }

  /// Updates or clears the section play order for `slug` via `be` and pushes a history entry.
  pub fn set_song_arrangement(
    &mut self,
    be: &dyn Backend,
    slug: &str,
    arrangement: Option<&[String]>,
  ) -> bool {
    let prev_arrangement = self
      .active_song
      .as_ref()
      .filter(|s| s.slug == slug)
      .and_then(|s| s.arrangement.clone());

    if self.apply_arrangement(be, slug, arrangement).is_none() {
      return false;
    }

    self.history.push(HistoryCommand {
      id: format!("arrangement-{slug}-{}", self.now_ms),
      label: "Change Arrangement".to_string(),
      scope: Some("song".to_string()),
      undo: HistoryAction::SongArrangement {
        slug: slug.to_string(),
        arrangement: prev_arrangement,
      },
      redo: HistoryAction::SongArrangement {
        slug: slug.to_string(),
        arrangement: arrangement.map(<[String]>::to_vec),
      },
    });
    true
  }

  /// Assigns or clears a slide background on `slug` at `slide_key` via `be`.
  pub fn set_song_slide_background(
    &mut self,
    be: &dyn Backend,
    slug: &str,
    slide_key: &str,
    background: Option<&BackgroundSpec>,
  ) -> bool {
    match be.set_song_slide_background(slug, slide_key, background) {
      Err(err) => {
        self.toasts.report_app_error(
          be,
          &err,
          Some("Failed to update slide background"),
          self.now_ms,
        );
        false
      }
      Ok(saved) => {
        self.sync_active_song(slug, &saved);
        self.status_message = if background.is_some() {
          format!("Assigned background to {slide_key}")
        } else {
          format!("Cleared background on {slide_key}")
        };
        true
      }
    }
  }

  /// Runs a song history payload (React's undo/redo closure); `Playlist` -> false (row 182).
  pub fn apply_song_history_action(&mut self, be: &dyn Backend, action: &HistoryAction) -> bool {
    match action {
      HistoryAction::QuickEditLyrics {
        slug: _,
        lyrics_raw,
        base,
      } => self.apply_saved_song(be, lyrics_raw, base).is_some(),
      HistoryAction::SlideDraft { .. } | HistoryAction::TemplateDraft { .. } => false,
      HistoryAction::SongArrangement { slug, arrangement } => self
        .apply_arrangement(be, slug, arrangement.as_deref())
        .is_some(),
      HistoryAction::Playlist { .. } | HistoryAction::StageDraft { .. } => false,
    }
  }
}
