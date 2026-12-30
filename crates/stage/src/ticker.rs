//! presenting_stage::ticker -- The running text of the message bar (M14).
//! Layer: stage  Rank: 2
//! Invariant: a text is laid out once and then only moved; time only enters through `advance(now_ms)`.

use presenting_core::messages::MessageSpeed;
use presenting_core::types::{TickerMode, TickerPosition, TickerState};
use skia_safe::{Canvas, ClipOp, Color4f, Paint, Rect};

use crate::elements::Tools;
use crate::overlays::{MESSAGE, one_line};
use crate::text::Paragraph;

/// One running message and the way it has gone.
struct Run {
  /// Key of the message layer that shows it.
  key: u64,
  text: Paragraph,
  width: f32,
  /// Pixels since it came in at the right edge, less than one round.
  way: f64,
  last_ms: Option<i64>,
}

/// The running messages on screen: the current one, and one that fades out.
#[derive(Default)]
pub(crate) struct Ticker {
  runs: Vec<Run>,
}

/// True when `message` is a running text with something to read.
pub(crate) fn runs(message: &TickerState) -> bool {
  message.mode == TickerMode::Scroll && !message.text.trim().is_empty()
}

impl Ticker {
  /// Forgets every message whose layer key is not in `keys`.
  pub(crate) fn keep(&mut self, keys: &[Option<u64>]) {
    self.runs.retain(|run| keys.contains(&Some(run.key)));
  }

  /// Moves the message of layer `key` to `now_ms` across `room` pixels; the first call starts it at the
  /// right edge.
  pub(crate) fn advance(
    &mut self,
    tools: &mut Tools,
    key: u64,
    message: &TickerState,
    room: f32,
    now_ms: i64,
  ) {
    if !runs(message) {
      return;
    }
    if !self.runs.iter().any(|run| run.key == key) {
      let (width, text) = one_line(tools, &MESSAGE, &message.text);
      self.runs.push(Run {
        key,
        text,
        width,
        way: 0.0,
        last_ms: None,
      });
    }
    for run in self.runs.iter_mut().filter(|run| run.key == key) {
      let passed = now_ms - run.last_ms.unwrap_or(now_ms);
      let speed = message.speed_px_per_sec.filter(|speed| *speed > 0.0);
      let step = passed.max(0) as f64 * speed.unwrap_or(MessageSpeed::Normal.px_per_sec()) / 1000.0;
      run.way = (run.way + step) % f64::from(room + run.width);
      run.last_ms = Some(now_ms);
    }
  }

  /// Draws the bar of layer `key` in a safe area of `width` x `height`; false when that message does not run.
  ///
  /// # Side Effects
  /// Draws on `canvas`; its state is the same afterwards.
  pub(crate) fn draw(
    &self,
    tools: &mut Tools,
    canvas: &Canvas,
    key: u64,
    position: TickerPosition,
    (width, height): (f32, f32),
  ) -> bool {
    let Some(run) = self.runs.iter().find(|run| run.key == key) else {
      return false;
    };
    let pad_y = MESSAGE.padding.1;
    let bar = run.text.height() + 2.0 * pad_y;
    let top = match position {
      TickerPosition::Top => 0.0,
      TickerPosition::Bottom => height - bar,
    };
    let area = Rect::from_xywh(0.0, top, width, bar);
    canvas.save();
    canvas.clip_rect(area, ClipOp::Intersect, true);
    canvas.draw_rect(area, &Paint::new(Color4f::from(MESSAGE.fill), None));
    let left = width - run.way as f32;
    tools
      .fonts
      .draw(canvas, &run.text, (left, top + pad_y).into());
    canvas.restore();
    true
  }
}
