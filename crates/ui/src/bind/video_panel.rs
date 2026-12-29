//! ui::bind::video_panel -- the player in place of the slides for a video of the service (React
//! `VideoPlayerPanel.tsx`).
//! Layer: ui  Rank: 4 (see `ui::bind`)
//! Invariant: the buttons change only the live video; before Present nothing of the item is on the output.

use std::rc::Rc;
use std::time::Duration;

use presenting_core::ports::Backend;
use presenting_core::service::ServiceItem;
use presenting_core::types::{OutputState, ShowState, VideoPlaybackState, VideoPlaybackStatus};
use presenting_core::video_sync::{
  extrapolate_position_sec, format_clock, is_video_service_item, resolve_service_video_src,
  start_playback,
};
use slint::{ComponentHandle, Image, Timer};

use super::Studio;
use super::video_host::live_video;
use crate::state::control::ControlState;
use crate::{ControlWindow, VideoBridge};

/// A dragged seek bar moves the video at most this often.
const SEEK_EVERY: Duration = Duration::from_millis(33);
/// Step of the volume slider in percent.
const VOLUME_STEP: f32 = 5.0;

/// The selected item of the service when it is a video. Slides that were opened from a tab since then come
/// before it.
fn selected_video(state: &ControlState) -> Option<&ServiceItem> {
  let id = state.active_service_item_id.as_deref();
  let id = id.filter(|_| state.active_deck.is_none())?;
  let items = &state.active_playlist.as_ref()?.items;
  let item = items.iter().find(|item| item.id == id);
  item.filter(|item| is_video_service_item(item))
}

/// The live video when it is the one of the panel.
fn shown_video(state: &ControlState) -> Option<&VideoPlaybackState> {
  let src = resolve_service_video_src(selected_video(state)?, &state.media_items).src?;
  live_video(state).filter(|video| video.src == src)
}

/// What the panel shows before its video is live: the first picture, as it would be on the output.
pub(super) fn poster_state(state: &ControlState) -> Option<OutputState> {
  let item = selected_video(state)?;
  if shown_video(state).is_some() {
    return None;
  }
  let src = resolve_service_video_src(item, &state.media_items).src;
  let video = src.map(|src| VideoPlaybackState {
    status: VideoPlaybackStatus::Paused,
    ..start_playback(&src, 1.0, 0.0)
  });
  Some(OutputState {
    idle_output: Some(None),
    show_state: ShowState::Program,
    video_playback: Some(video),
    ..state.output.output_state.clone()
  })
}

/// Ask for the first picture again.
pub(super) fn show_poster_again(window: &ControlWindow) {
  let bridge = window.global::<VideoBridge>();
  bridge.set_poster_revision(bridge.get_poster_revision().wrapping_add(1));
}

/// Width of the live picture in the panel, 0 while there is none.
pub(super) fn live_width(window: &ControlWindow) -> f32 {
  let bridge = window.global::<VideoBridge>();
  if bridge.get_open() && !bridge.get_badge().is_empty() {
    bridge.get_stage_width()
  } else {
    0.0
  }
}

/// Connect the panel's callbacks.
pub(super) fn wire(window: &ControlWindow, studio: &Rc<Studio>) {
  let bridge = window.global::<VideoBridge>();
  let on_click = |action: fn(&mut ControlState, &dyn Backend)| {
    let st = Rc::clone(studio);
    let weak = window.as_weak();
    move || {
      if let Some(window) = weak.upgrade() {
        window.invoke_focus_keys(); // so that Space and the arrow keys reach the video
      }
      st.dispatch(action);
    }
  };
  bridge.on_present_clicked(on_click(|state, be| {
    if let Some(item) = selected_video(state).cloned() {
      state.video_present(be, &item);
    }
  }));
  bridge.on_play_clicked(on_click(|state, be| {
    let status = shown_video(state).map(|video| video.status);
    if status == Some(VideoPlaybackStatus::Playing) {
      state.video_pause(be);
    } else {
      state.video_play(be);
    }
  }));
  bridge.on_loop_clicked(on_click(|state, be| {
    let is_looping = shown_video(state).is_some_and(|video| video.loop_playback);
    state.video_set_loop(be, !is_looping);
  }));
  bridge.on_mute_clicked(on_click(|state, be| {
    let is_muted = shown_video(state).is_some_and(|video| video.muted);
    state.video_set_muted(be, !is_muted);
  }));
  let st = Rc::clone(studio);
  bridge.on_volume_changed(move |percent| {
    let percent = (percent / VOLUME_STEP).round() * VOLUME_STEP;
    st.dispatch(move |state, be| state.video_set_volume(be, f64::from(percent) / 100.0));
  });
  let me = Rc::downgrade(studio);
  bridge.on_sought(move |seconds| {
    let Some(st) = me.upgrade() else {
      return;
    };
    let seconds = (f64::from(seconds) * 10.0).round() / 10.0;
    if st.wanted_place.replace(Some(seconds)).is_some() {
      return; // the timer below takes this one
    }
    let me = me.clone();
    Timer::single_shot(SEEK_EVERY, move || {
      if let Some(st) = me.upgrade()
        && let Some(seconds) = st.wanted_place.take()
      {
        st.dispatch(move |state, be| state.video_seek(be, seconds));
      }
    });
  });
  let st = Rc::clone(studio);
  bridge.on_stage_resized(move || st.draw_stage());
  let st = Rc::clone(studio);
  let weak = window.as_weak();
  bridge.on_poster(move |width, _revision| {
    let scale = weak.upgrade().map(|window| window.window().scale_factor());
    let width = (width * scale.unwrap_or(1.0)).round() as u32;
    if width == 0 {
      Image::default()
    } else {
      st.poster_picture(width)
    }
  });
}

/// Copy the state to the panel's properties.
pub(super) fn refresh(window: &ControlWindow, state: &ControlState) {
  let bridge = window.global::<VideoBridge>();
  let item = selected_video(state);
  bridge.set_open(item.is_some());
  let Some(item) = item else {
    return;
  };
  let video = shown_video(state);
  let status = video.map(|video| video.status);
  bridge.set_title(item.title.as_str().into());
  let badge = match status {
    None => "",
    Some(VideoPlaybackStatus::Ended) => "Ended",
    Some(_) => "Live",
  };
  bridge.set_badge(badge.into());
  bridge.set_other_live(video.is_none() && live_video(state).is_some());
  bridge.set_error(state.video_error.as_deref().unwrap_or_default().into());
  bridge.set_playing(status == Some(VideoPlaybackStatus::Playing));
  bridge.set_looping(video.is_some_and(|video| video.loop_playback));
  bridge.set_muted(video.is_some_and(|video| video.muted));
  let volume = video.map_or(state.video_volume, |video| video.volume);
  bridge.set_volume((volume * 100.0).round() as f32);
  let length = video.map_or(0.0, |video| video.duration_sec);
  bridge.set_length(length as f32);
  bridge.set_total(format_clock(length).into());
  show_place(&bridge, video, state.now_ms);
}

/// Time went on: move the seek bar of a playing video.
pub(super) fn tick(window: &ControlWindow, state: &ControlState, now_ms: i64) {
  let bridge = window.global::<VideoBridge>();
  if bridge.get_open() && bridge.get_playing() {
    show_place(&bridge, shown_video(state), now_ms);
  }
}

fn show_place(bridge: &VideoBridge, video: Option<&VideoPlaybackState>, now_ms: i64) {
  let place = video.map_or(0.0, |video| extrapolate_position_sec(video, now_ms as f64));
  bridge.set_position(place as f32);
  bridge.set_elapsed(format_clock(place).into());
}
