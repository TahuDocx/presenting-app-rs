//! presenting_core::stage_host -- Contract between the stage renderer and the windows that show it.
//! Layer: core  Rank: 0 (pure data and one trait; no gpu, skia or ui deps)
//! Invariant: `StageFrame.rgba` holds exactly `width * height * 4` premultiplied RGBA bytes.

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
  /// Returns an opaque black 16:9 frame `width` pixels wide (at least 1x1).
  pub fn black(width: u32) -> Self {
    Self::filled(width, [0, 0, 0, 255])
  }

  /// Returns a fully transparent 16:9 frame `width` pixels wide (at least 1x1).
  pub fn transparent(width: u32) -> Self {
    Self::filled(width, [0; 4])
  }

  fn filled(width: u32, pixel: [u8; 4]) -> Self {
    let width = width.max(1);
    let height = ((width * STAGE_HEIGHT + STAGE_WIDTH / 2) / STAGE_WIDTH).max(1);
    let rgba = pixel.repeat((width * height) as usize);
    Self {
      width,
      height,
      rgba,
    }
  }
}

/// Draws `OutputState` for a window. `app` implements it with `presenting-stage`, so `ui` needs no
/// renderer dependency. `now_ms` is any clock that never goes back, in milliseconds.
pub trait StageRenderHost {
  /// Makes `state` the picture to show; layers that changed start their fade at the next render.
  fn set_state(&mut self, state: &OutputState);
  /// Returns true when `render(now_ms)` would differ from the last rendered frame.
  fn needs_frame(&self, now_ms: i64) -> bool;
  /// Returns the frame at `now_ms`, `width` pixels wide: as many as the window shows, so text stays sharp.
  fn render(&mut self, now_ms: i64, width: u32) -> StageFrame;
  /// Returns `state` as a still picture `width` pixels wide: no fades, videos as poster frames.
  fn render_thumbnail(&mut self, state: &OutputState, width: u32) -> StageFrame;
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
