//! presenting_ui::state::control::media -- Media library load, import, pick, and copy into the Media Folder.
//! Layer: ui  Rank: 3 (pure state; `core` types and `core::ports` only; no Slint, services, or std::fs)
//! Invariant: matches React `control-store.ts` lines 1448-1513; errors report via toasts.

use presenting_core::error::AppResult;
use presenting_core::media::{
  ImportMediaResult, MediaItem, MediaKind, MediaLibrarySnapshot, MediaTranscodeProgress,
  MediaTranscodeStatus,
};
use presenting_core::ports::Backend;
use presenting_core::settings::MediaClickBehavior;
use presenting_core::types::{
  AudioState, AudioStatus, BackgroundFit, BackgroundKind, BackgroundSpec, resolve_media_loop,
};
use serde_json::json;

use crate::state::output::PresentSlideOptions;
use crate::state::toasts::ToastTone;

use super::ControlState;

impl ControlState {
  /// Loads the media library from `be` into the media fields; errors report via toast.
  pub fn load_media(&mut self, be: &dyn Backend) {
    match be.list_media() {
      Err(err) => {
        self
          .toasts
          .report_app_error(be, &err, Some("Failed to load media library"), self.now_ms);
      }
      Ok(snapshot) => self.apply_media_snapshot(snapshot),
    }
  }

  /// Imports `file_paths` into `collection` via `be`; warns when files sit outside the Media Folder.
  pub fn import_media_paths(
    &mut self,
    be: &dyn Backend,
    file_paths: &[String],
    collection: Option<&str>,
  ) {
    if file_paths.is_empty() {
      return;
    }
    match be.import_media_files(file_paths, collection) {
      Err(err) => {
        self
          .toasts
          .report_app_error(be, &err, Some("Failed to import media files"), self.now_ms);
      }
      Ok(result) => {
        let ImportMediaResult { snapshot, imported } = result;
        let outside_count = imported
          .iter()
          .filter(|item| item.is_outside_media_folder)
          .count();
        self.apply_media_snapshot(snapshot);
        self.status_message = format!("Imported {} media item(s)", imported.len());
        if outside_count > 0 {
          self.toasts.push_toast(
            ToastTone::Warning,
            &format!("{outside_count} media file(s) outside Media Folder"),
            Some("Use \"Copy into Media Folder\" if moving libraries between computers."),
          );
        }
      }
    }
  }

  /// Opens the file picker, then imports the chosen files into `collection`.
  pub fn pick_and_import_media(&mut self, be: &dyn Backend, collection: Option<&str>) {
    match be.pick_media_files() {
      Err(err) => {
        self
          .toasts
          .report_app_error(be, &err, Some("Failed to open file picker"), self.now_ms);
      }
      Ok(paths) => self.import_media_paths(be, &paths, collection),
    }
  }

  /// Copies one media item into the Media Folder via `be`.
  pub fn copy_media_to_folder(&mut self, be: &dyn Backend, media_id: &str) {
    match be.copy_media_to_folder(media_id) {
      Err(err) => {
        self.toasts.report_app_error(
          be,
          &err,
          Some("Failed to copy media into Media Folder"),
          self.now_ms,
        );
      }
      Ok(snapshot) => {
        self.apply_media_snapshot(snapshot);
        self.status_message = "Copied media into Media Folder".to_string();
      }
    }
  }

  /// Copy items, collections and folder from a snapshot (React's repeated `set({...})`).
  pub(crate) fn apply_media_snapshot(&mut self, snapshot: MediaLibrarySnapshot) {
    self.media_items = snapshot.items;
    self.media_collections = snapshot.collections;
    self.media_folder = snapshot.media_folder;
  }
}

impl ControlState {
  /// Transcodes `media_id` to MP4 via `be`; blocks until it ends (the window uses
  /// `Studio::transcode_media`).
  pub fn transcode_media(&mut self, be: &dyn Backend, media_id: &str, keep_original: bool) {
    self.begin_transcode(media_id);
    let result = be.transcode_media(media_id, Some(keep_original));
    self.finish_transcode(be, media_id, result);
  }

  /// Shows a running job for `media_id`.
  pub fn begin_transcode(&mut self, media_id: &str) {
    self.transcode_jobs.insert(
      media_id.to_string(),
      MediaTranscodeProgress {
        media_id: media_id.to_string(),
        status: MediaTranscodeStatus::Running,
        percent: 0.0,
        output_path: None,
        message: None,
      },
    );
  }

  /// Removes the job of `media_id` and shows the new library, or the error as a toast.
  pub fn finish_transcode(
    &mut self,
    be: &dyn Backend,
    media_id: &str,
    result: AppResult<MediaLibrarySnapshot>,
  ) {
    self.transcode_jobs.remove(media_id);
    match result {
      Err(err) => {
        self
          .toasts
          .report_app_error(be, &err, Some("Media transcode failed"), self.now_ms);
      }
      Ok(snapshot) => {
        self.apply_media_snapshot(snapshot);
        self.status_message = "Transcode to MP4 complete".to_string();
      }
    }
  }

  /// Cancels the running transcode of `media_id` via `be`.
  pub fn cancel_media_transcode(&mut self, be: &dyn Backend, media_id: &str) {
    match be.cancel_media_transcode(media_id) {
      Err(err) => {
        self
          .toasts
          .report_app_error(be, &err, Some("Failed to cancel transcode"), self.now_ms);
      }
      Ok(()) => {
        self.transcode_jobs.remove(media_id);
        self.status_message = "Transcode cancelled".to_string();
      }
    }
  }

  /// Creates a media collection `name` via `be`.
  pub fn create_media_collection(&mut self, be: &dyn Backend, name: &str) {
    match be.create_media_collection(name) {
      Err(err) => {
        self.toasts.report_app_error(
          be,
          &err,
          Some("Failed to create media collection"),
          self.now_ms,
        );
      }
      Ok(snapshot) => self.apply_media_snapshot(snapshot),
    }
  }

  /// Sets the collections of `media_id` via `be`.
  pub fn set_media_item_collections(
    &mut self,
    be: &dyn Backend,
    media_id: &str,
    collections: &[String],
  ) {
    match be.set_media_collections(media_id, collections) {
      Err(err) => {
        self.toasts.report_app_error(
          be,
          &err,
          Some("Failed to assign media collections"),
          self.now_ms,
        );
      }
      Ok(snapshot) => self.apply_media_snapshot(snapshot),
    }
  }

  /// Reveals `media_id` in the file manager via `be`.
  pub fn reveal_media(&mut self, be: &dyn Backend, media_id: &str) {
    if let Err(err) = be.reveal_media(media_id) {
      self
        .toasts
        .report_app_error(be, &err, Some("Failed to reveal media file"), self.now_ms);
    }
  }

  /// Removes `media_id` from the library via `be`.
  pub fn remove_media(&mut self, be: &dyn Backend, media_id: &str) {
    match be.remove_media(media_id) {
      Err(err) => {
        self
          .toasts
          .report_app_error(be, &err, Some("Failed to remove media item"), self.now_ms);
      }
      Ok(snapshot) => {
        if self.preview_media_id.as_deref() == Some(media_id) {
          self.preview_media_id = None;
        }
        self.apply_media_snapshot(snapshot);
        self.status_message = "Removed media reference".to_string();
      }
    }
  }

  /// Sets the loop flag of `media_id` via `be`, then updates a live output that plays it.
  pub fn set_media_item_loop(&mut self, be: &dyn Backend, media_id: &str, loop_playback: bool) {
    let snapshot = match be.set_media_loop(media_id, loop_playback) {
      Err(err) => {
        self
          .toasts
          .report_app_error(be, &err, Some("Failed to update media loop"), self.now_ms);
        return;
      }
      Ok(snapshot) => snapshot,
    };
    let updated = snapshot
      .items
      .iter()
      .find(|item| item.record.id == media_id)
      .cloned();
    let verb = if loop_playback {
      "Loop enabled"
    } else {
      "Loop disabled"
    };
    self.status_message = match &updated {
      Some(item) => format!("{verb}: {}", item.record.name),
      None => verb.to_string(),
    };
    self.apply_media_snapshot(snapshot);
    let Some(item) = updated else {
      return;
    };
    let is_video = matches!(item.record.kind, MediaKind::Video);
    let is_audio = matches!(item.record.kind, MediaKind::Audio);
    let media_url = item.media_url;
    let video_on_background = is_video
      && self
        .output
        .output_state
        .background
        .as_ref()
        .is_some_and(|background| {
          matches!(background.kind, BackgroundKind::Video) && background.src == media_url
        });
    if video_on_background {
      self.output.set_output(be, |state| {
        if let Some(background) = state.background.as_mut() {
          background.loop_playback = Some(loop_playback);
        }
      });
    } else if is_audio && self.output.output_state.audio.src.as_deref() == Some(media_url.as_str())
    {
      self
        .output
        .set_output(be, |state| state.audio.loop_playback = Some(loop_playback));
    }
  }

  /// Sets the active media collection filter.
  pub fn set_media_active_collection(&mut self, collection: &str) {
    self.media_active_collection = collection.to_string();
  }

  /// Sets the media id shown in the preview.
  pub fn set_preview_media_id(&mut self, media_id: Option<String>) {
    self.preview_media_id = media_id;
  }

  /// Saves the media click behavior via `be`.
  pub fn set_media_click_behavior(&mut self, be: &dyn Backend, behavior: MediaClickBehavior) {
    let patch = json!({ "mediaClickBehavior": behavior });
    if let Err(err) = self.settings.update_library_settings(be, &patch) {
      self.toasts.report_app_error(
        be,
        &err,
        Some("Failed to save media click behavior"),
        self.now_ms,
      );
    }
  }
}

impl ControlState {
  /// Shows `item` as the live background (React `presentMediaBackground`); audio plays instead.
  ///
  /// # Side Effects
  /// Sets `status_message`; updates the output background or audio and broadcasts via `be`.
  pub fn present_media_background(
    &mut self,
    be: &dyn Backend,
    item: &MediaItem,
    options: &PresentSlideOptions,
  ) {
    if self.output_locked {
      self.status_message = "Output locked \u{2014} unlock to change live background".to_string();
      return;
    }
    if item.record.kind == MediaKind::Audio {
      self.play_media_audio(be, item);
      return;
    }
    let kind = match item.record.kind {
      MediaKind::Video => BackgroundKind::Video,
      MediaKind::Image | MediaKind::Audio => BackgroundKind::Image,
    };
    let spec = BackgroundSpec {
      kind,
      src: item.media_url.clone(),
      fit: Some(BackgroundFit::Cover),
      muted: Some(true),
      loop_playback: Some(resolve_media_loop(
        item.record.kind,
        item.record.loop_playback,
      )),
    };
    self.output.set_background(be, Some(spec), options);
    self.status_message = format!("Live Background: {}", item.record.name);
  }

  /// Plays or pauses `item` on the audio layer (React `playMediaAudio`).
  ///
  /// # Side Effects
  /// Sets `status_message`; updates the output audio and broadcasts via `be`.
  pub fn play_media_audio(&mut self, be: &dyn Backend, item: &MediaItem) {
    if self.output_locked {
      self.status_message = "Output locked \u{2014} unlock to change audio".to_string();
      return;
    }
    let prev_audio = self.output.output_state.audio.clone();
    let is_same_playing = prev_audio.src.as_deref() == Some(item.media_url.as_str())
      && prev_audio.status == AudioStatus::Playing;
    let next_status = if is_same_playing {
      AudioStatus::Paused
    } else {
      AudioStatus::Playing
    };
    let src = item.media_url.clone();
    let volume = prev_audio.volume;
    let loop_playback = resolve_media_loop(item.record.kind, item.record.loop_playback);
    self.output.set_output(be, |state| {
      state.audio = AudioState {
        src: Some(src),
        status: next_status,
        volume,
        loop_playback: Some(loop_playback),
      };
      state.cleared.audio = false;
    });
    let verb = if is_same_playing {
      "Paused Audio"
    } else {
      "Playing Audio"
    };
    self.status_message = format!("{verb}: {}", item.record.name);
  }

  /// Stores or removes a transcode job from `progress` (React `handleMediaTranscodeProgress`).
  pub fn handle_media_transcode_progress(&mut self, progress: MediaTranscodeProgress) {
    match progress.status {
      MediaTranscodeStatus::Completed
      | MediaTranscodeStatus::Cancelled
      | MediaTranscodeStatus::Error => {
        self.transcode_jobs.remove(&progress.media_id);
      }
      _ => {
        self
          .transcode_jobs
          .insert(progress.media_id.clone(), progress);
      }
    }
  }
}
