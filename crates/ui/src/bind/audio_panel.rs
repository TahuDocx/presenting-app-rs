//! ui::bind::audio_panel -- the player of the live sound at the bottom of the center panel (not in React).
//! Layer: ui  Rank: 4 (see `ui::bind`)
//! Invariant: its place comes from the player of the live sound, never from the state.

use std::rc::Rc;

use presenting_core::ports::Backend;
use presenting_core::types::AudioStatus;
use presenting_core::video_sync::format_clock;
use slint::ComponentHandle;

use super::Studio;
use crate::state::control::ControlState;
use crate::state::output::ClearLayerTarget;
use crate::{AudioBridge, ControlWindow};

/// Step of the volume slider in percent.
const VOLUME_STEP: f32 = 5.0;

/// Connect the player's callbacks.
pub(super) fn wire(window: &ControlWindow, studio: &Rc<Studio>) {
  let bridge = window.global::<AudioBridge>();
  let on_click = |action: fn(&mut ControlState, &dyn Backend)| {
    let st = Rc::clone(studio);
    let weak = window.as_weak();
    move || {
      if let Some(window) = weak.upgrade() {
        window.invoke_focus_keys(); // so that Space still reaches the slides or the video
      }
      st.dispatch(action);
    }
  };
  bridge.on_play_clicked(on_click(ControlState::audio_toggle));
  bridge.on_stop_clicked(on_click(|state, be| {
    state.output.clear_layer(be, ClearLayerTarget::Audio);
  }));
  bridge.on_loop_clicked(on_click(ControlState::audio_toggle_loop));
  bridge.on_mute_clicked(on_click(|state, be| {
    state.audio_set_muted(be, !state.is_audio_muted);
  }));
  let st = Rc::clone(studio);
  bridge.on_volume_changed(move |percent| {
    let percent = (percent / VOLUME_STEP).round() * VOLUME_STEP;
    st.dispatch(move |state, be| state.audio_set_volume(be, f64::from(percent) / 100.0));
  });
  let st = Rc::clone(studio);
  bridge.on_sought(move |seconds| st.with_sound(|sound| sound.seek_live(seconds)));
}

/// Copy the state to the player's properties.
pub(super) fn refresh(window: &ControlWindow, state: &ControlState) {
  let bridge = window.global::<AudioBridge>();
  let audio = &state.output.output_state.audio;
  let is_open = audio.src.is_some() && audio.status != AudioStatus::Idle;
  bridge.set_open(is_open);
  if !is_open {
    return;
  }
  bridge.set_title(state.live_audio_name().into());
  bridge.set_playing(audio.status == AudioStatus::Playing);
  bridge.set_looping(audio.loop_playback == Some(true));
  bridge.set_muted(state.is_audio_muted);
  bridge.set_volume((state.audio_volume * 100.0).round() as f32);
  let length = state.live_audio_length();
  bridge.set_length(length.unwrap_or(0.0) as f32);
  let total = length.map_or_else(|| "--:--".to_string(), format_clock);
  bridge.set_total(total.into());
}

/// Show that the live sound is at `seconds`.
pub(super) fn show_place(window: &ControlWindow, seconds: f64) {
  let bridge = window.global::<AudioBridge>();
  if bridge.get_open() {
    bridge.set_position(seconds as f32);
    bridge.set_elapsed(format_clock(seconds).into());
  }
}
