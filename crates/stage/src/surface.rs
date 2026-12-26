//! presenting_stage::surface -- Skia canvas over the bytes of a `StageFrame`.
//! Layer: stage  Rank: 2
//! Invariant: pixels are premultiplied RGBA, the order Slint reads, so no copy or swizzle is needed.

use presenting_core::stage_host::StageFrame;
use presenting_core::{AppError, AppErrorCode, AppResult};
use skia_safe::{AlphaType, Canvas, ColorType, ImageInfo, surfaces};

/// Runs `draw` on a canvas that writes straight into `frame`.
///
/// # Errors
/// `Internal` when `frame` breaks its size invariant or Skia refuses the buffer; `draw` is not run.
///
/// # Side Effects
/// Changes `frame.rgba`; pixels `draw` does not touch keep their value.
pub fn draw_on(frame: &mut StageFrame, draw: impl FnOnce(&Canvas)) -> AppResult<()> {
  let row_bytes = frame.width as usize * 4;
  let size = (frame.width as i32, frame.height as i32);
  let info = ImageInfo::new(size, ColorType::RGBA8888, AlphaType::Premul, None);
  let mut surface = (frame.rgba.len() == row_bytes * frame.height as usize)
    .then(|| surfaces::wrap_pixels(&info, &mut frame.rgba, row_bytes, None))
    .flatten()
    .ok_or_else(|| AppError::new(AppErrorCode::Internal, "Could not draw the stage frame"))?;
  draw(surface.canvas());
  Ok(())
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
  use super::*;
  use skia_safe::{Color, Paint, Rect};

  /// The four bytes of pixel (`x`, `y`).
  fn pixel(frame: &StageFrame, x: u32, y: u32) -> [u8; 4] {
    let at = ((y * frame.width + x) * 4) as usize;
    frame.rgba[at..at + 4].try_into().unwrap()
  }

  #[test]
  fn draws_rgba_bytes_and_keeps_untouched_pixels() {
    let mut frame = StageFrame::black(160);
    draw_on(&mut frame, |canvas| {
      let paint = Paint::new(
        skia_safe::Color4f::from(Color::from_rgb(200, 100, 50)),
        None,
      );
      canvas.draw_rect(Rect::from_xywh(10.0, 20.0, 30.0, 40.0), &paint);
    })
    .unwrap();
    assert_eq!(pixel(&frame, 10, 20), [200, 100, 50, 255]);
    assert_eq!(pixel(&frame, 39, 59), [200, 100, 50, 255]);
    assert_eq!(pixel(&frame, 9, 20), [0, 0, 0, 255]);
    assert_eq!(pixel(&frame, 40, 59), [0, 0, 0, 255]);
  }

  #[test]
  fn half_transparent_pixels_are_premultiplied() {
    let mut frame = StageFrame {
      width: 2,
      height: 1,
      rgba: vec![0; 8],
    };
    draw_on(&mut frame, |canvas| {
      canvas.clear(Color::from_argb(128, 255, 0, 0));
    })
    .unwrap();
    assert_eq!(pixel(&frame, 1, 0), [128, 0, 0, 128]);
  }

  #[test]
  fn wrong_buffer_size_is_an_error() {
    for len in [0, 7, 12] {
      let mut frame = StageFrame {
        width: 2,
        height: 1,
        rgba: vec![0; len],
      };
      assert!(draw_on(&mut frame, |_| panic!("must not draw")).is_err());
    }
  }
}
