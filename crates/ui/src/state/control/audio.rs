//! presenting_ui::state::control::audio -- The live sound: pause, volume, mute, loop and its name (not in React).
//! Layer: ui  Rank: 3 (pure state; `core` types and `core::ports` only; no Slint, services, or std::fs)
//! Invariant: `OutputState.audio.volume` is what is heard: 0 while muted, else `audio_volume`.

use presenting_core::media::MediaItem;
use presenting_core::ports::Backend;
use presenting_core::types::AudioStatus;

use super::ControlState;

impl ControlState {
  /// The library's item of the live sound.
  fn live_audio_item(&self) -> Option<&MediaItem> {
    let src = self.output.output_state.audio.src.as_deref()?;
    self.media_items.iter().find(|item| item.media_url == src)
  }

  /// Name of the live sound: its title in the open service, else its name in the library.
  #[must_use]
  pub fn live_audio_name(&self) -> String {
    let src = self.output.output_state.audio.src.as_deref();
    let media = self.live_audio_item().map(|item| &item.record);
    let playlist = self.active_playlist.as_ref();
    let mut rows = playlist.into_iter().flat_map(|playlist| &playlist.items);
    let row = rows.find(|row| match (&row.media_id, media) {
      (Some(id), Some(media)) => *id == media.id,
      _ => src.is_some() && row.media_src.as_deref() == src,
    });
    let title = row.map(|row| row.title.clone());
    let name = title.or_else(|| media.map(|media| media.name.clone()));
    name.unwrap_or_else(|| "Audio".to_string())
  }

  /// Length of the live sound in seconds, when the library knows it.
  #[must_use]
  pub fn live_audio_length(&self) -> Option<f64> {
    let length = self.live_audio_item()?.record.duration_sec;
    length.filter(|seconds| *seconds > 0.0)
  }

  /// Pauses the live sound, or lets a paused one go on.
  ///
  /// # Side Effects
  /// Sets `status_message`; broadcasts the output via `be`.
  pub fn audio_toggle(&mut self, be: &dyn Backend) {
    if self.output_locked {
      self.status_message = "Output locked \u{2014} unlock to change audio".to_string();
      return;
    }
    let (status, verb) = match self.output.output_state.audio.status {
      AudioStatus::Playing => (AudioStatus::Paused, "Paused Audio"),
      AudioStatus::Paused => (AudioStatus::Playing, "Playing Audio"),
      AudioStatus::Idle => return,
    };
    self
      .output
      .set_output(be, |state| state.audio.status = status);
    self.status_message = format!("{verb}: {}", self.live_audio_name());
  }

  /// Sets the volume of sounds (0 to 1); a muted sound stays silent.
  ///
  /// # Side Effects
  /// Broadcasts the output via `be` when another volume is heard.
  pub fn audio_set_volume(&mut self, be: &dyn Backend, volume: f64) {
    self.audio_volume = (if volume.is_finite() { volume } else { 0.0 }).clamp(0.0, 1.0);
    self.apply_audio_volume(be);
  }

  /// Mutes sounds, or lets them be heard at their volume again.
  ///
  /// # Side Effects
  /// As `audio_set_volume`.
  pub fn audio_set_muted(&mut self, be: &dyn Backend, muted: bool) {
    self.is_audio_muted = muted;
    self.apply_audio_volume(be);
  }

  fn apply_audio_volume(&mut self, be: &dyn Backend) {
    let heard = if self.is_audio_muted {
      0.0
    } else {
      self.audio_volume
    };
    if self.output.output_state.audio.volume != heard {
      self
        .output
        .set_output(be, |state| state.audio.volume = heard);
    }
  }

  /// Turns the loop of the live sound on or off. For a sound of the library that is the saved loop, as in the menus.
  ///
  /// # Side Effects
  /// As `set_media_item_loop`; for another sound only broadcasts the output via `be`.
  pub fn audio_toggle_loop(&mut self, be: &dyn Backend) {
    let looping = self.output.output_state.audio.loop_playback != Some(true);
    match self.live_audio_item().map(|item| item.record.id.clone()) {
      Some(id) => self.set_media_item_loop(be, &id, looping),
      None => self
        .output
        .set_output(be, |state| state.audio.loop_playback = Some(looping)),
    }
  }
}
