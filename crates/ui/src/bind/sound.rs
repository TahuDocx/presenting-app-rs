//! ui::bind::sound -- the live sound (React's `<audio>` host in `ControlRoot.tsx`) and the separate
//! preview sound of the Media tab (`MediaTab.tsx`).
//! Layer: ui  Rank: 4 (see `ui::bind`)
//! Invariant: the preview never changes `OutputState`; the live sound does exactly what that says.

use std::rc::Rc;

use presenting_core::audio::{AudioEvent, AudioPlayer};
use presenting_core::error::{AppError, AppErrorCode};
use presenting_core::media::{MediaItem, MediaKind};
use presenting_core::ports::Backend;
use presenting_core::types::{AudioState, AudioStatus, resolve_media_loop};
use presenting_core::workspace::StudioMode;
use slint::ComponentHandle;

use super::Studio;
use super::media::format_duration;
use super::media_preview::previewed;
use crate::state::control::ControlState;
use crate::{ControlWindow, MediaBridge};

/// The two players and what the preview pane does with its own.
pub(super) struct Sound {
  live: Box<dyn AudioPlayer>,
  preview: Box<dyn AudioPlayer>,
  item: Option<MediaItem>, // the sound in the visible pane
  status: AudioStatus,     // of the preview; `Idle` until Play or the slider is used
}

/// The sound shown in the preview pane, while that pane is on screen: React removes its player with it.
fn preview_item(state: &ControlState) -> Option<MediaItem> {
  let layout = &state.settings.machine.workspace_layout;
  let is_visible = state.mode == StudioMode::Show
    && !layout.bottom_bin_collapsed
    && layout.active_bottom_tab == "media";
  previewed(state).filter(|item| is_visible && item.record.kind == MediaKind::Audio)
}

impl Sound {
  pub(super) fn new(live: Box<dyn AudioPlayer>, preview: Box<dyn AudioPlayer>) -> Self {
    Self {
      live,
      preview,
      item: None,
      status: AudioStatus::Idle,
    }
  }

  /// Make both players do what the state says.
  pub(super) fn follow(&mut self, state: &ControlState) {
    self.live.apply(&state.output.output_state.audio);
    let id = |item: &Option<MediaItem>| item.as_ref().map(|item| item.record.id.clone());
    let item = preview_item(state);
    if id(&item) != id(&self.item) {
      self.status = AudioStatus::Idle;
    }
    self.item = item;
    self.apply_preview();
  }

  fn apply_preview(&mut self) {
    let looping =
      |item: &MediaItem| resolve_media_loop(item.record.kind, item.record.loop_playback);
    self.preview.apply(&AudioState {
      src: self.item.as_ref().map(|item| item.media_url.clone()),
      status: self.status,
      volume: 1.0,
      loop_playback: self.item.as_ref().map(looping),
    });
  }

  fn toggle_preview(&mut self) {
    if self.item.is_some() {
      self.status = match self.status {
        AudioStatus::Playing => AudioStatus::Paused,
        AudioStatus::Idle | AudioStatus::Paused => AudioStatus::Playing,
      };
      self.apply_preview();
    }
  }

  /// Move the preview to the whole second nearest to `seconds`, as React's slider with steps of 1.
  fn seek_preview(&mut self, seconds: f32) {
    let seconds = f64::from(seconds.round());
    if self.item.is_none() || seconds == self.position_sec().round() {
      return;
    }
    if self.status == AudioStatus::Idle {
      self.status = AudioStatus::Paused;
      self.apply_preview();
    }
    self.preview.seek(seconds);
  }

  fn position_sec(&self) -> f64 {
    if self.status == AudioStatus::Idle {
      0.0
    } else {
      self.preview.position_sec()
    }
  }

  /// Copy the preview's place to the pane.
  pub(super) fn show(&self, window: &ControlWindow) {
    let bridge = window.global::<MediaBridge>();
    let duration = self.item.as_ref().and_then(|item| item.record.duration_sec);
    let length = duration.unwrap_or(1.0).round().max(1.0);
    let position = self.position_sec();
    bridge.set_preview_playing(self.status == AudioStatus::Playing);
    bridge.set_preview_length(length as f32);
    bridge.set_preview_position(position.round().min(length) as f32);
    bridge.set_preview_time(format_duration(Some(position)).into());
  }

  /// What the live player reported; the preview's report is used up here and gives its error text.
  pub(super) fn poll(&mut self) -> (Option<AudioEvent>, Option<(String, String)>) {
    let failed = match self.preview.poll() {
      None => None,
      Some(AudioEvent::Ended) => {
        self.status = AudioStatus::Paused;
        self.apply_preview();
        None
      }
      Some(AudioEvent::Failed(reason)) => {
        self.status = AudioStatus::Idle;
        self.apply_preview();
        let name = self.item.as_ref().map(|item| item.record.name.clone());
        Some((name.unwrap_or_default(), reason))
      }
    };
    (self.live.poll(), failed)
  }
}

/// The live sound ended or failed by itself: nothing is live any more.
pub(super) fn finish_live(state: &mut ControlState, be: &dyn Backend, event: AudioEvent) {
  let audio = &state.output.output_state.audio;
  let playing = audio.status == AudioStatus::Playing;
  let stops = match event {
    AudioEvent::Ended => playing && audio.loop_playback != Some(true),
    AudioEvent::Failed(reason) => {
      let item = state
        .media_items
        .iter()
        .find(|item| Some(item.media_url.as_str()) == audio.src.as_deref());
      let name = item.map_or_else(|| "the sound".to_string(), |item| item.record.name.clone());
      report(state, be, &name, &reason);
      true
    }
  };
  if stops {
    let set_idle = |state: &mut presenting_core::types::OutputState| {
      state.audio.status = AudioStatus::Idle;
    };
    state.output.set_output(be, set_idle);
  }
}

/// Tell the user why `name` does not play.
pub(super) fn report(state: &mut ControlState, be: &dyn Backend, name: &str, reason: &str) {
  let message = format!("Could not play \"{name}\"");
  let error = AppError::new(AppErrorCode::MediaFailed, message).with_detail(reason);
  let now_ms = state.now_ms;
  state.toasts.report_app_error(be, &error, None, now_ms);
}

/// Connect the pane's Play button and slider.
pub(super) fn wire(window: &ControlWindow, studio: &Rc<Studio>) {
  let bridge = window.global::<MediaBridge>();
  let st = Rc::clone(studio);
  bridge.on_preview_play_clicked(move || st.with_sound(Sound::toggle_preview));
  let st = Rc::clone(studio);
  bridge.on_preview_scrubbed(move |seconds| st.with_sound(|sound| sound.seek_preview(seconds)));
}
