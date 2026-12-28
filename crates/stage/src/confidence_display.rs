//! presenting_stage::confidence_display -- The parts of the Confidence window: large lyrics for the
//! musicians (React `ConfidenceRoot.tsx`).
//! Layer: stage  Rank: 2 (state-driven; NEVER imports ui or mutable app state)
//! Invariant: parts are placed as Chromium places React's; `StageDisplay` draws them and keeps the time.

use presenting_core::js_text::js_trim;
use presenting_core::stage_host::{STAGE_HEIGHT, STAGE_WIDTH, WallClock};
use presenting_core::types::{ConfidenceLayout, OutputState};
use skia_safe::{Color, Rect};

use crate::stage_display::{
  Card, LIGHT_RED, LINE, MONO, Piece, Readouts, badge_of, caption, cut_to_width, hidden_by,
  is_cleared, lines_of, look, lyrics_of, move_by, on_one_line, plate_size, rgb, wrapped,
};
use crate::text::{FontBook, TextLook};

/// Space around the window's content.
const SIDE: f32 = 64.0;
const TOP: f32 = 60.0;
const BOTTOM: f32 = 56.0;
/// Heights of the header and of the next slide.
const HEADER: f32 = 64.0;
const NEXT: f32 = 248.0;
/// The line above the next slide, and the space below it.
const DIVIDER: f32 = 2.0;
const DIVIDER_GAP: f32 = 34.0;
/// Space between counter and timer, and between the left and the right half of the header.
const HEADER_GAP: f32 = 32.0;
const BADGE_GAP: f32 = 28.0;
/// Space above and below the lyrics, and between their lines.
const LYRICS_PADDING: f32 = 32.0;
const LYRICS_GAP: f32 = 18.0;

const GRAY: Color = rgb(0x9A9286);

/// `JetBrains Mono` with CSS `line-height: normal`, as Chromium rounds it.
fn mono(size: f64, weight: f32, color: Color) -> TextLook {
  let base = look(size, weight, color);
  TextLook {
    family: MONO.to_string(),
    line_height: ((base.size * 1.02).round() + (base.size * 0.3).round()) / base.size,
    ..base
  }
}

/// `Amazing Grace · Key of G · CLEARED`
fn song_meta(state: &OutputState) -> String {
  let trimmed = |text: &Option<String>| {
    let text = js_trim(text.as_deref().unwrap_or_default());
    (!text.is_empty()).then(|| text.to_string())
  };
  let content = &state.content;
  let key = trimmed(&content.song_key).map(|key| format!("Key of {key}"));
  let screen = if is_cleared(state) {
    Some("CLEARED")
  } else {
    hidden_by(state)
  };
  let parts = [
    trimmed(&content.title),
    key,
    screen.map(ToString::to_string),
  ];
  parts
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join(" \u{b7} ")
}

/// Section badge and song at the left, slide counter and timer at the right.
fn place_header(
  fonts: &mut FontBook,
  state: &OutputState,
  layout: &ConfidenceLayout,
  readouts: &Readouts,
) -> Card {
  let mut card = Card::plain(Rect::from_xywh(
    SIDE,
    TOP,
    STAGE_WIDTH as f32 - 2.0 * SIDE,
    HEADER,
  ));
  let area = card.area;
  let middle = area.center_y();
  let content = &state.content;

  let number = content.slide_number.filter(|number| *number > 0);
  let total = content.total_slides.filter(|total| *total > 0);
  let counter = number
    .zip(total)
    .filter(|_| layout.show_slide_counter)
    .map(|(number, total)| (format!("Slide {number} / {total}"), mono(30.0, 500.0, GRAY)));
  let timer = layout.show_timer.then(|| {
    let (text, is_overrun) = match &readouts.first_countdown {
      Some(shown) => (shown.text.clone(), shown.is_overrun),
      None => (readouts.clock.clone(), false),
    };
    let color = if is_overrun { LIGHT_RED } else { rgb(0xF59E0B) };
    (text, mono(34.0, 700.0, color))
  });
  let mut right = area.right;
  let mut placed = Vec::new();
  for (text, look) in [timer, counter].into_iter().flatten() {
    if !placed.is_empty() {
      right -= HEADER_GAP;
    }
    let (width, text) = on_one_line(fonts, &look, &text);
    right -= width;
    let top = middle - text.height() / 2.0;
    placed.push(Piece::new(text, right, top));
  }

  let mut left = area.left;
  let badge = badge_of(
    fonts,
    Some(content),
    28.0,
    (26.0, 12.0),
    12.0,
    is_cleared(state),
  );
  if let Some(mut badge) = badge {
    let (width, height) = plate_size(&badge);
    move_by(&mut badge, left, middle - height / 2.0);
    card.pieces.push(badge);
    left += width + BADGE_GAP;
  }
  let meta = song_meta(state);
  if layout.show_song_meta && !meta.is_empty() {
    let room = right - HEADER_GAP - left;
    let text = cut_to_width(fonts, &look(30.0, 500.0, GRAY), &meta, room);
    let top = middle - text.height() / 2.0;
    card.pieces.push(Piece::new(text, left, top));
  }
  card.pieces.extend(placed.into_iter().rev());
  card
}

/// The lyrics in the middle of `area`; lines that do not fit are cut off above and below.
fn place_lyrics(
  fonts: &mut FontBook,
  state: &OutputState,
  layout: &ConfidenceLayout,
  area: Rect,
) -> Card {
  let mut card = Card::plain(area);
  let look = TextLook {
    line_height: 1.24,
    ..look(layout.current_font_size, 700.0, Color::WHITE)
  };
  let lyrics = lyrics_of(fonts, state, &look, (56.0, 36.0), area.width());
  // CSS `justify-content: center` between the two paddings.
  let room = area.height() - 2.0 * LYRICS_PADDING;
  let top = area.top + LYRICS_PADDING + (room - lyrics.height(LYRICS_GAP)) / 2.0;
  lyrics.place(&mut card, area.left, top, LYRICS_GAP);
  card
}

fn place_next(
  fonts: &mut FontBook,
  state: &OutputState,
  layout: &ConfidenceLayout,
  area: Rect,
) -> Card {
  let mut card = Card::plain(area);
  let next = state.next_preview.as_ref();
  let label = next.and_then(|next| next.section_label.as_deref());
  let heading = match label.filter(|label| !label.is_empty()) {
    Some(label) => format!("NEXT \u{b7} {label}"),
    None => "NEXT".to_string(),
  };
  let heading_look = TextLook {
    letter_spacing: 0.08 * 22.0,
    ..caption(22.0, rgb(0x6E695E))
  };
  let heading = wrapped(fonts, &heading_look, &heading, area.width());
  let mut top = area.top + heading.height() + 18.0;
  card.pieces.push(Piece::new(heading, area.left, area.top));

  let is_next_item = next.is_some_and(|next| next.is_next_item_preview == Some(true));
  let color = rgb(if is_next_item { 0xD99B26 } else { 0x7C756A });
  let mut look = TextLook {
    line_height: 1.32,
    ..look(layout.next_font_size, 500.0, color)
  };
  let mut lines = lines_of(next);
  if lines.is_empty() {
    lines.push("End of deck".to_string());
    look.size = 36.0;
    look.color = rgb(0x474339);
  }
  for line in &lines {
    let text = fonts.paragraph(&look, None, line, false, area.width());
    let height = text.height();
    card.pieces.push(Piece::new(text, area.left, top));
    top += height + 10.0;
  }
  card
}

/// The parts of the Confidence window for `state`: header, lyrics, line and next slide, as far as `layout`
/// shows them.
#[must_use]
pub fn place_parts(
  fonts: &mut FontBook,
  state: &OutputState,
  layout: &ConfidenceLayout,
  clock: &WallClock,
) -> Vec<Card> {
  let readouts = &Readouts::new(state, clock);
  let mut parts = Vec::new();
  let (left, right) = (SIDE, STAGE_WIDTH as f32 - SIDE);
  let mut top = TOP;
  let mut bottom = STAGE_HEIGHT as f32 - BOTTOM;
  if layout.show_header {
    parts.push(place_header(fonts, state, layout, readouts));
    top += HEADER;
  }
  let next = Rect::new(left, bottom - NEXT, right, bottom);
  if layout.show_next {
    bottom = next.top - DIVIDER_GAP - DIVIDER;
  }
  let lyrics = Rect::new(left, top, right, bottom);
  parts.push(place_lyrics(fonts, state, layout, lyrics));
  if layout.show_next {
    let line = Rect::from_xywh(left, bottom, right - left, DIVIDER);
    parts.push(Card::filled(line, LINE));
    parts.push(place_next(fonts, state, layout, next));
  }
  parts
}
