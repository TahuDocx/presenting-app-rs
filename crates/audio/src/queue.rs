//! presenting_audio::queue -- Decoded samples waiting for the sound device.
//! Layer: audio  Rank: 0 (depends only on core)
//! Invariant: samples are interleaved stereo; a block of an older session is never played.

use std::collections::VecDeque;

use presenting_core::audio::AudioEvent;

/// Channels of every sample block.
pub const CHANNELS: usize = 2;

/// One piece of the queue.
enum Block {
  Samples(Vec<f32>),
  /// The file ends here; whether it starts again is decided when this is reached.
  End,
}

/// The samples of the loaded sound, and how to play them.
#[derive(Default)]
pub struct SampleQueue {
  session: u64,
  blocks: VecDeque<Block>,
  used: usize, // samples of the first block that were played
  waiting: usize,
  playing: bool,
  looping: bool,
  volume: f32,
  start_sec: f64, // where `frames` counts from
  frames: u64,
  rate: u32, // frames per second; 0 until the device is known
  heard: bool,
  is_loaded: bool, // from `begin` to `stop`
  is_over: bool,
  event: Option<AudioEvent>,
  missed: u64,
  is_device_lost: bool,
  outlives_device: bool,
  length_sec: Option<f64>,
  fade_sec: f64,
  tail: VecDeque<f32>,  // the fading rest of a stopped sound, volume included
  tail_is_paused: bool, // the rest is of the loaded sound, which can go on
}

impl SampleQueue {
  /// Drop everything and expect samples from `seconds` on. Returns the session those must name.
  pub fn begin(&mut self, seconds: f64) -> u64 {
    self.fade_out();
    self.tail_is_paused = false;
    self.clear(seconds);
    self.is_loaded = true;
    self.session
  }

  /// Drop everything; nothing is played until `begin`.
  pub fn stop(&mut self) {
    self.fade_out();
    self.tail_is_paused = false;
    self.clear(0.0);
    self.playing = false;
  }

  /// Let a sound that is stopped, paused or replaced fade out for `seconds`; its own end does not fade.
  pub fn set_fade(&mut self, seconds: f64) {
    self.fade_sec = seconds;
  }

  /// Whether a stopped sound is still heard.
  #[must_use]
  pub fn is_fading(&self) -> bool {
    !self.tail.is_empty()
  }

  /// Set the frames per second of the samples.
  pub fn set_rate(&mut self, rate: u32) {
    self.rate = rate;
  }

  /// Play or pause.
  pub fn set_playing(&mut self, playing: bool) {
    if self.playing && !playing {
      self.fade_out();
      self.tail_is_paused = true;
    } else if playing && self.tail_is_paused {
      self.tail.clear(); // the sound goes on from where the fade began
      self.tail_is_paused = false;
    }
    self.playing = playing;
  }

  /// Copy the next samples of a sound that is heard now to `tail`, falling to silence.
  fn fade_out(&mut self) {
    if !self.playing || self.is_over || !self.heard {
      return;
    }
    let looping = self.looping;
    let next = self
      .blocks
      .iter()
      .take_while(|block| looping || matches!(block, Block::Samples(_)))
      .flat_map(|block| match block {
        Block::Samples(samples) => samples.as_slice(),
        Block::End => &[],
      });
    let wanted = (self.fade_sec * f64::from(self.rate)) as usize * CHANNELS;
    let rest: Vec<f32> = next.skip(self.used).take(wanted).copied().collect();
    let frames = (rest.len() / CHANNELS) as f32;
    if self.tail.len() < rest.len() {
      self.tail.resize(rest.len(), 0.0);
    }
    for (index, (to, sample)) in self.tail.iter_mut().zip(rest).enumerate() {
      let left = 1.0 - (index / CHANNELS) as f32 / frames;
      *to += sample * self.volume * left * left;
    }
  }

  /// Start again at the end of the file; counts until the end is played, not only when it is read.
  pub fn set_looping(&mut self, looping: bool) {
    self.looping = looping;
  }

  /// Loudness from 0 to 1; other values are clamped.
  pub fn set_volume(&mut self, volume: f64) {
    self.volume = volume.clamp(0.0, 1.0) as f32;
  }

  /// Add samples of `session`.
  pub fn push(&mut self, session: u64, samples: Vec<f32>) {
    if session == self.session && !self.is_over {
      self.waiting += samples.len();
      self.blocks.push_back(Block::Samples(samples));
    }
  }

  /// Mark the end of the file.
  pub fn push_end(&mut self, session: u64) {
    if session == self.session && !self.is_over {
      self.blocks.push_back(Block::End);
    }
  }

  /// Stop because `session` cannot go on; `poll` tells `message`.
  pub fn fail(&mut self, session: u64, message: String) {
    if session == self.session && !self.is_over {
      self.finish(AudioEvent::Failed(message));
    }
  }

  /// Keep the loaded sound when the device is lost: the reading thread goes on with another one.
  pub fn set_outlives_device(&mut self) {
    self.outlives_device = true;
  }

  /// Set the length of the sound of `session`, for `length_sec`.
  pub fn set_length(&mut self, session: u64, seconds: Option<f64>) {
    if session == self.session {
      self.length_sec = seconds;
    }
  }

  /// Length of the loaded sound in seconds, once it is known.
  #[must_use]
  pub fn length_sec(&self) -> Option<f64> {
    self.length_sec
  }

  /// The device cannot go on: ends the loaded sound, if any, with `message`.
  pub fn lose_device(&mut self, message: String) {
    self.is_device_lost = true;
    self.tail.clear();
    if self.is_loaded && !self.is_over && !self.outlives_device {
      self.finish(AudioEvent::Failed(message));
    }
  }

  /// Whether the device must be opened again; answers once.
  pub fn take_device_lost(&mut self) -> bool {
    std::mem::take(&mut self.is_device_lost)
  }

  /// Write the next samples to `out`, silence where there are none.
  pub fn fill(&mut self, out: &mut [f32]) {
    out.fill(0.0);
    self.fill_loaded(out);
    let count = out.len().min(self.tail.len());
    for (to, sample) in out.iter_mut().zip(self.tail.drain(..count)) {
      *to += sample;
    }
  }

  /// The loaded sound's part of `fill`; `out` is silent.
  fn fill_loaded(&mut self, out: &mut [f32]) {
    if !self.playing || self.is_over || !(self.heard || self.can_start()) {
      return;
    }
    let mut done = 0;
    while done < out.len() {
      match self.blocks.front() {
        None => {
          if self.heard {
            self.missed += ((out.len() - done) / CHANNELS) as u64;
          }
          return;
        }
        Some(Block::End) if self.looping => {
          self.blocks.pop_front();
          self.start_sec = 0.0;
          self.frames = 0;
        }
        Some(Block::End) => return self.finish(AudioEvent::Ended),
        Some(Block::Samples(samples)) => {
          let count = (samples.len() - self.used).min(out.len() - done);
          let from = &samples[self.used..self.used + count];
          for (to, sample) in out[done..done + count].iter_mut().zip(from) {
            *to = sample * self.volume;
          }
          done += count;
          self.used += count;
          if self.used == samples.len() {
            self.blocks.pop_front();
            self.used = 0;
          }
          self.waiting -= count;
          self.frames += (count / CHANNELS) as u64;
          self.heard = true;
        }
      }
    }
  }

  /// Whether 0.1 s or the whole rest is ready: `FFmpeg`'s first block alone is shorter than its second takes.
  fn can_start(&self) -> bool {
    self.waiting_frames() >= self.rate as usize / 10
      || self.blocks.iter().any(|block| matches!(block, Block::End))
  }

  /// End the sound with `event`; the position stays.
  fn finish(&mut self, event: AudioEvent) {
    self.is_over = true;
    self.event = Some(event);
    self.drop_blocks();
  }

  fn drop_blocks(&mut self) {
    self.blocks.clear();
    self.used = 0;
    self.waiting = 0;
  }

  /// Start a new session at `seconds` with nothing in it.
  fn clear(&mut self, seconds: f64) {
    self.session += 1;
    self.drop_blocks();
    self.start_sec = seconds;
    self.frames = 0;
    self.heard = false;
    self.is_loaded = false;
    self.is_over = false;
    self.length_sec = None;
    self.event = None;
  }

  /// What happened since the last call, once.
  pub fn take_event(&mut self) -> Option<AudioEvent> {
    self.event.take()
  }

  /// Current session.
  #[must_use]
  pub fn session(&self) -> u64 {
    self.session
  }

  /// Whether the sound plays.
  #[must_use]
  pub fn is_playing(&self) -> bool {
    self.playing
  }

  /// Whether it starts again at its end.
  #[must_use]
  pub fn is_looping(&self) -> bool {
    self.looping
  }

  /// Whether the end was played, or it failed.
  #[must_use]
  pub fn is_over(&self) -> bool {
    self.is_over
  }

  /// Position in the file in seconds.
  #[must_use]
  pub fn position_sec(&self) -> f64 {
    self.start_sec + self.frames as f64 / f64::from(self.rate.max(1))
  }

  /// Frames ready to play.
  #[must_use]
  pub fn waiting_frames(&self) -> usize {
    self.waiting / CHANNELS
  }

  /// Frames of silence inside the sound because samples came too late.
  #[must_use]
  pub fn missed_frames(&self) -> u64 {
    self.missed
  }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
  use super::*;

  /// A playing queue at full volume with stereo frames of the given values, two a second.
  fn queue(values: &[f32]) -> (SampleQueue, u64) {
    let mut queue = SampleQueue::default();
    queue.set_rate(2);
    let session = queue.begin(0.0);
    queue.set_volume(1.0);
    queue.set_playing(true);
    queue.push(session, stereo(values));
    (queue, session)
  }

  fn stereo(values: &[f32]) -> Vec<f32> {
    values.iter().flat_map(|v| [*v, *v]).collect()
  }

  /// The next `frames` frames, left channel.
  fn play(queue: &mut SampleQueue, frames: usize) -> Vec<f32> {
    let mut out = vec![9.0; frames * CHANNELS];
    queue.fill(&mut out);
    out.chunks(CHANNELS).map(|frame| frame[0]).collect()
  }

  #[test]
  fn samples_come_in_order_across_blocks_with_the_volume() {
    let (mut queue, session) = queue(&[0.1, 0.2, 0.3]);
    queue.push(session, stereo(&[0.4]));
    assert_eq!(play(&mut queue, 2), [0.1, 0.2]);
    assert_eq!((queue.position_sec(), queue.waiting_frames()), (1.0, 2));
    queue.set_volume(0.5);
    assert_eq!(play(&mut queue, 2), [0.15, 0.2]);
    queue.push(session, stereo(&[0.4, 0.4]));
    queue.set_volume(7.0);
    assert_eq!(play(&mut queue, 1), [0.4]);
    queue.set_volume(-1.0);
    assert_eq!(play(&mut queue, 1), [0.0]);
  }

  #[test]
  fn paused_is_silent_and_keeps_the_place() {
    let (mut queue, _) = queue(&[0.1, 0.2]);
    play(&mut queue, 1);
    queue.set_playing(false);
    assert_eq!(play(&mut queue, 3), [0.0; 3]);
    assert_eq!((queue.position_sec(), queue.missed_frames()), (0.5, 0));
    queue.set_playing(true);
    assert_eq!(play(&mut queue, 1), [0.2]);
  }

  #[test]
  fn the_end_without_a_loop_is_told_once_and_drops_the_rest() {
    let (mut queue, session) = queue(&[0.1]);
    queue.push_end(session);
    queue.push(session, stereo(&[0.7]));
    assert_eq!(play(&mut queue, 3), [0.1, 0.0, 0.0]);
    assert!(queue.is_over());
    assert_eq!(queue.take_event(), Some(AudioEvent::Ended));
    assert_eq!(queue.take_event(), None);
    assert_eq!(play(&mut queue, 1), [0.0]);
    assert_eq!((queue.waiting_frames(), queue.missed_frames()), (0, 0));
    assert_eq!(queue.position_sec(), 0.5, "stays at the end");
  }

  #[test]
  fn a_loop_goes_on_without_a_gap_from_position_zero() {
    let (mut queue, session) = queue(&[0.1, 0.2]);
    queue.push_end(session);
    queue.push(session, stereo(&[0.1, 0.2]));
    queue.set_looping(true); // after the end was read, before it was played
    assert_eq!(play(&mut queue, 3), [0.1, 0.2, 0.1]);
    assert_eq!((queue.position_sec(), queue.take_event()), (0.5, None));
    queue.push_end(session);
    queue.push(session, stereo(&[0.1]));
    queue.set_looping(false);
    assert_eq!(play(&mut queue, 3), [0.2, 0.0, 0.0]);
    assert_eq!(queue.take_event(), Some(AudioEvent::Ended));
  }

  #[test]
  fn late_samples_are_counted_only_inside_the_sound() {
    let (mut queue, _) = queue(&[]);
    let session = queue.begin(0.0);
    assert_eq!(play(&mut queue, 4), [0.0; 4]);
    assert_eq!(queue.missed_frames(), 0, "it has not started yet");
    queue.push(session, stereo(&[0.1]));
    assert_eq!(play(&mut queue, 3), [0.1, 0.0, 0.0]);
    assert_eq!((queue.missed_frames(), queue.position_sec()), (2, 0.5));
  }

  #[test]
  fn a_sound_starts_when_a_tenth_of_a_second_is_ready() {
    let (mut queue, _) = queue(&[]);
    queue.set_rate(40);
    let session = queue.begin(0.0);
    queue.push(session, stereo(&[0.1, 0.2, 0.3]));
    assert_eq!(play(&mut queue, 2), [0.0; 2], "3 of 4 frames");
    queue.push(session, stereo(&[0.4]));
    assert_eq!(play(&mut queue, 3), [0.1, 0.2, 0.3]);
    assert_eq!(play(&mut queue, 1), [0.4], "only the start waits");

    let session = queue.begin(0.0);
    queue.push(session, stereo(&[0.5]));
    queue.push_end(session);
    assert_eq!(play(&mut queue, 1), [0.5], "a shorter sound plays too");
    assert_eq!(queue.missed_frames(), 0);
  }

  /// A queue of ones, 4 frames a second, one frame heard, with a fade of one second.
  fn fading() -> (SampleQueue, u64) {
    let (mut queue, session) = queue(&[1.0; 8]);
    queue.set_rate(4);
    queue.set_fade(1.0);
    assert_eq!(play(&mut queue, 1), [1.0]);
    (queue, session)
  }

  #[test]
  fn a_stopped_sound_fades_out() {
    let (mut queue, _) = fading();
    queue.set_volume(0.5);
    queue.stop();
    assert!(queue.is_fading());
    assert_eq!(queue.position_sec(), 0.0, "stopped at once");
    assert_eq!(play(&mut queue, 3), [0.5, 0.28125, 0.125]);
    assert_eq!(play(&mut queue, 3), [0.03125, 0.0, 0.0]);
    assert!(!queue.is_fading());

    let (mut silent, _) = fading();
    silent.set_playing(false);
    play(&mut silent, 4);
    silent.stop();
    assert!(!silent.is_fading(), "a paused sound has nothing to fade");
  }

  #[test]
  fn a_paused_sound_fades_and_goes_on_from_where_pause_was_pressed() {
    let (mut queue, _) = fading();
    queue.set_playing(false);
    assert_eq!(play(&mut queue, 5), [1.0, 0.5625, 0.25, 0.0625, 0.0]);
    assert_eq!((queue.position_sec(), queue.waiting_frames()), (0.25, 7));
    queue.set_playing(true);
    assert_eq!(play(&mut queue, 1), [1.0]);

    queue.set_playing(false);
    play(&mut queue, 1);
    queue.set_playing(true);
    assert_eq!(
      play(&mut queue, 2),
      [1.0; 2],
      "the fade does not play over it"
    );
  }

  #[test]
  fn another_sound_starts_while_the_old_one_fades() {
    let (mut queue, _) = fading();
    let new = queue.begin(0.0);
    queue.set_playing(true);
    queue.push(new, stereo(&[0.25; 4]));
    assert_eq!(play(&mut queue, 4), [1.25, 0.8125, 0.5, 0.3125]);
    queue.stop();
    assert!(!queue.is_fading(), "nothing was left to fade");
  }

  #[test]
  fn a_fade_does_not_go_past_the_end_of_the_file() {
    for looping in [false, true] {
      let (mut queue, session) = queue(&[1.0; 3]);
      queue.set_rate(4);
      queue.set_fade(1.0);
      queue.set_looping(looping);
      queue.push_end(session);
      queue.push(session, stereo(&[1.0; 8]));
      play(&mut queue, 1);
      queue.stop();
      let heard = play(&mut queue, 5).iter().filter(|s| **s > 0.0).count();
      assert_eq!(heard, if looping { 4 } else { 2 });
    }
    let (mut queue, _) = fading();
    queue.stop();
    queue.lose_device("gone".into());
    assert!(!queue.is_fading());
  }

  #[test]
  fn a_new_start_ignores_the_old_samples_ends_and_failures() {
    let (mut queue, old) = queue(&[0.1, 0.2]);
    let new = queue.begin(30.0);
    assert_ne!(old, new);
    queue.push(old, stereo(&[0.9]));
    queue.push_end(old);
    queue.fail(old, "late".into());
    queue.push(new, stereo(&[0.5]));
    assert_eq!(play(&mut queue, 1), [0.5], "still playing");
    assert_eq!((queue.position_sec(), queue.take_event()), (30.5, None));
    queue.stop();
    queue.push(new, stereo(&[0.5]));
    assert_eq!(play(&mut queue, 1), [0.0]);
    assert_eq!((queue.position_sec(), queue.waiting_frames()), (0.0, 0));
    assert!(!queue.is_playing());
  }

  #[test]
  fn losing_the_device_is_told_only_while_a_sound_is_loaded() {
    let mut idle = SampleQueue::default();
    idle.lose_device("gone".into());
    assert_eq!((idle.take_event(), idle.take_device_lost()), (None, true));
    assert!(!idle.take_device_lost());

    let (mut queue, _) = queue(&[0.1]);
    queue.lose_device("gone".into());
    let event = queue.take_event();
    assert_eq!(event, Some(AudioEvent::Failed("gone".into())));
    assert!(queue.take_device_lost());
    queue.begin(0.0);
    queue.stop();
    queue.lose_device("gone".into());
    assert_eq!((queue.take_event(), queue.take_device_lost()), (None, true));
  }

  #[test]
  fn a_failure_is_told_once_and_ends_the_sound() {
    let (mut queue, session) = queue(&[0.1]);
    queue.fail(session, "no device".into());
    assert_eq!(play(&mut queue, 1), [0.0]);
    let event = queue.take_event();
    assert_eq!(event, Some(AudioEvent::Failed("no device".into())));
    assert!(queue.is_over() && queue.take_event().is_none());
    queue.begin(0.0);
    assert!(!queue.is_over(), "a new start clears it");
  }
}
