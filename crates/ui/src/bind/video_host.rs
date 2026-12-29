//! ui::bind::video_host -- the sound of the live service video, which is the clock for its picture (React
//! `VideoPlaybackHost.tsx`).
//! Layer: ui  Rank: 4 (see `ui::bind`)
//! Invariant: this is the only place where a service video is heard.

use presenting_core::audio::{AudioEvent, AudioPlayer};
use presenting_core::ports::Backend;
use presenting_core::types::{
  AudioState, AudioStatus, OutputState, VideoPlaybackState, VideoPlaybackStatus,
};
use presenting_core::video_sync::{HEARTBEAT_MS, extrapolate_position_sec};

use super::sound;
use crate::state::control::ControlState;

/// The published clock is corrected when the sound is this far from it. React allows 250 ms, but there
/// sound and picture come from one player.
const MAX_DRIFT_SEC: f64 = 0.04;
/// React's text for a video that does not play.
const FAILED: &str = "Video could not be played";

/// What the sound tells about the live video.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Report {
  /// Its length in seconds.
  Length(f64),
  /// Its real place in seconds.
  Place(f64),
  Ended,
  /// Why it does not play.
  Failed(String),
}

/// The player with what it was told last.
pub(super) struct VideoHost {
  player: Box<dyn AudioPlayer>,
  src: Option<String>,
  seek_rev: u64,
  is_playing: bool,
  /// The place where the sound was told to begin, until it is heard.
  waits_at: Option<f64>,
  /// When the published clock is compared again.
  next_check_ms: i64,
}

/// The live service video.
pub(super) fn live_video(state: &ControlState) -> Option<&VideoPlaybackState> {
  state.output.output_state.video_playback.as_ref()?.as_ref()
}

impl VideoHost {
  pub(super) fn new(player: Box<dyn AudioPlayer>) -> Self {
    Self {
      player,
      src: None,
      seek_rev: 0,
      is_playing: false,
      waits_at: None,
      next_check_ms: 0,
    }
  }

  /// Make the player do what the state says.
  pub(super) fn follow(&mut self, state: &ControlState) {
    let Some(video) = live_video(state) else {
      self.player.apply(&AudioState {
        src: None,
        status: AudioStatus::Idle,
        volume: 1.0,
        loop_playback: None,
      });
      (self.src, self.waits_at, self.is_playing) = (None, None, false);
      return;
    };
    let is_playing = video.status == VideoPlaybackStatus::Playing;
    self.player.apply(&AudioState {
      src: Some(video.src.clone()),
      status: if is_playing {
        AudioStatus::Playing
      } else {
        AudioStatus::Paused
      },
      volume: if video.muted { 0.0 } else { video.volume },
      loop_playback: Some(video.loop_playback),
    });
    let is_new = self.src.as_ref() != Some(&video.src);
    let is_jump = self.seek_rev != video.seek_rev;
    let begins_at_0 = is_new && video.position_sec == 0.0; // by itself
    if (is_new || is_jump) && !begins_at_0 {
      self.player.seek(video.position_sec);
    }
    if !is_playing {
      self.waits_at = None;
    } else if is_new || is_jump || !self.is_playing {
      self.waits_at = Some(self.player.position_sec());
    }
    self.src = Some(video.src.clone());
    self.seek_rev = video.seek_rev;
    self.is_playing = is_playing;
  }

  /// Whether the sound was told to play and is not heard yet: call `poll` often.
  pub(super) fn is_starting(&self) -> bool {
    self.waits_at.is_some()
  }

  /// `output` with its video standing where the sound will begin, until that is heard: otherwise the
  /// picture would run ahead and come back.
  pub(super) fn hold(&self, output: &OutputState) -> Option<OutputState> {
    let place = self.waits_at?;
    let video = output.video_playback.as_ref()?.as_ref()?;
    Some(OutputState {
      video_playback: Some(Some(VideoPlaybackState {
        status: VideoPlaybackStatus::Paused,
        position_sec: place,
        ..video.clone()
      })),
      ..output.clone()
    })
  }

  /// The next thing to tell the state at `now_ms`; call it until there is none.
  pub(super) fn poll(&mut self, state: &ControlState, now_ms: i64) -> Option<Report> {
    let event = self.player.poll();
    let video = live_video(state)?;
    match event {
      Some(AudioEvent::Failed(reason)) => {
        self.waits_at = None;
        return Some(Report::Failed(reason));
      }
      Some(AudioEvent::Ended) if self.is_playing => {
        self.waits_at = None;
        return Some(Report::Ended);
      }
      _ => {}
    }
    if video.duration_sec <= 0.0
      && let Some(length) = self.player.duration_sec()
    {
      return Some(Report::Length(length));
    }
    if !self.is_playing {
      return None;
    }
    let place = self.player.position_sec();
    match self.waits_at {
      Some(start) if start == place => return None,
      None if now_ms < self.next_check_ms => return None,
      _ => {}
    }
    self.waits_at = None;
    self.next_check_ms = now_ms + HEARTBEAT_MS as i64;
    let drift = (place - extrapolate_position_sec(video, now_ms as f64)).abs();
    let drift = if video.loop_playback && video.duration_sec > 0.0 {
      drift.min((video.duration_sec - drift).abs()) // one of them has begun the next round
    } else {
      drift
    };
    (drift > MAX_DRIFT_SEC).then_some(Report::Place(place))
  }
}

/// Hand `report` over to the state.
pub(super) fn apply(state: &mut ControlState, be: &dyn Backend, report: Report) {
  match report {
    Report::Length(seconds) => state.video_set_duration(be, seconds),
    Report::Place(seconds) => state.video_report_time(be, seconds),
    Report::Ended => state.video_ended(be),
    Report::Failed(reason) => {
      let item = state.live_video_item();
      let name = item.map_or_else(|| "the video".to_string(), |item| item.title.clone());
      let is_selected = state.current_service_item_id() == state.active_service_item_id.as_deref();
      sound::report(state, be, &name, &reason);
      state.video_fail(be, FAILED);
      if !is_selected {
        state.video_error = None; // the player shows another video, which is fine
      }
    }
  }
}
