//! presenting_stage::overlays -- Message bar, alert, timers and props above the slide (React `renderOverlayItems`).
//! Layer: stage  Rank: 2
//! Invariant: boxes are placed in the safe area as Chromium places React's; time comes from the caller.

use presenting_core::stage_host::WallClock;
use presenting_core::timers::{FormattedTimerDisplay, format_timer_clock};
use presenting_core::types::{
  BackgroundFit, BackgroundKind, OutputState, PropItem, TextAlign, TextStyle, TickerPosition,
  TimerOverlayPosition, TimerState,
};
use skia_safe::{Canvas, Color, Color4f, Image, Paint, Point, RRect, Rect};

use crate::dissolve::ease_in_out;
use crate::elements::Tools;
use crate::media::draw_picture;
use crate::text::{DEFAULT_FAMILY, Paragraph, TextLook, with_opacity};

/// Text colour of the message, timers and props.
const LIGHT: Color = Color::from_rgb(0xFA, 0xFA, 0xF9);
/// Distance of alert and timers from the top or bottom, and of timers from the side.
const EDGE_Y: f32 = 36.0;
const TIMER_EDGE_X: f32 = 48.0;
const TIMER_GAP: f32 = 16.0;
const PROP_LEFT: f32 = 64.0;
const PROP_BOTTOM: f32 = 48.0;
/// Highest picture of a prop, and what its text line keeps above and below the baseline.
const PROP_PICTURE: f32 = 120.0;
const PROP_ASCENT: f32 = 33.0;
const PROP_DESCENT: f32 = 8.0;
/// One blink, and the opacity in its middle.
const BLINK_MS: i64 = 1000;
const BLINK_LOW: f32 = 0.25;
/// Wide enough for any text on one line.
const ONE_LINE: f32 = 1_000_000.0;

/// CSS of one kind of overlay box.
pub(crate) struct BoxStyle {
  family: &'static str,
  size: f32,
  weight: f32,
  /// Height of a line in pixels: Chromium's `line-height: normal` for this font and size.
  line: f32,
  pub(crate) padding: (f32, f32),
  radius: f32,
  pub(crate) fill: Color,
  color: Color,
  align: TextAlign,
}

pub(crate) const MESSAGE: BoxStyle = BoxStyle {
  family: DEFAULT_FAMILY,
  size: 40.0,
  weight: 600.0,
  line: 49.0,
  padding: (48.0, 20.0),
  radius: 0.0,
  fill: Color::from_argb(219, 13, 11, 8), // 0.86
  color: LIGHT,
  align: TextAlign::Center,
};
const ALERT: BoxStyle = BoxStyle {
  family: DEFAULT_FAMILY,
  size: 38.0,
  weight: 700.0,
  line: 46.0,
  padding: (36.0, 16.0),
  radius: 12.0,
  fill: Color::from_argb(235, 196, 61, 61), // 0.92
  color: Color::WHITE,
  align: TextAlign::Left,
};
const TIMER: BoxStyle = BoxStyle {
  family: "\"JetBrains Mono\", monospace",
  size: 44.0,
  weight: 700.0,
  line: 58.0,
  padding: (24.0, 12.0),
  radius: 10.0,
  fill: Color::from_argb(199, 13, 11, 8), // 0.78
  color: LIGHT,
  align: TextAlign::Left,
};
const TIMER_OVERRUN: BoxStyle = BoxStyle {
  fill: Color::from_argb(224, 160, 32, 32), // 0.88
  color: Color::from_rgb(0xFF, 0xE4, 0xE4),
  ..TIMER
};
const PROP: BoxStyle = BoxStyle {
  family: DEFAULT_FAMILY,
  size: 34.0,
  weight: 600.0,
  line: 41.0,
  padding: (28.0, 14.0),
  radius: 10.0,
  fill: Color::from_argb(224, 30, 27, 21), // 0.88
  color: LIGHT,
  align: TextAlign::Left,
};

/// What a box holds, placed in the safe area.
pub enum Item {
  /// A text and its top left corner.
  Text(Point, Box<Paragraph>),
  /// A picture and its area.
  Picture(Rect, Image),
}

/// One placed box; coordinates start at the top left corner of the safe area.
pub struct Overlay {
  /// The filled box.
  pub area: Rect,
  /// Its text or picture.
  pub item: Item,
  fill: Color,
  radius: f32,
  is_blinking: bool,
}

impl Overlay {
  fn new(style: &BoxStyle, area: Rect, item: Item) -> Self {
    Self {
      area,
      item,
      fill: style.fill,
      radius: style.radius,
      is_blinking: false,
    }
  }
}

/// Text and flags of every timer that shows on the output, in the order of the state.
#[must_use]
pub fn timer_displays(state: &OutputState, clock: &WallClock) -> Vec<FormattedTimerDisplay> {
  let shown = state.timers.iter().filter(|timer| timer.show_on_output);
  shown.map(|timer| display(timer, clock)).collect()
}

/// Text of a timer element of the slide: the first timer that shows on the output.
#[must_use]
pub fn timer_text(state: &OutputState, clock: &WallClock) -> String {
  let first = state.timers.iter().find(|timer| timer.show_on_output);
  first.map_or_else(String::new, |timer| display(timer, clock).text)
}

/// Text and flags of `timer` now; the Output, the Stage window and the Confidence window all use it.
pub(crate) fn display(timer: &TimerState, clock: &WallClock) -> FormattedTimerDisplay {
  let WallClock {
    epoch_ms,
    utc_offset_minutes,
    style,
  } = *clock;
  format_timer_clock(timer, epoch_ms, utc_offset_minutes, style)
}

/// Font and colour of `style`.
fn look_of(style: &BoxStyle) -> TextLook {
  TextLook {
    family: style.family.to_string(),
    weight: style.weight,
    color: style.color,
    align: style.align,
    line_height: style.line / style.size,
    ..TextLook::new(&TextStyle::default(), f64::from(style.size))
  }
}

/// `text` in `style` on one line, and its width.
pub(crate) fn one_line(tools: &mut Tools, style: &BoxStyle, text: &str) -> (f32, Paragraph) {
  let look = TextLook {
    align: TextAlign::Left,
    ..look_of(style)
  };
  let paragraph = tools.fonts.paragraph(&look, None, text, false, ONE_LINE);
  let width = paragraph.line_boxes().first().map_or(0.0, |row| row[2]);
  (width, paragraph)
}

/// `text` in `style`: as wide as its longest line, wrapped at `max_width`.
fn lay_out(tools: &mut Tools, style: &BoxStyle, text: &str, max_width: f32) -> (f32, Paragraph) {
  let (width, paragraph) = one_line(tools, style, text);
  if width <= max_width && style.align == TextAlign::Left {
    return (width, paragraph);
  }
  let look = look_of(style);
  let paragraph = tools.fonts.paragraph(&look, None, text, false, max_width);
  (max_width, paragraph)
}

/// The message bar of `state` in a safe area of `width` x `height`.
pub fn place_message(
  tools: &mut Tools,
  state: &OutputState,
  width: f32,
  height: f32,
) -> Option<Overlay> {
  let message = state.message.as_ref().filter(|message| message.visible)?;
  let (pad_x, pad_y) = MESSAGE.padding;
  let (_, text) = lay_out(tools, &MESSAGE, &message.text, width - 2.0 * pad_x);
  let bar = text.height() + 2.0 * pad_y;
  let top = match message.position {
    TickerPosition::Top => 0.0,
    TickerPosition::Bottom => height - bar,
  };
  let area = Rect::from_xywh(0.0, top, width, bar);
  let item = Item::Text((pad_x, top + pad_y).into(), Box::new(text));
  Some(Overlay::new(&MESSAGE, area, item))
}

/// Alert, timers and props of `state`, lowest first, in a safe area of `width` x `height`.
pub fn place_overlays(
  tools: &mut Tools,
  state: &OutputState,
  clock: &WallClock,
  width: f32,
  height: f32,
) -> Vec<Overlay> {
  let mut placed = Vec::new();
  if let Some(alert) = state.alert.as_ref().filter(|alert| alert.visible) {
    // CSS `left: 50%`: only the right half counts as room for the text.
    let (pad_x, pad_y) = ALERT.padding;
    let (inner, text) = lay_out(tools, &ALERT, &alert.text, width / 2.0 - 2.0 * pad_x);
    let left = (width - inner) / 2.0 - pad_x;
    placed.push(text_box(&ALERT, (left, EDGE_Y), (inner, text), pad_y));
  }
  place_timers(tools, state, clock, (width, height), &mut placed);
  for prop in state.props.iter().flatten().filter(|prop| prop.visible) {
    placed.extend(place_prop(tools, prop, width, height));
  }
  placed
}

/// A box around a laid out text of the given width.
fn text_box(
  style: &BoxStyle,
  (left, top): (f32, f32),
  (inner, text): (f32, Paragraph),
  pad_y: f32,
) -> Overlay {
  let pad_x = style.padding.0;
  let size = (inner + 2.0 * pad_x, text.height() + 2.0 * pad_y);
  let area = Rect::from_xywh(left, top, size.0, size.1);
  let item = Item::Text((left + pad_x, top + pad_y).into(), Box::new(text));
  Overlay::new(style, area, item)
}

/// Timers side by side in their corner; the corners come in the order of their first timer.
fn place_timers(
  tools: &mut Tools,
  state: &OutputState,
  clock: &WallClock,
  (width, height): (f32, f32),
  placed: &mut Vec<Overlay>,
) {
  let mut corners: Vec<(TimerOverlayPosition, Vec<&TimerState>)> = Vec::new();
  for timer in state.timers.iter().filter(|timer| timer.show_on_output) {
    let corner = timer.position.unwrap_or(TimerOverlayPosition::TopRight);
    match corners.iter_mut().find(|(known, _)| *known == corner) {
      Some((_, timers)) => timers.push(timer),
      None => corners.push((corner, vec![timer])),
    }
  }
  for (corner, timers) in corners {
    let first = placed.len();
    let mut left = TIMER_EDGE_X;
    for timer in timers {
      let shown = display(timer, clock);
      let style = if shown.is_overrun {
        &TIMER_OVERRUN
      } else {
        &TIMER
      };
      let (pad_x, pad_y) = style.padding;
      let max = width - TIMER_EDGE_X - 2.0 * pad_x;
      let text = lay_out(tools, style, &shown.text, max);
      let mut overlay = text_box(style, (left, EDGE_Y), text, pad_y);
      overlay.is_blinking = shown.is_blinking;
      left = overlay.area.right + TIMER_GAP;
      placed.push(overlay);
    }
    use TimerOverlayPosition::{BottomLeft, BottomRight, TopRight};
    let is_right = matches!(corner, TopRight | BottomRight);
    let is_bottom = matches!(corner, BottomLeft | BottomRight);
    let row = &mut placed[first..];
    let right = left - TIMER_GAP;
    let tallest = row.iter().map(|o| o.area.height()).fold(0.0, f32::max);
    let by = Point::new(
      if is_right {
        width - TIMER_EDGE_X - right
      } else {
        0.0
      },
      if is_bottom {
        height - 2.0 * EDGE_Y - tallest
      } else {
        0.0
      },
    );
    for overlay in row {
      overlay.area.offset(by);
      if let Item::Text(at, _) = &mut overlay.item {
        at.offset(by);
      }
    }
  }
}

/// A prop at the bottom left: its picture, or its text. `None` while the picture is loading.
fn place_prop(tools: &mut Tools, prop: &PropItem, width: f32, height: f32) -> Option<Overlay> {
  let (pad_x, pad_y) = PROP.padding;
  let bottom = height - PROP_BOTTOM;
  if let Some(src) = prop_picture(prop) {
    tools.pictures.request(src, BackgroundKind::Image);
    if let Some(image) = tools.pictures.get(src) {
      let natural = (image.width() as f32, image.height() as f32);
      let tall = natural.1.min(PROP_PICTURE);
      let size = (natural.0 * tall / natural.1, tall);
      // The picture stands on the baseline of a text line.
      let line = tall.max(PROP_ASCENT);
      let top = bottom - 2.0 * pad_y - line - PROP_DESCENT;
      let area = Rect::new(PROP_LEFT, top, PROP_LEFT + size.0 + 2.0 * pad_x, bottom);
      let at = (PROP_LEFT + pad_x, top + pad_y + line - tall);
      let item = Item::Picture(Rect::from_xywh(at.0, at.1, size.0, size.1), image);
      return Some(Overlay::new(&PROP, area, item));
    }
    if !tools.pictures.is_broken(src) {
      return None;
    }
  }
  let text = match (&prop.text, prop_picture(prop)) {
    (Some(text), None) => text,
    _ => &prop.label,
  };
  let text = lay_out(tools, &PROP, text, width - PROP_LEFT - 2.0 * pad_x);
  let top = bottom - text.1.height() - 2.0 * pad_y;
  Some(text_box(&PROP, (PROP_LEFT, top), text, pad_y))
}

/// Address of the picture of `prop`.
#[must_use]
pub fn prop_picture(prop: &PropItem) -> Option<&str> {
  prop.src.as_deref().filter(|src| !src.is_empty())
}

/// Opacity of a blinking timer: 1, a quarter in the middle of the second, 1 again.
pub(crate) fn blink(now_ms: i64) -> f32 {
  let half = BLINK_MS / 2;
  let at = now_ms.rem_euclid(BLINK_MS);
  let way = if at < half { at } else { BLINK_MS - at };
  // The way back eases the same: the curve is symmetric.
  1.0 - (1.0 - BLINK_LOW) * ease_in_out(way as f64 / half as f64)
}

/// Draws `overlays` in the safe area, whose top left corner is the canvas origin.
///
/// # Side Effects
/// Draws on `canvas`; its state is the same afterwards.
pub fn draw_overlays(tools: &mut Tools, canvas: &Canvas, overlays: &[Overlay], now_ms: i64) {
  for overlay in overlays {
    let opacity = if overlay.is_blinking {
      blink(now_ms)
    } else {
      1.0
    };
    with_opacity(canvas, opacity, || {
      let mut paint = Paint::new(Color4f::from(overlay.fill), None);
      paint.set_anti_alias(true);
      let shape = RRect::new_rect_xy(overlay.area, overlay.radius, overlay.radius);
      canvas.draw_rrect(shape, &paint);
      match &overlay.item {
        Item::Text(at, text) => tools.fonts.draw(canvas, text, *at),
        Item::Picture(area, image) => draw_picture(canvas, image, *area, BackgroundFit::Contain),
      }
    });
  }
}
