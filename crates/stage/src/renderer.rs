//! presenting_stage::renderer -- Draws an `OutputState` into frames for the windows that show it.
//! Layer: stage  Rank: 2 (state-driven; NEVER imports ui or mutable app state)
//! Invariant: the same state and width give the same frame, whichever window asks.

use presenting_core::stage_host::{STAGE_WIDTH, StageFrame, StageRenderHost};
use presenting_core::types::OutputState;
use skia_safe::Canvas;

use crate::elements::draw_element;
use crate::layers::{foreground_elements, plan_layers, safe_area};
use crate::surface::draw_on;
use crate::text::FontBook;

/// The stage renderer. Pixels without text stay transparent.
///
/// shortcut: only the slide text, without fades; backgrounds and fades come with step 2b of the fix
/// plan, covers and overlays with step 2c.
#[derive(Default)]
pub struct StageRenderer {
  fonts: FontBook,
  state: Option<OutputState>,
  is_stale: bool,
}

impl StageRenderer {
  /// A renderer that shows nothing yet. Reads the system's font list, which takes a moment.
  #[must_use]
  pub fn new() -> Self {
    Self::default()
  }
}

impl StageRenderHost for StageRenderer {
  fn set_state(&mut self, state: &OutputState) {
    if self.state.as_ref() != Some(state) {
      self.state = Some(state.clone());
      self.is_stale = true;
    }
  }

  fn needs_frame(&self, _now_ms: i64) -> bool {
    self.is_stale
  }

  fn render(&mut self, _now_ms: i64, width: u32) -> StageFrame {
    self.is_stale = false;
    match &self.state {
      Some(state) => draw_frame(&mut self.fonts, state, width, false),
      None => StageFrame::transparent(width),
    }
  }

  fn render_thumbnail(&mut self, state: &OutputState, width: u32) -> StageFrame {
    draw_frame(&mut self.fonts, state, width, true)
  }
}

fn draw_frame(
  fonts: &mut FontBook,
  state: &OutputState,
  width: u32,
  is_thumbnail: bool,
) -> StageFrame {
  let mut frame = StageFrame::transparent(width);
  let scale = frame.width as f32 / STAGE_WIDTH as f32;
  let drawn = draw_on(&mut frame, |canvas| {
    canvas.scale((scale, scale));
    draw_layers(fonts, canvas, state, is_thumbnail);
  });
  if let Err(error) = drawn {
    tracing::error!(%error, "Could not draw a stage frame");
  }
  frame
}

fn draw_layers(fonts: &mut FontBook, canvas: &Canvas, state: &OutputState, is_thumbnail: bool) {
  if plan_layers(state, is_thumbnail).content {
    let (left, top, width, height) = safe_area(state);
    canvas.save();
    canvas.translate((left, top));
    for element in foreground_elements(state) {
      draw_element(fonts, canvas, element, &state.content, width, height);
    }
    canvas.restore();
  }
}
