//! presenting_stage::stage_display -- The picture of the Stage window: cards for the people on stage
//! (React `StageRoot.tsx`).
//! Layer: stage  Rank: 2 (state-driven; NEVER imports ui or mutable app state)
//! Invariant: cards are placed as Chromium places React's; timers and the clock come from `WallClock`, so
//!   nobody has to send a state every second.

use presenting_core::group_colors::section_color_css;
use presenting_core::js_text::js_trim;
use presenting_core::stage_host::{
  STAGE_HEIGHT, STAGE_WIDTH, StageFrame, StageRenderHost, WallClock,
};
use presenting_core::timers::{FormattedTimerDisplay, format_local_clock};
use presenting_core::types::{
  ClockFormat, ConfidenceLayout, OutputState, ShowState, SlideContent, StageItem, StageItemKind,
  TextAlign, TextStyle, TimerKind, TimerState, TimerStatus, default_stage_layout,
};
use skia_safe::{Canvas, Color, Color4f, Paint, Point, RRect, Rect};

use crate::confidence_display::place_parts;
use crate::css::parse_color;
use crate::overlays::{blink, display};
use crate::surface::draw_on;
use crate::text::{FontBook, Paragraph, TextLook, weight_of, with_opacity};

pub(crate) const MONO: &str = "\"JetBrains Mono\", monospace";
/// Size of clock and timers (user, 2026-12-28): the largest at which `05:34:49 PM` fits into its card of the
/// default layout. React has 62 for the clock and 78 for the timers.
const DIGITS: f64 = 74.0;
/// Wide enough for any text on one line.
const ONE_LINE: f32 = 1_000_000.0;
/// Space between the letters of a caption, as a share of its size.
const CAPTION_SPACING: f32 = 0.06;
/// Space between the cue label and the cue.
const CUE_GAP: f32 = 24.0;
/// How strongly a dimmed badge loses its colour, and its opacity.
const DIMMED_GRAY: f32 = 0.75;
const DIMMED_OPACITY: f32 = 0.45;
/// Opacity of the lyrics while they are cleared on the output.
const CLEARED_OPACITY: f32 = 0.6;

pub(crate) const fn rgb(hex: u32) -> Color {
  Color::new(0xFF00_0000 | hex)
}

const CARD: Color = rgb(0x13110D);
pub(crate) const LINE: Color = rgb(0x2B2622);
const AMBER: Color = rgb(0xEC9C14);
const YELLOW: Color = rgb(0xF2BB2D);
const FAINT: Color = rgb(0x5B574A);
const DIM: Color = rgb(0x81796A);
const MUTED: Color = rgb(0xACA59A);
const SOFT: Color = rgb(0xD8D5CF);
const RED: Color = rgb(0xE84B4B);
pub(crate) const LIGHT_RED: Color = rgb(0xF37676);

/// A filled box behind a text: a section badge, the title of the next item, the cue label.
pub struct Plate {
  /// The box, in stage pixels.
  pub area: Rect,
  radius: f32,
  fill: Color,
  /// A border 1 px wide.
  border: Option<Color>,
}

/// One text of a card, with the plate it stands on.
pub struct Piece {
  /// The box behind the text.
  pub plate: Option<Plate>,
  /// Top left corner of the text, in stage pixels.
  pub at: Point,
  /// The text.
  pub text: Paragraph,
  opacity: f32,
  is_blinking: bool,
}

impl Piece {
  pub(crate) fn new(text: Paragraph, left: f32, top: f32) -> Self {
    Self {
      plate: None,
      at: Point::new(left, top),
      text,
      opacity: 1.0,
      is_blinking: false,
    }
  }
}

/// One item of the layout, placed on the stage.
pub struct Card {
  /// The outer box, in stage pixels.
  pub area: Rect,
  /// Its texts, lowest first.
  pub pieces: Vec<Piece>,
  fill: Color,
  border: Color,
  border_width: f32,
  radius: f32,
}

impl Card {
  /// A box without colour and border; texts are cut off at its edge.
  pub(crate) fn plain(area: Rect) -> Self {
    Self::filled(area, Color::TRANSPARENT)
  }

  /// A box in one colour.
  pub(crate) fn filled(area: Rect, fill: Color) -> Self {
    Self {
      area,
      pieces: Vec::new(),
      fill,
      border: Color::TRANSPARENT,
      border_width: 0.0,
      radius: 0.0,
    }
  }

  /// The box of `item` with React's default look.
  fn new(item: &StageItem) -> Self {
    let (width, height) = (STAGE_WIDTH as f32, STAGE_HEIGHT as f32);
    let own = |css: &Option<String>, default: Color| {
      let css = css.as_deref().filter(|css| !css.is_empty());
      css.map_or(default, |css| {
        parse_color(css).unwrap_or(Color::TRANSPARENT)
      })
    };
    Self {
      area: Rect::from_xywh(
        item.x as f32 * width,
        item.y as f32 * height,
        item.w as f32 * width,
        item.h as f32 * height,
      ),
      pieces: Vec::new(),
      fill: own(&item.fill, CARD),
      border: own(&item.border_color, LINE),
      border_width: 2.0,
      radius: item.radius.unwrap_or(20.0).max(0.0) as f32,
    }
  }

  /// The room for texts inside border and padding.
  fn inner(&self, pad_x: f32, pad_y: f32) -> Rect {
    let (dx, dy) = (self.border_width + pad_x, self.border_width + pad_y);
    let area = self.area;
    let right = (area.right - dx).max(area.left + dx);
    let bottom = (area.bottom - dy).max(area.top + dy);
    Rect::new(area.left + dx, area.top + dy, right, bottom)
  }
}

/// The texts of the clock and of the two timers at one moment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Readouts {
  pub(crate) clock: String,
  countdown: FormattedTimerDisplay,
  /// The countdown of the Confidence window: the first one, also when another one runs.
  pub(crate) first_countdown: Option<FormattedTimerDisplay>,
  elapsed: FormattedTimerDisplay,
}

impl Readouts {
  pub(crate) fn new(state: &OutputState, clock: &WallClock) -> Self {
    let timers = &state.timers;
    let format = timers.iter().find(|timer| timer.kind == TimerKind::Clock);
    let format = format.and_then(|timer| timer.clock_format);
    let is_countdown =
      |timer: &&TimerState| matches!(timer.kind, TimerKind::Countdown | TimerKind::CountdownTo);
    let on_stage = || timers.iter().filter(|timer| timer.show_on_stage);
    let mut countdowns = on_stage().filter(is_countdown);
    let running = countdowns
      .clone()
      .find(|timer| timer.status == TimerStatus::Running);
    let first = countdowns.next();
    let elapsed = on_stage().find(|timer| timer.kind == TimerKind::Elapsed);
    // Without a timer the card stays and shows 00:00.
    let read = |timer: Option<&TimerState>| {
      let none = || FormattedTimerDisplay {
        text: "00:00".to_string(),
        is_overrun: false,
        is_done: false,
        is_running: false,
        is_blinking: false,
      };
      timer.map_or_else(none, |timer| display(timer, clock))
    };
    Self {
      clock: format_local_clock(
        clock.epoch_ms,
        clock.utc_offset_minutes,
        format.unwrap_or(ClockFormat::Auto),
        clock.style,
      ),
      countdown: read(running.or(first)),
      first_countdown: first.map(|timer| display(timer, clock)),
      elapsed: read(elapsed),
    }
  }

  fn is_blinking(&self) -> bool {
    self.countdown.is_blinking || self.elapsed.is_blinking
  }
}

/// Height of a line with CSS `line-height: normal` in Inter, as Chromium rounds it.
fn normal_line(size: f32) -> f32 {
  (size * 0.96875).round() + (size * 0.241_48).round()
}

/// Inter in `size` px, aligned left, with a normal line height.
pub(crate) fn look(size: f64, weight: f32, color: Color) -> TextLook {
  let base = TextLook::new(&TextStyle::default(), size);
  TextLook {
    weight,
    color,
    align: TextAlign::Left,
    line_height: normal_line(base.size) / base.size,
    ..base
  }
}

/// Bold capitals: the name of a card or of a section.
pub(crate) fn caption(size: f64, color: Color) -> TextLook {
  TextLook {
    letter_spacing: CAPTION_SPACING * size as f32,
    uppercase: true,
    ..look(size, 700.0, color)
  }
}

/// Digits of a clock or timer.
fn digits(size: f64, color: Color) -> TextLook {
  TextLook {
    family: MONO.to_string(),
    line_height: 1.05,
    ..look(size, 700.0, color)
  }
}

/// `text` on one line, and its width.
pub(crate) fn on_one_line(fonts: &mut FontBook, look: &TextLook, text: &str) -> (f32, Paragraph) {
  let paragraph = fonts.paragraph(look, None, text, false, ONE_LINE);
  let width = paragraph.line_boxes().first().map_or(0.0, |row| row[2]);
  (width, paragraph)
}

/// `text` on one line; one that is wider than `max_width` ends with `…` (CSS `text-overflow: ellipsis`).
pub(crate) fn cut_to_width(
  fonts: &mut FontBook,
  look: &TextLook,
  text: &str,
  max_width: f32,
) -> Paragraph {
  let (width, paragraph) = on_one_line(fonts, look, text);
  if width <= max_width {
    return paragraph;
  }
  let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
  let ends: Vec<usize> = text.char_indices().map(|(at, _)| at).collect();
  let mut cut = |count: usize| {
    let kept = format!("{}\u{2026}", &text[..ends[count]]);
    on_one_line(fonts, look, &kept)
  };
  // The longest start that fits; without one only the dots stay.
  let (mut fits, mut too_long) = (0, ends.len());
  while fits + 1 < too_long {
    let middle = usize::midpoint(fits, too_long);
    if cut(middle).0 <= max_width {
      fits = middle;
    } else {
      too_long = middle;
    }
  }
  cut(fits).1
}

/// `text` on a plate around it whose top left corner is at the origin.
fn on_plate(
  fonts: &mut FontBook,
  look: &TextLook,
  text: &str,
  padding: (f32, f32),
  fill: Color,
) -> Piece {
  let (width, text) = on_one_line(fonts, look, text);
  let size = (width + 2.0 * padding.0, text.height() + 2.0 * padding.1);
  let mut piece = Piece::new(text, padding.0, padding.1);
  piece.plate = Some(Plate {
    area: Rect::from_size(size),
    radius: 10.0,
    fill,
    border: None,
  });
  piece
}

/// Width and height of the plate of `piece`.
pub(crate) fn plate_size(piece: &Piece) -> (f32, f32) {
  let area = piece.plate.as_ref().map(|plate| plate.area);
  area.map_or((0.0, 0.0), |area| (area.width(), area.height()))
}

pub(crate) fn move_by(piece: &mut Piece, dx: f32, dy: f32) {
  piece.at.offset((dx, dy));
  if let Some(plate) = &mut piece.plate {
    plate.area.offset((dx, dy));
  }
}

/// Colour of a section type in React's `tokens.css`.
fn section_color(section_type: Option<&str>) -> Color {
  let Some(section_type) = section_type.filter(|name| !name.is_empty()) else {
    return rgb(0x474339);
  };
  match section_color_css(section_type, &[]).as_str() {
    "var(--section-verse)" => rgb(0x3B82F6),
    "var(--section-chorus)" => rgb(0xE11D48),
    "var(--section-bridge)" => rgb(0xA855F7),
    "var(--section-pre-chorus)" => rgb(0x06B6D4),
    "var(--section-tag)" => rgb(0xEC4899),
    "var(--section-intro)" => rgb(0x22C55E),
    "var(--section-outro)" => rgb(0x64748B),
    _ => rgb(0x71717A),
  }
}

/// CSS `filter: grayscale(DIMMED_GRAY)`.
fn less_colorful(color: Color) -> Color {
  let [r, g, b] = [color.r(), color.g(), color.b()].map(f32::from);
  let gray = 0.2126 * r + 0.7152 * g + 0.0722 * b;
  let [r, g, b] = [r, g, b].map(|channel| (channel + (gray - channel) * DIMMED_GRAY).round() as u8);
  Color::from_rgb(r, g, b)
}

/// The badge of the section of `slide` with its top left corner at the origin; `None` without a label.
pub(crate) fn badge_of(
  fonts: &mut FontBook,
  slide: Option<&SlideContent>,
  size: f64,
  padding: (f32, f32),
  radius: f32,
  is_dimmed: bool,
) -> Option<Piece> {
  let slide = slide?;
  let label = slide.section_label.as_deref();
  let label = label.filter(|label| !label.is_empty())?;
  let mut fill = section_color(slide.section_type.as_deref());
  if is_dimmed {
    fill = less_colorful(fill);
  }
  let mut badge = on_plate(fonts, &caption(size, Color::WHITE), label, padding, fill);
  if let Some(plate) = &mut badge.plate {
    plate.radius = radius;
  }
  badge.opacity = if is_dimmed { DIMMED_OPACITY } else { 1.0 };
  Some(badge)
}

/// The top row of a card: `title` left and the badge of the slide's section right. Returns its bottom.
fn place_header(
  fonts: &mut FontBook,
  card: &mut Card,
  inner: Rect,
  (title, color): (&str, Color),
  slide: Option<&SlideContent>,
  is_dimmed: bool,
) -> f32 {
  let badge = badge_of(fonts, slide, 22.0, (18.0, 8.0), 10.0, is_dimmed);
  let (badge_width, badge_height) = badge.as_ref().map_or((0.0, 0.0), plate_size);
  let gap = if badge.is_some() { 16.0 } else { 0.0 };
  let room = inner.width() - badge_width - gap;
  let title = wrapped(fonts, &caption(22.0, color), title, room);
  let height = title.height().max(badge_height);
  let top = inner.top + (height - title.height()) / 2.0;
  card.pieces.push(Piece::new(title, inner.left, top));
  if let Some(mut badge) = badge {
    let top = inner.top + (height - badge_height) / 2.0;
    move_by(&mut badge, inner.right - badge_width, top);
    card.pieces.push(badge);
  }
  inner.top + height
}

/// `text` as wide as it is, or wrapped at `width`: rounding must not break a text that just fits.
pub(crate) fn wrapped(fonts: &mut FontBook, look: &TextLook, text: &str, width: f32) -> Paragraph {
  if look.align == TextAlign::Left {
    let (own, paragraph) = on_one_line(fonts, look, text);
    if own <= width {
      return paragraph;
    }
  }
  fonts.paragraph(look, None, text, false, width.max(0.0))
}

/// The lines of a slide; a verse starts with its number (React `extractLines`).
pub(crate) fn lines_of(slide: Option<&SlideContent>) -> Vec<String> {
  let Some(slide) = slide else {
    return Vec::new();
  };
  let spans = slide.verse_spans.iter().flatten();
  let spans: Vec<String> = spans
    .map(|span| match span.verse_number {
      Some(number) => format!("{number} {}", span.text),
      None => span.text.clone(),
    })
    .collect();
  if spans.is_empty() {
    slide.lines.clone()
  } else {
    spans
  }
}

/// Own font size, weight and line height of `item`, else React's for its kind.
fn typography(item: &StageItem, size: f64, weight: f32, line_height: f64) -> (f64, f32, f32) {
  let style = item.style.as_ref();
  let own_weight = style.filter(|style| style.font_weight.is_some());
  let line_height = style
    .and_then(|style| style.line_height)
    .unwrap_or(line_height);
  (
    font_size(item, size),
    own_weight.map_or(weight, weight_of),
    line_height as f32,
  )
}

fn font_size(item: &StageItem, default: f64) -> f64 {
  let own = item.style.as_ref().and_then(|style| style.font_size);
  own.unwrap_or(default)
}

fn align(item: &StageItem) -> TextAlign {
  let own = item.style.as_ref().and_then(|style| style.align);
  own.unwrap_or(TextAlign::Left)
}

fn text_color(item: &StageItem, default: Color) -> Color {
  let own = item.style.as_ref().and_then(|style| style.color.as_deref());
  own.map_or(default, |css| parse_color(css).unwrap_or(Color::WHITE))
}

/// The cover that hides the lyrics on the output, in capitals.
pub(crate) fn hidden_by(state: &OutputState) -> Option<&'static str> {
  match state.show_state {
    ShowState::Black => Some("BLACK"),
    ShowState::Logo => Some("LOGO"),
    ShowState::Program | ShowState::Clear => None,
  }
}

/// The lyrics are cleared on the output. They stay readable here, so the leaders keep their place in the
/// song.
pub(crate) fn is_cleared(state: &OutputState) -> bool {
  hidden_by(state).is_none() && (state.show_state == ShowState::Clear || state.cleared.content)
}

/// The lines of the live slide with its reference, or what stands in their place.
pub(crate) struct Lyrics {
  /// Extra space above, and the text.
  rows: Vec<(f32, Paragraph)>,
  opacity: f32,
}

impl Lyrics {
  /// Height with `gap` between the lines.
  pub(crate) fn height(&self, gap: f32) -> f32 {
    let rows = self.rows.iter().map(|(space, text)| space + text.height());
    rows.sum::<f32>() + gap * self.rows.len().saturating_sub(1) as f32
  }

  /// Puts the lines below each other into `card`.
  pub(crate) fn place(self, card: &mut Card, left: f32, mut top: f32, gap: f32) {
    for (space, text) in self.rows {
      top += space;
      let height = text.height();
      let mut piece = Piece::new(text, left, top);
      piece.opacity = self.opacity;
      card.pieces.push(piece);
      top += height + gap;
    }
  }
}

/// Lays the live slide out in `width`; `sizes` are those of a note like "Output Black" and of the reference.
pub(crate) fn lyrics_of(
  fonts: &mut FontBook,
  state: &OutputState,
  lyrics: &TextLook,
  sizes: (f64, f64),
  width: f32,
) -> Lyrics {
  let is_cleared = is_cleared(state);
  let small = |size: f64, color: Color| TextLook {
    align: lyrics.align,
    line_height: lyrics.line_height,
    ..look(size, 500.0, color)
  };
  let lines = match hidden_by(state) {
    Some(_) => Vec::new(),
    None => lines_of(Some(&state.content)),
  };
  let mut rows = Vec::new();
  let mut push = |space: f32, look: &TextLook, text: &str| {
    rows.push((space, fonts.paragraph(look, None, text, false, width)));
  };
  if lines.is_empty() {
    let text = match state.show_state {
      ShowState::Black => "Output Black",
      ShowState::Logo => "Output Logo",
      _ if is_cleared => "Lyrics Cleared",
      _ => "Waiting for slide\u{2026}",
    };
    push(0.0, &small(sizes.0, FAINT), text);
  } else {
    let mut lyrics = lyrics.clone();
    if is_cleared {
      lyrics.color = rgb(0x736E66);
    }
    for line in &lines {
      push(0.0, &lyrics, line);
    }
    let reference = state.content.reference.as_deref();
    if let Some(reference) = reference.filter(|text| !text.is_empty()) {
      let color = if is_cleared { FAINT } else { MUTED };
      push(12.0, &small(sizes.1, color), reference);
    }
  }
  Lyrics {
    rows,
    opacity: if is_cleared { CLEARED_OPACITY } else { 1.0 },
  }
}

/// The label that the palette of the Stage mode gives a new box for the current slide.
const PALETTE_LABEL: &str = "CURRENT SLIDE";

/// The heading of the current slide's card: its name, then the slide number or what hides the lyrics.
fn title_of_current(item: &StageItem, state: &OutputState) -> String {
  let content = &state.content;
  let number = content.slide_number.filter(|number| *number > 0);
  let total = content.total_slides.filter(|total| *total > 0);
  // User, 2026-12-29: the own label replaces React's fixed word. A box added from the palette is called
  // "CURRENT SLIDE" by itself, which would read twice in front of the slide number.
  let own = item.label.as_deref().map(str::trim);
  let own = own.filter(|label| !label.is_empty() && !label.eq_ignore_ascii_case(PALETTE_LABEL));
  let name = own.unwrap_or("CURRENT");
  let mut title = match (hidden_by(state), number.zip(total)) {
    (Some(cover), _) => format!("{name} \u{b7} {cover}"),
    (None, Some((number, total))) => format!("{name} \u{b7} SLIDE {number} OF {total}"),
    (None, None) => name.to_string(),
  };
  if is_cleared(state) {
    title.push_str(" \u{b7} CLEARED");
  }
  title
}

fn place_current(fonts: &mut FontBook, item: &StageItem, state: &OutputState) -> Card {
  let content = &state.content;
  let hidden = hidden_by(state);
  let is_cleared = is_cleared(state);
  let is_off = is_cleared || hidden.is_some();
  let title = title_of_current(item, state);

  let mut card = Card::new(item);
  card.border = if is_off { rgb(0x3B362F) } else { AMBER };
  card.border_width = 3.0;
  let inner = card.inner(36.0, 28.0);
  let title = (title.as_str(), if is_off { DIM } else { YELLOW });
  let top = place_header(fonts, &mut card, inner, title, Some(content), is_cleared) + 24.0;

  let (size, weight, line_height) = typography(item, 64.0, 700.0, 1.24);
  let lyrics = TextLook {
    align: align(item),
    line_height,
    ..look(size, weight, text_color(item, Color::WHITE))
  };
  let lyrics = lyrics_of(fonts, state, &lyrics, (40.0, 32.0), inner.width());
  lyrics.place(&mut card, inner.left, top, 14.0);
  card
}

fn place_next(fonts: &mut FontBook, item: &StageItem, state: &OutputState) -> Card {
  let next = state.next_preview.as_ref();
  let is_next_item = next.is_some_and(|next| next.is_next_item_preview == Some(true));
  let mut card = Card::new(item);
  let inner = card.inner(36.0, 28.0);
  let title = item.label.as_deref().unwrap_or("NEXT");
  let mut top = place_header(fonts, &mut card, inner, (title, MUTED), next, false) + 22.0;

  let (size, weight, line_height) = typography(item, 40.0, 500.0, 1.32);
  let color = if is_next_item { YELLOW } else { SOFT };
  let mut look_of_lines = TextLook {
    line_height,
    ..look(size, weight, color)
  };
  let mut lines = lines_of(next);
  if lines.is_empty() {
    lines.push("End of deck".to_string());
    look_of_lines.size = 30.0;
    look_of_lines.color = FAINT;
  }
  for line in &lines {
    let text = fonts.paragraph(&look_of_lines, None, line, false, inner.width());
    let height = text.height();
    card.pieces.push(Piece::new(text, inner.left, top));
    top += height + 10.0;
  }

  let item_title = state.next_item_title.as_deref().filter(|t| !t.is_empty());
  if let Some(item_title) = item_title.filter(|_| !is_next_item) {
    // It stands at the bottom and covers lines that reach it.
    let text = format!("Next item: {item_title}");
    let (pad_x, pad_y) = (23.0, 19.0); // with the border
    let room = inner.width() - 2.0 * pad_x;
    let text = wrapped(fonts, &look(24.0, 600.0, AMBER), &text, room);
    let height = text.height() + 2.0 * pad_y;
    let top = (inner.bottom - height).max(inner.top + 20.0);
    let mut footer = Piece::new(text, inner.left + pad_x, top + pad_y);
    footer.plate = Some(Plate {
      area: Rect::from_xywh(inner.left, top, inner.width(), height),
      radius: 14.0,
      fill: rgb(0x1E1B15),
      border: Some(LINE),
    });
    card.pieces.push(footer);
  }
  card
}

/// A card with a name at the top and `text` at the bottom.
fn place_readout(
  fonts: &mut FontBook,
  mut card: Card,
  (name, name_color): (&str, Color),
  (text, look): (&str, TextLook),
  can_wrap: bool,
) -> Card {
  let inner = card.inner(36.0, 28.0);
  let name = wrapped(fonts, &caption(20.0, name_color), name, inner.width());
  let text = if can_wrap {
    wrapped(fonts, &look, text, inner.width())
  } else {
    on_one_line(fonts, &look, text).1
  };
  let top = (inner.bottom - text.height()).max(inner.top + name.height());
  card.pieces.push(Piece::new(name, inner.left, inner.top));
  card.pieces.push(Piece::new(text, inner.left, top));
  card
}

fn place_clock(fonts: &mut FontBook, item: &StageItem, readouts: &Readouts) -> Card {
  let name = (item.label.as_deref().unwrap_or("CLOCK"), DIM);
  let look = digits(font_size(item, DIGITS), Color::WHITE);
  let text = (readouts.clock.as_str(), look);
  place_readout(fonts, Card::new(item), name, text, false)
}

fn place_countdown(fonts: &mut FontBook, item: &StageItem, readouts: &Readouts) -> Card {
  let shown = &readouts.countdown;
  let mut card = Card::new(item);
  let (border, name_color, color) = if shown.is_overrun {
    (RED, LIGHT_RED, LIGHT_RED)
  } else {
    (rgb(0x92400E), AMBER, rgb(0xF59E0B))
  };
  card.border = border;
  let name = (item.label.as_deref().unwrap_or("COUNTDOWN"), name_color);
  let text = (shown.text.as_str(), digits(font_size(item, DIGITS), color));
  let mut card = place_readout(fonts, card, name, text, true);
  if let Some(text) = card.pieces.last_mut() {
    text.is_blinking = shown.is_blinking;
  }
  card
}

fn place_elapsed(fonts: &mut FontBook, item: &StageItem, readouts: &Readouts) -> Card {
  let shown = &readouts.elapsed;
  let mut card = Card::new(item);
  let (name_color, color) = if shown.is_overrun {
    card.border = RED;
    (LIGHT_RED, LIGHT_RED)
  } else {
    (DIM, rgb(0x29BE60))
  };
  let name = item.label.as_deref().unwrap_or("ELAPSED TIMER");
  let text = (shown.text.as_str(), digits(font_size(item, DIGITS), color));
  let mut card = place_readout(fonts, card, (name, name_color), text, true);
  if let Some(text) = card.pieces.last_mut() {
    text.is_blinking = shown.is_blinking;
  }
  card
}

/// The live message, else the notes of the slide.
fn cue_of(state: &OutputState) -> &str {
  let message = state.message.as_ref().filter(|message| message.visible);
  match message.filter(|_| !state.cleared.message) {
    Some(message) => &message.text,
    None => js_trim(state.content.notes.as_deref().unwrap_or_default()),
  }
}

fn place_message(fonts: &mut FontBook, item: &StageItem, state: &OutputState) -> Card {
  let mut card = Card::new(item);
  card.fill = rgb(0x3A1E08);
  card.border = rgb(0xB45309);
  let inner = card.inner(28.0, 18.0);
  let name = item.label.as_deref().unwrap_or("SPEAKER CUE");
  let name_look = caption(20.0, rgb(0x0D0B08));
  let mut name = on_plate(fonts, &name_look, name, (18.0, 10.0), rgb(0xF59E0B));
  let (name_width, name_height) = plate_size(&name);
  let middle = inner.center_y();
  move_by(&mut name, inner.left, middle - name_height / 2.0);
  card.pieces.push(name);

  let (text, color) = match cue_of(state) {
    "" => ("No speaker cue", MUTED),
    cue => (cue, rgb(0xFAFAF9)),
  };
  let left = inner.left + name_width + CUE_GAP;
  let look = look(font_size(item, 30.0), 600.0, color);
  let text = cut_to_width(fonts, &look, text, inner.right - left);
  let top = middle - text.height() / 2.0;
  card.pieces.push(Piece::new(text, left, top));
  card
}

fn place_text(fonts: &mut FontBook, item: &StageItem) -> Card {
  let mut card = Card::new(item);
  let inner = card.inner(24.0, 12.0);
  let (size, weight, _) = typography(item, 28.0, 600.0, 1.0);
  let look = TextLook {
    align: align(item),
    ..look(size, weight, text_color(item, SOFT))
  };
  let text = item.text.as_deref().or(item.label.as_deref());
  let text = text.unwrap_or_default();
  let text = fonts.paragraph(&look, None, text, false, inner.width());
  // CSS `justify-content: center`: a text that is too tall sticks out equally at both ends.
  let top = inner.center_y() - text.height() / 2.0;
  card.pieces.push(Piece::new(text, inner.left, top));
  card
}

/// The cards of the Stage window for `state` at the time of `clock`, lowest first.
#[must_use]
pub fn place_cards(fonts: &mut FontBook, state: &OutputState, clock: &WallClock) -> Vec<Card> {
  let readouts = Readouts::new(state, clock);
  let default;
  let layout = match &state.stage_layout {
    Some(layout) => layout,
    None => {
      default = default_stage_layout();
      &default
    }
  };
  let cards = layout.items.iter().map(|item| match item.kind {
    StageItemKind::Current => place_current(fonts, item, state),
    StageItemKind::Next => place_next(fonts, item, state),
    StageItemKind::Clock => place_clock(fonts, item, &readouts),
    StageItemKind::Countdown => place_countdown(fonts, item, &readouts),
    StageItemKind::Timer => place_elapsed(fonts, item, &readouts),
    StageItemKind::Message => place_message(fonts, item, state),
    StageItemKind::Text => place_text(fonts, item),
  });
  cards.collect()
}

/// A filled box with rounded corners and a border inside its edge. Returns the box inside the border.
fn draw_plate(
  canvas: &Canvas,
  area: Rect,
  radius: f32,
  fill: Color,
  (border, width): (Color, f32),
) -> RRect {
  let outline = RRect::new_rect_xy(area, radius, radius);
  let mut paint = Paint::new(Color4f::from(fill), None);
  paint.set_anti_alias(true);
  canvas.draw_rrect(outline, &paint);
  let inner_radius = (radius - width).max(0.0);
  let inside = RRect::new_rect_xy(area.with_inset((width, width)), inner_radius, inner_radius);
  if width > 0.0 {
    paint.set_color(border);
    canvas.draw_drrect(outline, inside, &paint);
  }
  inside
}

fn draw_card(fonts: &mut FontBook, canvas: &Canvas, card: &Card, now_ms: i64) {
  let border = (card.border, card.border_width);
  let inside = draw_plate(canvas, card.area, card.radius, card.fill, border);
  canvas.save();
  canvas.clip_rrect(inside, None, true);
  for piece in &card.pieces {
    let blinking = if piece.is_blinking {
      blink(now_ms)
    } else {
      1.0
    };
    with_opacity(canvas, piece.opacity * blinking, || {
      if let Some(plate) = &piece.plate {
        let border = plate.border.map_or((plate.fill, 0.0), |color| (color, 1.0));
        draw_plate(canvas, plate.area, plate.radius, plate.fill, border);
      }
      fonts.draw(canvas, &piece.text, piece.at);
    });
  }
  canvas.restore();
}

/// Draws the Stage or the Confidence window. It has no fades: people on stage need the new text at once.
pub struct StageDisplay {
  fonts: FontBook,
  /// Set for the Confidence window; the Stage window finds its layout in the state.
  confidence: Option<ConfidenceLayout>,
  state: Option<OutputState>,
  clock: WallClock,
  readouts: Option<Readouts>,
  is_stale: bool,
}

impl StageDisplay {
  /// The Stage window. Reads the system's font list, which takes a moment.
  #[must_use]
  pub fn new() -> Self {
    Self {
      fonts: FontBook::new(),
      confidence: None,
      state: None,
      clock: WallClock::default(),
      readouts: None,
      is_stale: true,
    }
  }

  /// The Confidence window with `layout`.
  #[must_use]
  pub fn confidence(layout: ConfidenceLayout) -> Self {
    Self {
      confidence: Some(layout),
      ..Self::new()
    }
  }

  /// Read the timers again; another text means another picture.
  fn read_timers(&mut self) {
    let state = self.state.as_ref();
    let readouts = state.map(|state| Readouts::new(state, &self.clock));
    if readouts != self.readouts {
      self.readouts = readouts;
      self.is_stale = true;
    }
  }
}

impl Default for StageDisplay {
  fn default() -> Self {
    Self::new()
  }
}

impl StageRenderHost for StageDisplay {
  fn set_state(&mut self, state: &OutputState) {
    if self.state.as_ref() == Some(state) {
      return;
    }
    self.state = Some(state.clone());
    self.is_stale = true;
    self.read_timers();
  }

  fn set_clock(&mut self, clock: WallClock) {
    self.clock = clock;
    self.read_timers();
  }

  fn needs_frame(&self, _now_ms: i64) -> bool {
    let is_blinking = self.readouts.as_ref().is_some_and(Readouts::is_blinking);
    self.is_stale || (is_blinking && self.confidence.is_none())
  }

  fn render(&mut self, now_ms: i64, width: u32) -> StageFrame {
    self.is_stale = false;
    let mut frame = StageFrame::black(width);
    let Some(state) = &self.state else {
      return frame;
    };
    let (cards, background) = match &self.confidence {
      Some(layout) => {
        let cards = place_parts(&mut self.fonts, state, layout, &self.clock);
        (cards, parse_color(&layout.background_color))
      }
      None => (place_cards(&mut self.fonts, state, &self.clock), None),
    };
    let scale = frame.width as f32 / STAGE_WIDTH as f32;
    let fonts = &mut self.fonts;
    let drawn = draw_on(&mut frame, |canvas| {
      if let Some(color) = background {
        canvas.draw_color(Color4f::from(color), None);
      }
      canvas.scale((scale, scale));
      for card in &cards {
        draw_card(fonts, canvas, card, now_ms);
      }
    });
    if let Err(error) = drawn {
      tracing::error!(%error, "Could not draw a text window");
    }
    frame
  }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
  use presenting_core::timers::create_default_timers;
  use presenting_core::types::{BackgroundPriority, create_initial_output_state};

  use super::*;

  /// The Stage window reads the same as the Output (D38).
  #[test]
  fn readouts_equal_the_timers_of_the_output() {
    let clock = WallClock {
      epoch_ms: 1_800_000_000_000,
      ..WallClock::default()
    };
    let now = clock.epoch_ms;
    let base = TimerState {
      status: TimerStatus::Running,
      show_on_output: true,
      ..create_default_timers().remove(0)
    };
    let to_time = TimerState {
      kind: TimerKind::CountdownTo,
      paused_remaining_ms: None,
      ..base.clone()
    };
    let cases = [
      ("runs", 90_000, base.clone(), "03:30", false),
      ("holds zero", 400_000, base.clone(), "00:00", true),
      (
        "was an elapsed timer before",
        400_000,
        TimerState {
          allow_overrun: None,
          ..base.clone()
        },
        "00:00",
        true,
      ),
      (
        "overrun",
        400_000,
        TimerState {
          allow_overrun: Some(true),
          ..base.clone()
        },
        "-01:40",
        false,
      ),
      (
        "end message",
        400_000,
        TimerState {
          allow_overrun: None,
          end_message: Some(" Welcome ".to_string()),
          ..base
        },
        "Welcome",
        false,
      ),
      (
        "to a time, paused",
        0,
        TimerState {
          status: TimerStatus::Paused,
          target_epoch_ms: Some(now + 60_000),
          paused_remaining_ms: Some(120_000.0),
          ..to_time
        },
        "02:00",
        false,
      ),
    ];
    for (name, ago, mut timer, want, blinks) in cases {
      timer.started_at_epoch_ms = Some(now - ago);
      let mut state = create_initial_output_state(BackgroundPriority::Slide, None, None, None, 0.0);
      state.timers = vec![timer];
      let read = Readouts::new(&state, &clock);
      assert_eq!(read.countdown.text, want, "{name}");
      assert_eq!(read.is_blinking(), blinks, "{name}");
      let output = crate::overlays::timer_displays(&state, &clock);
      assert_eq!(read.countdown, output[0], "{name}");
      assert_eq!(read.first_countdown, Some(output[0].clone()), "{name}");
    }
  }

  #[test]
  fn the_own_label_replaces_the_word_current() {
    let mut state = create_initial_output_state(BackgroundPriority::Slide, None, None, None, 0.0);
    let title = |label: Option<&str>, state: &OutputState| {
      let mut item = default_stage_layout().items.remove(0);
      assert_eq!(item.kind, StageItemKind::Current);
      item.label = label.map(str::to_string);
      title_of_current(&item, state)
    };
    assert_eq!(title(Some("CS"), &state), "CS");
    (state.content.slide_number, state.content.total_slides) = (Some(2), Some(5));
    assert_eq!(title(Some("CS"), &state), "CS \u{b7} SLIDE 2 OF 5");
    // No label, an emptied one, and the one that the palette gives by itself.
    for label in [None, Some(""), Some("  "), Some("CURRENT SLIDE")] {
      let shown = title(label, &state);
      assert_eq!(shown, "CURRENT \u{b7} SLIDE 2 OF 5", "{label:?}");
    }
    state.show_state = ShowState::Black;
    assert_eq!(title(Some("CS"), &state), "CS \u{b7} BLACK");
    state.show_state = ShowState::Program;
    state.cleared.content = true;
    let cleared = "CS \u{b7} SLIDE 2 OF 5 \u{b7} CLEARED";
    assert_eq!(title(Some("CS"), &state), cleared);
  }
}
