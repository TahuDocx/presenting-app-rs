//! presenting_core::video -- Contracts between the reader of video files, the stage and the windows.
//! Layer: core  Rank: 2 (plain data and traits on `audio`; no files, no decoder)
//! Invariant: `VideoFrame.rgba` holds exactly `width * height * 4` bytes, opaque.

use std::sync::Arc;

use crate::audio::AudioPlayer;

/// One picture of a video.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoFrame {
  /// Width in pixels.
  pub width: u32,
  /// Height in pixels.
  pub height: u32,
  /// RGBA bytes, row by row from the top, no row padding.
  pub rgba: Vec<u8>,
}

/// What a reader knows about its video.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VideoInfo {
  /// Pictures per second; always above 0.
  pub frames_per_sec: f64,
  /// Length of the file in seconds, when it is known.
  pub duration_sec: Option<f64>,
}

/// Which pictures to read.
#[derive(Debug, Clone, PartialEq)]
pub struct VideoRequest {
  /// Address of the video.
  pub src: String,
  /// Place of the first picture in seconds.
  pub start_sec: f64,
  /// Largest width of the pictures; smaller videos keep their size.
  pub width: u32,
  /// The pictures start again at 0 after the end, without a pause, and never stop.
  pub is_looping: bool,
}

/// Reads the pictures of one video in order. Dropping it closes the file.
pub trait VideoReader: Send {
  /// Returns what is known about the video.
  fn info(&self) -> VideoInfo;
  /// Returns the next picture; `None` after the last one. Waits for the decoder.
  fn next_frame(&mut self) -> Option<VideoFrame>;
}

/// Opens a video, or returns a text for the user. Called on a worker thread; may take a while.
pub type VideoOpener =
  Arc<dyn Fn(&VideoRequest) -> Result<Box<dyn VideoReader>, String> + Send + Sync>;

/// Plays one silent clip at a time, controlled like a sound. `app` implements it with
/// `presenting-stage`. No method waits for a file.
pub trait ClipPlayer: AudioPlayer {
  /// Returns the picture to show now when it is another one than the last returned.
  fn take_picture(&mut self) -> Option<VideoFrame>;
  /// Returns true while new pictures come: ask for them at every frame of the screen.
  fn is_moving(&self) -> bool;
}
