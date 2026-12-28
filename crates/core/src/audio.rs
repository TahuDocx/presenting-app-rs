//! presenting_core::audio -- Contract between the sound player and the windows that control it.
//! Layer: core  Rank: 1 (one trait on `types`; no sound card, no files)
//! Invariant: a player reports each end and each failure once.

use crate::types::AudioState;

/// Something that happened to a playing sound by itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AudioEvent {
  /// The sound reached its end and does not loop.
  Ended,
  /// The sound cannot be played; the text is for the user.
  Failed(String),
}

/// Plays one sound at a time. `app` implements it with `presenting-audio`, so `ui` needs no sound
/// dependency. No method waits for a file or the sound card.
pub trait AudioPlayer {
  /// Makes the sound follow `state`, as React's `<audio>` host does: a new `src` starts at 0, `Paused`
  /// keeps the position, `Idle` or no `src` unloads. The same state twice changes nothing.
  fn apply(&mut self, state: &AudioState);
  /// Returns what happened since the last call, once.
  fn poll(&mut self) -> Option<AudioEvent>;
  /// Moves the loaded sound to `seconds`; playing or paused stays as it is.
  fn seek(&mut self, seconds: f64);
  /// Returns the position in the loaded sound in seconds, 0 without one.
  fn position_sec(&self) -> f64;
  /// Returns the length of the loaded sound in seconds, once the player knows it and when it tells it.
  fn duration_sec(&self) -> Option<f64> {
    None
  }
}
