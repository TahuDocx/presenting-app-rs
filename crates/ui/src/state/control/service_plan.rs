//! presenting_ui::state::control::service_plan -- Service playlists load, open, create, rename and delete.
//! Layer: ui  Rank: 3 (pure state; `core` types and `core::ports` only; no Slint, services, or std::fs)
//! Invariant: matches React `control-store.ts` lines 1824-1933; flushes pending autosave before playlist switches.

use presenting_core::content::{PresentationSummary, SongSummary};
use presenting_core::js_text::js_trim;
use presenting_core::media::{MediaCodecStatus, MediaItem, MediaKind, MediaRecord};
use presenting_core::ports::Backend;
use presenting_core::service::{ServiceItem, ServiceItemKind, ServicePlaylist};
use presenting_core::service_plan::{
  MoveDirection, insert_service_item_at, move_service_item_in_list, reorder_list,
};
use presenting_core::settings::MediaClickBehavior;
use presenting_core::types::{AudioStatus, BackgroundFit, BackgroundKind, BackgroundSpec};
use presenting_core::video_sync::{is_video_service_item, resolve_service_video_src};
use serde_json::{Value, json};

use crate::state::output::PresentSlideOptions;
use crate::state::toasts::ToastTone;

use super::{ControlState, PLAYLIST_HISTORY_SCOPE, PlaylistMutationOptions};

impl ControlState {
  /// Loads the service playlist summaries from `be` and optionally reopens a playlist: the crashed session's, else the
  /// last one, else the first valid one (React `loadPlaylists`).
  ///
  /// # Side Effects
  /// Replaces `playlists` on success, pushes a warning toast if corrupt files were skipped, and may open a playlist.
  pub fn load_playlists(&mut self, be: &dyn Backend) {
    let list = match be.list_playlists() {
      Ok(list) => list,
      Err(err) => {
        self.toasts.report_app_error(
          be,
          &err,
          Some("Failed to load service playlists"),
          self.now_ms,
        );
        return;
      }
    };
    self.playlists = list.playlists;
    if list.corrupt_count > 0 {
      self.toasts.push_toast(
        ToastTone::Warning,
        &format!("{} playlist file(s) flagged", list.corrupt_count),
        Some("Corrupt playlist files were skipped without blocking service planning."),
      );
    }

    if self.settings.library.reopen_last_on_startup && self.active_playlist.is_none() {
      let valid_ids: Vec<String> = self
        .playlists
        .iter()
        .filter(|pl| pl.corrupt != Some(true))
        .map(|pl| pl.id.clone())
        .collect();
      if let Some(first_id) = valid_ids.first() {
        // A crash snapshot's playlist wins over the clean-close `last_playlist_id`.
        let crashed = self
          .recovery_snapshot
          .as_ref()
          .and_then(|snapshot| snapshot.active_playlist_id.as_ref());
        let preferred_id = [crashed, self.settings.machine.last_playlist_id.as_ref()]
          .into_iter()
          .flatten()
          .find(|wanted| !wanted.is_empty() && valid_ids.contains(wanted))
          .unwrap_or(first_id)
          .clone();
        self.open_playlist(be, &preferred_id);
      }
    }
  }

  /// Flushes pending autosave and opens service playlist `id` from `be` (React `openPlaylist`).
  ///
  /// # Side Effects
  /// Clears playlist undo history when switching to a different playlist and updates `lastPlaylistId`.
  pub fn open_playlist(&mut self, be: &dyn Backend, id: &str) {
    self.flush_pending_autosave(be);
    let playlist = match be.read_playlist(id) {
      Ok(playlist) => playlist,
      Err(err) => {
        let fallback = format!("Failed to open service playlist \"{id}\"");
        self
          .toasts
          .report_app_error(be, &err, Some(fallback.as_str()), self.now_ms);
        return;
      }
    };
    if self.active_playlist.as_ref().map(|pl| pl.id.as_str()) != Some(playlist.id.as_str()) {
      self.history.clear_scope(PLAYLIST_HISTORY_SCOPE);
    }
    let next_id = playlist.id.clone();
    self.active_playlist = Some(playlist);
    self.active_service_item_id = None;
    self.playlist_save_status = "Saved".to_string();
    let _ = self
      .settings
      .update_machine_settings(be, &json!({ "lastPlaylistId": next_id }));
  }

  /// Flushes pending autosave, creates a new service playlist, and opens it (React `createPlaylist`).
  ///
  /// # Side Effects
  /// Clears playlist undo history, updates `active_playlist` and `lastPlaylistId`, and refreshes `playlists`.
  pub fn create_playlist(
    &mut self,
    be: &dyn Backend,
    name: &str,
    initial_items: &[ServiceItem],
  ) -> Option<ServicePlaylist> {
    self.flush_pending_autosave(be);
    let created = match be.create_playlist(name, Some(initial_items)) {
      Ok(created) => created,
      Err(err) => {
        self.toasts.report_app_error(
          be,
          &err,
          Some("Failed to create service playlist"),
          self.now_ms,
        );
        return None;
      }
    };
    self.history.clear_scope(PLAYLIST_HISTORY_SCOPE);
    self.active_playlist = Some(created.clone());
    self.active_service_item_id = None;
    self.playlist_save_status = "Saved".to_string();
    self.status_message = format!("Created service: {}", created.name);
    let _ = self
      .settings
      .update_machine_settings(be, &json!({ "lastPlaylistId": created.id }));
    if let Ok(list) = be.list_playlists() {
      self.playlists = list.playlists;
    }
    Some(created)
  }

  /// Renames the active service playlist to the trimmed `name` with undo history (React `renamePlaylist`).
  ///
  /// # Side Effects
  /// Records a reversible playlist history command and triggers playlist autosave when the name changes.
  pub fn rename_playlist(&mut self, be: &dyn Backend, name: &str) {
    let Some(current) = self.active_playlist.clone() else {
      return;
    };
    let trimmed = js_trim(name);
    if trimmed.is_empty() || trimmed == current.name {
      return;
    }
    let mut after = current.clone();
    after.name = trimmed.to_string();
    self.apply_playlist_mutation(
      be,
      &format!("Rename Service to \"{trimmed}\""),
      &current,
      after,
      PlaylistMutationOptions {
        status_message: Some(format!("Renamed service: {trimmed}")),
        ..PlaylistMutationOptions::default()
      },
    );
  }

  /// Flushes pending autosave, deletes playlist `id`, and opens the next valid playlist if needed (React `deletePlaylist`).
  ///
  /// # Side Effects
  /// Refreshes `playlists` and, when deleting the active playlist, clears history and selects the next valid playlist or clears `lastPlaylistId`.
  pub fn delete_playlist(&mut self, be: &dyn Backend, id: &str) {
    self.flush_pending_autosave(be);
    if let Err(err) = be.delete_playlist(id) {
      self.toasts.report_app_error(
        be,
        &err,
        Some("Failed to delete service playlist"),
        self.now_ms,
      );
      return;
    }
    let was_active = self.active_playlist.as_ref().map(|pl| pl.id.as_str()) == Some(id);
    if was_active {
      self.history.clear_scope(PLAYLIST_HISTORY_SCOPE);
    }
    let next_playlists = match be.list_playlists() {
      Ok(list) => list.playlists,
      Err(_) => Vec::new(),
    };
    self.playlists = next_playlists;
    if was_active {
      self.active_playlist = None;
      self.active_service_item_id = None;
      let next_valid_id = self
        .playlists
        .iter()
        .find(|pl| pl.corrupt != Some(true))
        .map(|pl| pl.id.clone());
      if let Some(next_id) = next_valid_id {
        self.open_playlist(be, &next_id);
      } else {
        let _ = self
          .settings
          .update_machine_settings(be, &json!({ "lastPlaylistId": Value::Null }));
      }
    }
  }

  fn add_service_item(
    &mut self,
    be: &dyn Backend,
    item: ServiceItem,
    insert_index: Option<usize>,
    label: &str,
    status_message: &str,
  ) {
    let Some(target) = self.active_playlist.clone() else {
      self.create_playlist(be, "Sunday Service", &[item]);
      return;
    };
    let updated = ServicePlaylist {
      items: insert_service_item_at(&target.items, item, insert_index),
      ..target.clone()
    };
    self.apply_playlist_mutation(
      be,
      label,
      &target,
      updated,
      PlaylistMutationOptions {
        status_message: Some(status_message.to_string()),
        ..PlaylistMutationOptions::default()
      },
    );
  }

  /// Adds a song summary to the active service plan or creates `Sunday Service` when none is active (React `addSongToService`).
  ///
  /// # Side Effects
  /// Mutates `active_playlist`, records playlist history, and persists via `create_playlist` or `apply_playlist_mutation`.
  pub fn add_song_to_service(
    &mut self,
    be: &dyn Backend,
    song: &SongSummary,
    insert_index: Option<usize>,
  ) {
    if song.corrupt == Some(true) {
      return;
    }
    let id = self.new_service_item_id();
    let mut parts = Vec::new();
    if let Some(key) = song.key.as_deref().filter(|k| !k.is_empty()) {
      parts.push(format!("Key {key}"));
    }
    parts.push(format!("{} slides", song.slide_count));
    let item = ServiceItem {
      id,
      kind: ServiceItemKind::Song,
      title: song.title.clone(),
      subtitle: Some(parts.join(" \u{b7} ")),
      song_slug: Some(song.slug.clone()),
      ..ServiceItem::default()
    };
    self.add_service_item(
      be,
      item,
      insert_index,
      &format!("Add {} to Service", song.title),
      &format!("Added to service: {}", song.title),
    );
  }

  /// Adds a media item to the active service plan or creates `Sunday Service` when none is active (React `addMediaToService`).
  ///
  /// # Side Effects
  /// Mutates `active_playlist`, records playlist history, and persists via `create_playlist` or `apply_playlist_mutation`.
  pub fn add_media_to_service(
    &mut self,
    be: &dyn Backend,
    media_item: &MediaItem,
    insert_index: Option<usize>,
  ) {
    let id = self.new_service_item_id();
    let kind = if media_item.record.kind == MediaKind::Audio {
      ServiceItemKind::Audio
    } else {
      ServiceItemKind::Media
    };
    let subtitle = match media_item.record.kind {
      MediaKind::Image => "Image",
      MediaKind::Audio => "Audio",
      MediaKind::Video => "Video",
    };
    let item = ServiceItem {
      id,
      kind,
      title: media_item.record.name.clone(),
      subtitle: Some(subtitle.to_string()),
      media_id: Some(media_item.record.id.clone()),
      media_kind: Some(media_item.record.kind),
      media_src: Some(media_item.media_url.clone()),
      media_name: Some(media_item.record.name.clone()),
      duration_sec: media_item.record.duration_sec,
      ..ServiceItem::default()
    };
    self.add_service_item(
      be,
      item,
      insert_index,
      &format!("Add {} to Service", media_item.record.name),
      &format!("Added to service: {}", media_item.record.name),
    );
  }

  /// Appends an operator-only note to the active service plan or creates `Sunday Service` when none is active (React `addNoteToService`).
  ///
  /// # Side Effects
  /// Mutates `active_playlist`, records playlist history, and persists via `create_playlist` or `apply_playlist_mutation`.
  pub fn add_note_to_service(&mut self, be: &dyn Backend, title: &str, note: &str) {
    let trimmed = js_trim(title);
    let trimmed_title = if trimmed.is_empty() {
      "Service Note"
    } else {
      trimmed
    };
    let trimmed_note = js_trim(note);
    let note_text = if trimmed_note.is_empty() {
      None
    } else {
      Some(trimmed_note.to_string())
    };
    let id = self.new_service_item_id();
    let item = ServiceItem {
      id,
      kind: ServiceItemKind::Note,
      title: trimmed_title.to_string(),
      subtitle: Some("Op only".to_string()),
      note: note_text,
      ..ServiceItem::default()
    };
    self.add_service_item(
      be,
      item,
      None,
      &format!("Add Note \"{trimmed_title}\""),
      &format!("Added note: {trimmed_title}"),
    );
  }

  /// Adds a presentation summary to the active service plan or creates `Sunday Service` when none is active (React `addPresentationToService`).
  ///
  /// # Side Effects
  /// Mutates `active_playlist`, records playlist history, and persists via `create_playlist` or `apply_playlist_mutation`.
  pub fn add_presentation_to_service(
    &mut self,
    be: &dyn Backend,
    presentation: &PresentationSummary,
    insert_index: Option<usize>,
  ) {
    if presentation.corrupt == Some(true) {
      return;
    }
    let id = self.new_service_item_id();
    let item = ServiceItem {
      id,
      kind: ServiceItemKind::Presentation,
      title: presentation.title.clone(),
      subtitle: Some(format!("{} slides", presentation.slide_count)),
      presentation_slug: Some(presentation.slug.clone()),
      ..ServiceItem::default()
    };
    self.add_service_item(
      be,
      item,
      insert_index,
      &format!("Add {} to Service", presentation.title),
      &format!("Added to service: {}", presentation.title),
    );
  }

  /// Selects a service item in the active playlist, stopping or keeping live video and routing by kind (React `selectServiceItem`).
  ///
  /// Unlike React, only a presented item stops the live video (user, 2026-12-29). An item without a view of its
  /// own in the center panel, such as a sound, also leaves a selected video selected, so its player stays.
  ///
  /// # Side Effects
  /// Updates `active_service_item_id`, `status_message`, output playback/background, and active deck/selection state.
  pub fn select_service_item(&mut self, be: &dyn Backend, item_id: &str, present_first: bool) {
    let Some(item) = self.service_item(item_id).cloned() else {
      return;
    };
    self.is_media_tab_wanted = false;
    let is_beside_video = !self.takes_place_of_video(&item, present_first);
    let has_view = is_video_service_item(&item)
      || matches!(
        item.kind,
        ServiceItemKind::Song | ServiceItemKind::Presentation | ServiceItemKind::Verse
      );
    let selected = self.active_service_item_id.as_deref();
    let selected = selected.and_then(|id| self.service_item(id));
    let keeps_player = is_beside_video && !has_view && selected.is_some_and(is_video_service_item);
    if !keeps_player {
      self.active_service_item_id = Some(item.id.clone());
    }
    self.open_service_item(be, &item, present_first, is_beside_video);
  }

  /// Opens the bottom bin with the Media tab for the item that is previewed, unless something else was chosen
  /// since. The bin would lie over a low row of the plan, so it must not open before a second click can come.
  ///
  /// # Side Effects
  /// Saves the layout via `be`.
  pub fn show_wanted_media_tab(&mut self, be: &dyn Backend) {
    if std::mem::take(&mut self.is_media_tab_wanted) {
      self.show_media_tab(be);
    }
  }

  fn show_media_tab(&mut self, be: &dyn Backend) {
    let layout = json!({ "activeBottomTab": "media", "bottomBinCollapsed": false });
    let _ = self.settings.update_workspace_layout(be, &layout);
  }

  /// Goes on to the item `item_id` and presents it; it leaves a video, whatever the item is. A sound that
  /// plays already goes on: presenting it again would pause it.
  ///
  /// # Side Effects
  /// As `select_service_item`.
  pub(super) fn advance_to_service_item(&mut self, be: &dyn Backend, item_id: &str) {
    let Some(item) = self.service_item(item_id).cloned() else {
      return;
    };
    self.active_service_item_id = Some(item.id.clone());
    if self.is_playing_sound(&item) {
      self.video_stop(be);
    } else {
      self.open_service_item(be, &item, true, false);
    }
  }

  /// Whether the sound of `item` is the live audio, playing now.
  fn is_playing_sound(&self, item: &ServiceItem) -> bool {
    let is_sound = item.kind == ServiceItemKind::Audio || item.media_kind == Some(MediaKind::Audio);
    let known = item.media_id.as_deref().and_then(|id| {
      let mut library = self.media_items.iter();
      library.find(|media| media.record.id == id)
    });
    let src = known.map(|media| media.media_url.as_str());
    let src = src.or(item.media_src.as_deref());
    let audio = &self.output.output_state.audio;
    is_sound && audio.status == AudioStatus::Playing && src.is_some() && audio.src.as_deref() == src
  }

  /// The item `item_id` of the open service.
  pub(super) fn service_item(&self, item_id: &str) -> Option<&ServiceItem> {
    let items = &self.active_playlist.as_ref()?.items;
    items.iter().find(|entry| entry.id == item_id)
  }

  /// Whether choosing `item` puts something else on the output. Sounds, notes and countdowns never do.
  fn takes_place_of_video(&self, item: &ServiceItem, present_first: bool) -> bool {
    match item.kind {
      ServiceItemKind::Audio | ServiceItemKind::Note | ServiceItemKind::Countdown => false,
      ServiceItemKind::Media => match item.media_kind {
        Some(MediaKind::Audio) => false,
        _ => self.presents_media(present_first),
      },
      ServiceItemKind::Song | ServiceItemKind::Presentation | ServiceItemKind::Verse => {
        present_first
      }
    }
  }

  /// Whether choosing a media item presents it instead of previewing it.
  fn presents_media(&self, present_first: bool) -> bool {
    let behavior = self.settings.library.media_click_behavior;
    present_first || behavior == MediaClickBehavior::SingleClickShow
  }

  /// Routes `item` by its kind.
  fn open_service_item(
    &mut self,
    be: &dyn Backend,
    item: &ServiceItem,
    present_first: bool,
    is_beside_video: bool,
  ) {
    // A presented item stops the live video; presenting that same video again keeps it. A locked output
    // presents nothing, so the video goes on.
    if let Some(live_video) = self.output.output_state.video_playback.clone().flatten()
      && !is_beside_video
      && !self.output_locked
    {
      let keeps_video = is_video_service_item(item)
        && resolve_service_video_src(item, &self.media_items)
          .src
          .as_deref()
          == Some(live_video.src.as_str());
      if !keeps_video {
        self.video_stop(be);
      }
    }

    // A video item is the whole show: no deck behind it, so the center panel becomes the video player.
    if is_video_service_item(item) {
      let should_present_video = self.presents_media(present_first);
      self.active_song_slug = None;
      self.active_song = None;
      self.active_presentation_slug = None;
      self.active_presentation = None;
      self.active_bible_passage = None;
      self.active_deck = None;
      self.active_slide_index = None;
      self.selected_slide_index = None;
      self.video_error = None;
      self.status_message = format!("Video: {}", item.title);
      if should_present_video {
        self.video_present(be, item);
      }
      return;
    }

    if item.kind == ServiceItemKind::Song
      && let Some(song_slug) = item.song_slug.as_deref().filter(|s| !s.is_empty())
    {
      self.select_song(be, song_slug, present_first);
      return;
    }

    if item.kind == ServiceItemKind::Presentation
      && let Some(presentation_slug) = item.presentation_slug.as_deref().filter(|s| !s.is_empty())
    {
      self.select_presentation(be, presentation_slug, present_first);
      return;
    }

    if item.kind == ServiceItemKind::Verse
      && let Some(bible_ref) = item.bible_ref.as_ref()
      && !bible_ref.verses.is_empty()
    {
      self.present_bible_verses(
        be,
        &bible_ref.verses,
        &bible_ref.translation_id,
        &bible_ref.translation_abbreviation,
        present_first,
      );
      return;
    }

    if matches!(item.kind, ServiceItemKind::Media | ServiceItemKind::Audio)
      && let Some(media_src) = item.media_src.as_deref().filter(|s| !s.is_empty())
    {
      let matched = item
        .media_id
        .as_deref()
        .filter(|id| !id.is_empty())
        .and_then(|id| self.media_items.iter().find(|m| m.record.id == id))
        .cloned();
      let should_present = self.presents_media(present_first);

      if let Some(m) = matched.as_ref() {
        self.preview_media_id = Some(m.record.id.clone());
      }

      if !should_present {
        let layout = &self.settings.machine.workspace_layout;
        if layout.bottom_bin_collapsed {
          self.is_media_tab_wanted = true;
        } else if layout.active_bottom_tab != "media" {
          self.show_media_tab(be);
        }
        self.status_message = format!("Preview media: {}", item.title);
        return;
      }

      if item.kind == ServiceItemKind::Audio || item.media_kind == Some(MediaKind::Audio) {
        let audio_item = matched.unwrap_or_else(|| MediaItem {
          record: MediaRecord {
            id: item.media_id.clone().unwrap_or_else(|| item.id.clone()),
            name: item
              .media_name
              .clone()
              .unwrap_or_else(|| item.title.clone()),
            file_path: media_src.to_string(),
            kind: MediaKind::Audio,
            collections: Vec::new(),
            size_bytes: 0,
            duration_sec: None,
            width: None,
            height: None,
            video_codec: None,
            audio_codec: None,
            container: None,
            codec_status: MediaCodecStatus::Native,
            codec_warning: None,
            loop_playback: None,
            added_at: String::new(),
          },
          media_url: media_src.to_string(),
          is_outside_media_folder: false,
          missing_on_disk: false,
        });
        self.play_media_audio(be, &audio_item);
        return;
      }

      if let Some(m) = matched.as_ref() {
        self.present_media_background(be, m, &PresentSlideOptions::default());
      } else {
        self.output.set_background(
          be,
          Some(BackgroundSpec {
            kind: if item.media_kind == Some(MediaKind::Image) {
              BackgroundKind::Image
            } else {
              BackgroundKind::Video
            },
            src: media_src.to_string(),
            fit: Some(BackgroundFit::Cover),
            muted: Some(true),
            loop_playback: Some(true),
          }),
          &PresentSlideOptions::default(),
        );
      }
      return;
    }

    if item.kind == ServiceItemKind::Note {
      self.status_message = format!("Note: {}", item.title);
    }
  }

  /// Reorders the active service plan rows from `from_index` to `to_index` (React `reorderServiceItem`).
  pub fn reorder_service_item(&mut self, be: &dyn Backend, from_index: isize, to_index: isize) {
    let Some(current) = self.active_playlist.clone() else {
      return;
    };
    if from_index == to_index {
      return;
    }
    let updated = ServicePlaylist {
      items: reorder_list(&current.items, from_index, to_index),
      ..current.clone()
    };
    self.apply_playlist_mutation(
      be,
      "Reorder Service Plan",
      &current,
      updated,
      PlaylistMutationOptions::default(),
    );
  }

  /// Moves the service item `item_id` one row in `direction` (React `moveServiceItem`).
  pub fn move_service_item(&mut self, be: &dyn Backend, item_id: &str, direction: MoveDirection) {
    let Some(current) = self.active_playlist.clone() else {
      return;
    };
    let next_items = move_service_item_in_list(&current.items, item_id, direction);
    let unchanged = next_items
      .iter()
      .enumerate()
      .all(|(idx, item)| current.items.get(idx).is_some_and(|cur| cur.id == item.id));
    if unchanged {
      return;
    }
    let label = if direction == MoveDirection::Up {
      "Move Service Item Up"
    } else {
      "Move Service Item Down"
    };
    let updated = ServicePlaylist {
      items: next_items,
      ..current.clone()
    };
    self.apply_playlist_mutation(
      be,
      label,
      &current,
      updated,
      PlaylistMutationOptions::default(),
    );
  }

  /// Duplicates the service item `item_id` directly after itself (React `duplicateServiceItem`).
  pub fn duplicate_service_item(&mut self, be: &dyn Backend, item_id: &str) {
    let Some(current) = self.active_playlist.clone() else {
      return;
    };
    let Some(idx) = current.items.iter().position(|entry| entry.id == item_id) else {
      return;
    };
    let original = current.items[idx].clone();
    let copy = ServiceItem {
      id: self.new_service_item_id(),
      ..original.clone()
    };
    let mut next_items = current.items.clone();
    next_items.insert(idx + 1, copy);
    let label = format!("Duplicate \"{}\"", original.title);
    let updated = ServicePlaylist {
      items: next_items,
      ..current.clone()
    };
    self.apply_playlist_mutation(
      be,
      &label,
      &current,
      updated,
      PlaylistMutationOptions::default(),
    );
  }

  /// Sets or clears the operator note on the service item `item_id` (React `updateServiceItemNote`).
  pub fn update_service_item_note(&mut self, be: &dyn Backend, item_id: &str, note: &str) {
    let Some(current) = self.active_playlist.clone() else {
      return;
    };
    let Some(target) = current.items.iter().find(|item| item.id == item_id) else {
      return;
    };
    let trimmed = js_trim(note);
    let next_note = if trimmed.is_empty() {
      None
    } else {
      Some(trimmed.to_string())
    };
    if target.note == next_note {
      return;
    }
    let label = format!("Edit Note on \"{}\"", target.title);
    let next_items = current
      .items
      .iter()
      .map(|item| {
        if item.id == item_id {
          ServiceItem {
            note: next_note.clone(),
            ..item.clone()
          }
        } else {
          item.clone()
        }
      })
      .collect();
    let updated = ServicePlaylist {
      items: next_items,
      ..current.clone()
    };
    self.apply_playlist_mutation(
      be,
      &label,
      &current,
      updated,
      PlaylistMutationOptions::default(),
    );
  }

  /// Removes the service item `item_id` from the active plan (React `removeServiceItem`).
  pub fn remove_service_item(&mut self, be: &dyn Backend, item_id: &str) {
    let Some(current) = self.active_playlist.clone() else {
      return;
    };
    let Some(removed) = current.items.iter().find(|item| item.id == item_id) else {
      return;
    };
    let label = format!("Remove \"{}\" from Service", removed.title);
    let next_items: Vec<ServiceItem> = current
      .items
      .iter()
      .filter(|item| item.id != item_id)
      .cloned()
      .collect();
    let prev_active = self.active_service_item_id.clone();
    let next_active = if prev_active.as_deref() == Some(item_id) {
      None
    } else {
      prev_active.clone()
    };
    let updated = ServicePlaylist {
      items: next_items,
      ..current.clone()
    };
    self.apply_playlist_mutation(
      be,
      &label,
      &current,
      updated,
      PlaylistMutationOptions {
        before_active_item_id: Some(prev_active),
        after_active_item_id: Some(next_active),
        status_message: None,
      },
    );
  }
}
