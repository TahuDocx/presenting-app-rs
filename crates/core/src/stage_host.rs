//! presenting_core::stage_host -- Contract between the stage renderer and the windows that show it.
//! Layer: core  Rank: 0 (pure data and one trait; no gpu, skia or ui deps)
//! Invariant: `StageFrame.rgba` holds exactly `width * height * 4` premultiplied RGBA bytes.

use crate::timers::ClockStyle;
use crate::types::OutputState;

/// Width of a full stage frame in pixels.
pub const STAGE_WIDTH: u32 = 1920;
/// Height of a full stage frame in pixels.
pub const STAGE_HEIGHT: u32 = 1080;

/// One rendered 16:9 picture of the stage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StageFrame {
  /// Width in pixels.
  pub width: u32,
  /// Height in pixels.
  pub height: u32,
  /// Premultiplied RGBA bytes, row by row from the top, no row padding.
  pub rgba: Vec<u8>,
}

impl StageFrame {
  /// Width and height of a 16:9 frame `width` pixels wide (at least 1x1).
  pub fn size(width: u32) -> (u32, u32) {
    let width = width.max(1);
    let height = ((width * STAGE_HEIGHT + STAGE_WIDTH / 2) / STAGE_WIDTH).max(1);
    (width, height)
  }

  /// Returns an opaque black 16:9 frame `width` pixels wide (at least 1x1).
  pub fn black(width: u32) -> Self {
    let (width, height) = Self::size(width);
    let rgba = [0, 0, 0, 255].repeat((width * height) as usize);
    Self {
      width,
      height,
      rgba,
    }
  }

  /// Makes this frame opaque black again.
  pub fn blacken(&mut self) {
    let Some(first) = self.rgba.first_chunk_mut() else {
      return;
    };
    *first = [0, 0, 0, 255];
    // Copies what is black already, twice as much each time: quick without optimization too.
    let mut done = 4;
    while done < self.rgba.len() {
      let part = done.min(self.rgba.len() - done);
      self.rgba.copy_within(..part, done);
      done += part;
    }
  }
}

/// Time of day for timers and clocks on the stage.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct WallClock {
  /// Unix time in milliseconds.
  pub epoch_ms: i64,
  /// Local time minus UTC in minutes.
  pub utc_offset_minutes: i32,
  /// How the system writes the time.
  pub style: ClockStyle,
}

/// A still picture of a state, for a slide card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Thumbnail {
  /// The picture.
  pub frame: StageFrame,
  /// False while a media file of the state is still being read: draw it again when
  /// `StageRenderHost::thumbnails_changed` is true.
  pub is_complete: bool,
}

/// Draws `OutputState` for a window. `app` implements it with `presenting-stage`, so `ui` needs no
/// renderer dependency. `now_ms` is any clock that never goes back, in milliseconds.
pub trait StageRenderHost {
  /// Makes `state` the picture to show; layers that changed start their fade at the next render.
  fn set_state(&mut self, state: &OutputState);
  /// Sets the time of day; call it several times a second while a frame is on screen.
  fn set_clock(&mut self, clock: WallClock);
  /// Returns true when `render(now_ms)` would differ from the last rendered frame.
  fn needs_frame(&self, now_ms: i64) -> bool;
  /// Returns true while a video plays: ask `needs_frame` again at every frame of the screen.
  fn is_playing(&self) -> bool {
    false
  }
  /// Returns the frame at `now_ms`, `width` pixels wide: as many as the window shows, so text stays sharp.
  fn render(&mut self, now_ms: i64, width: u32) -> StageFrame;
  /// As `render`, for the audience output `screen` with its look from `OutputState::screen_overrides`.
  /// An output without a look shows the same as the main one.
  fn render_screen(&mut self, _screen: &str, now_ms: i64, width: u32) -> StageFrame {
    self.render(now_ms, width)
  }
  /// Takes back a frame that is not needed any more: its memory serves for the next one.
  fn recycle(&mut self, _frame: StageFrame) {}
  /// Returns `state` as a still picture `width` pixels wide: no fades, videos as poster frames.
  /// Black for a renderer that only draws a window.
  fn render_thumbnail(&mut self, _state: &OutputState, width: u32) -> Thumbnail {
    Thumbnail {
      frame: StageFrame::black(width),
      is_complete: true,
    }
  }
  /// Returns true once after media files for thumbnails were loaded.
  fn thumbnails_changed(&mut self) -> bool {
    false
  }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
  use super::*;

  #[test]
  fn black_frame_is_opaque_and_16_by_9() {
    let frame = StageFrame::black(STAGE_WIDTH);
    assert_eq!((frame.width, frame.height), (STAGE_WIDTH, STAGE_HEIGHT));
    assert_eq!(frame.rgba.len(), 1920 * 1080 * 4);
    assert!(frame.rgba.chunks_exact(4).all(|px| px == [0, 0, 0, 255]));
  }

  #[test]
  fn black_frame_rounds_the_height_and_is_never_empty() {
    // 100 * 9 / 16 = 56.25, 200 * 9 / 16 = 112.5
    assert_eq!(StageFrame::black(100).height, 56);
    assert_eq!(StageFrame::black(200).height, 113);
    let smallest = StageFrame::black(0);
    assert_eq!(
      (smallest.width, smallest.height, smallest.rgba.len()),
      (1, 1, 4)
    );
  }
}
