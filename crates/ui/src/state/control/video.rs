//! presenting_ui::state::control::video -- Service video presentation, transport, shortcut, fail, and stop.
//! Layer: ui  Rank: 3 (pure state; `core` types and `core::ports` only; no Slint, services, or std::fs)
//! Invariant: matches React `control-store.ts` lines 636-654, 1696-1788.

use presenting_core::ports::Backend;
use presenting_core::service::{ServiceItem, ServiceItemKind};
use presenting_core::service_plan::find_next_presentable_service_item;
use presenting_core::types::{VideoPlaybackState, VideoPlaybackStatus};
use presenting_core::video_sync::{
  SEEK_STEP_SEC, VideoKey, extrapolate_position_sec, resolve_service_video_src, resolve_video_key,
  start_playback, with_duration, with_ended, with_pause, with_play, with_reported_time, with_seek,
};

use super::ControlState;

impl ControlState {
  /// Whether a service video is on the output, playing or not.
  #[must_use]
  pub fn is_video_live(&self) -> bool {
    matches!(self.output.output_state.video_playback, Some(Some(_)))
  }

  /// The item of the open service whose video is live; another one may be selected to look at it.
  #[must_use]
  pub fn live_video_item(&self) -> Option<&ServiceItem> {
    let id = self.live_video_item_id.as_deref();
    self.service_item(id.filter(|_| self.is_video_live())?)
  }

  /// Id of the item that is on: the live video's, else the selected one. The next item counts from it.
  #[must_use]
  pub fn current_service_item_id(&self) -> Option<&str> {
    let live = self.live_video_item().map(|item| item.id.as_str());
    live.or(self.active_service_item_id.as_deref())
  }

  /// Presents a service video item onto the live output.
  pub fn video_present(&mut self, be: &dyn Backend, item: &ServiceItem) {
    if self.output_locked {
      self.status_message = "Output locked \u{2014} unlock to play video".to_string();
      return;
    }
    let resolved = resolve_service_video_src(item, &self.media_items);
    let Some(src) = resolved.src else {
      self.video_error = resolved.error;
      return;
    };
    self.video_error = None;
    self.live_video_item_id = Some(item.id.clone());
    self.status_message = format!("Playing Video: {}", item.title);
    // Re-presenting while a video is live must still make the host seek back to 0, so `seek_rev` keeps growing.
    let previous = self.output.output_state.video_playback.clone().flatten();
    let mut fresh = start_playback(&src, self.video_volume, self.now_ms as f64);
    if let Some(prev) = previous {
      fresh.seek_rev = prev.seek_rev + 1;
    }
    self.output.set_video_playback(be, Some(fresh));
  }

  /// Resumes or restarts the live service video.
  pub fn video_play(&mut self, be: &dyn Backend) {
    self.update_live_video(be, with_play);
  }

  /// Pauses the live service video at its extrapolated position.
  pub fn video_pause(&mut self, be: &dyn Backend) {
    self.update_live_video(be, with_pause);
  }

  /// Seeks the live service video to `sec` seconds.
  pub fn video_seek(&mut self, be: &dyn Backend, sec: f64) {
    self.update_live_video(be, |pb, now| with_seek(pb, sec, now));
  }

  /// Sets loop playback on the live service video.
  pub fn video_set_loop(&mut self, be: &dyn Backend, loop_playback: bool) {
    self.update_live_video(be, |pb, _| VideoPlaybackState {
      loop_playback,
      ..pb.clone()
    });
  }

  /// Sets the persisted service video volume and updates any live video.
  pub fn video_set_volume(&mut self, be: &dyn Backend, volume: f64) {
    let clamped = (if volume.is_finite() { volume } else { 0.0 }).clamp(0.0, 1.0);
    self.video_volume = clamped;
    self.update_live_video(be, |pb, _| VideoPlaybackState {
      volume: clamped,
      ..pb.clone()
    });
  }

  /// Sets muted state on the live service video.
  pub fn video_set_muted(&mut self, be: &dyn Backend, muted: bool) {
    self.update_live_video(be, |pb, _| VideoPlaybackState {
      muted,
      ..pb.clone()
    });
  }

  /// Records a playback position heartbeat from the host video element.
  pub fn video_report_time(&mut self, be: &dyn Backend, sec: f64) {
    self.update_live_video(be, |pb, now| with_reported_time(pb, sec, now));
  }

  /// Records the duration reported by the host video element metadata.
  pub fn video_set_duration(&mut self, be: &dyn Backend, sec: f64) {
    self.update_live_video(be, |pb, _| with_duration(pb, sec));
  }

  /// Handles the host video element reaching the end of playback.
  pub fn video_ended(&mut self, be: &dyn Backend) {
    // Only a playing video can end; a late `ended` after pause/stop must not change anything.
    let is_playing = self
      .output
      .output_state
      .video_playback
      .as_ref()
      .and_then(Option::as_ref)
      .is_some_and(|pb| pb.status == VideoPlaybackStatus::Playing);
    if !is_playing {
      return;
    }
    self.update_live_video(be, with_ended);
  }

  /// Records a service video error and stops any live video.
  pub fn video_fail(&mut self, be: &dyn Backend, message: &str) {
    self.video_error = Some(message.to_string());
    self.status_message = message.to_string();
    if self
      .output
      .output_state
      .video_playback
      .as_ref()
      .and_then(Option::as_ref)
      .is_some()
    {
      self.output.set_video_playback(be, None);
    }
  }

  /// Handles keyboard shortcuts while a service video is live; returns `true` when consumed.
  pub fn handle_video_shortcut(&mut self, be: &dyn Backend, key: &str, code: &str) -> bool {
    let Some(live) = self.output.output_state.video_playback.clone().flatten() else {
      return false;
    };
    let Some(action) = resolve_video_key(key, code) else {
      return false;
    };
    match action {
      VideoKey::Toggle => {
        if live.status == VideoPlaybackStatus::Playing {
          self.video_pause(be);
        } else {
          self.video_play(be);
        }
      }
      VideoKey::SeekForward => {
        let current = extrapolate_position_sec(&live, self.now_ms as f64);
        self.video_seek(be, current + SEEK_STEP_SEC);
      }
      VideoKey::SeekBack => {
        let current = extrapolate_position_sec(&live, self.now_ms as f64);
        self.video_seek(be, current - SEEK_STEP_SEC);
      }
    }
    true
  }

  /// Stops the live service video if one is active.
  pub fn video_stop(&mut self, be: &dyn Backend) {
    if self
      .output
      .output_state
      .video_playback
      .as_ref()
      .and_then(Option::as_ref)
      .is_some()
    {
      self.output.set_video_playback(be, None);
    }
  }

  /// Advances to the next presentable service item when a video finishes (React `videoAdvanceItem`).
  pub fn video_advance_item(&mut self, be: &dyn Backend) {
    let next = self
      .active_playlist
      .as_ref()
      .and_then(|playlist| {
        find_next_presentable_service_item(&playlist.items, self.current_service_item_id())
      })
      .cloned();
    let Some(next) = next else {
      self.status_message = "End of service playlist".to_string();
      return;
    };
    self.video_stop(be);
    let async_select = (next.kind == ServiceItemKind::Song
      && next.song_slug.as_deref().is_some_and(|s| !s.is_empty()))
      || (next.kind == ServiceItemKind::Presentation
        && next
          .presentation_slug
          .as_deref()
          .is_some_and(|s| !s.is_empty()));
    let advanced_status = format!("Advanced to: {}", next.title);
    if async_select {
      self.status_message = advanced_status;
      self.advance_to_service_item(be, &next.id);
    } else {
      self.advance_to_service_item(be, &next.id);
      self.status_message = advanced_status;
    }
  }

  fn update_live_video(
    &mut self,
    be: &dyn Backend,
    transform: impl FnOnce(&VideoPlaybackState, f64) -> VideoPlaybackState,
  ) -> bool {
    let Some(live) = self.output.output_state.video_playback.clone().flatten() else {
      return false;
    };
    let next = transform(&live, self.now_ms as f64);
    self.output.set_video_playback(be, Some(next));
    true
  }
}
