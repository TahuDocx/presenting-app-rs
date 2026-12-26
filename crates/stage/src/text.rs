//! presenting_stage::text -- Lays text out with parley and draws its glyphs with Skia.
//! Layer: stage  Rank: 2
//! Invariant: sizes and line breaks equal Chromium's for the same CSS values; user text never panics.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

use parley::fontique::Blob;
use parley::{
  Alignment, AlignmentOptions, FontContext, FontData, FontFamily, FontWeight, Layout,
  LayoutContext, LineHeight, PositionedLayoutItem, StyleProperty, VerticalAlign,
};
use presenting_core::types::{FontWeight as CssWeight, TextAlign, TextStyle};
use skia_safe::canvas::{GlyphPositions, SaveLayerRec};
use skia_safe::{
  Canvas, Color, Data, Font, FontHinting, FontMgr, Paint, PaintStyle, Point, Typeface,
};
use skia_safe::{image_filters, scalar};

use crate::css::{Shadow, Stroke, parse_color, parse_shadow, parse_stroke};

/// Font list of a text without its own (React `buildTextStyle`).
pub const DEFAULT_FAMILY: &str = "Inter, system-ui, sans-serif";
/// Font size of a text without its own, in stage pixels.
pub const DEFAULT_SIZE: f64 = 64.0;

/// Verse number: size, gap to the text and opacity, relative to the verse (React `<sup>`).
const NUMBER_SIZE: f32 = 0.58;
const NUMBER_GAP: f32 = 0.26 * NUMBER_SIZE;
const NUMBER_OPACITY: f32 = 0.82;

macro_rules! bundled {
  ($($file:literal),* $(,)?) => {
    [$(include_bytes!(concat!("../../../resources/fonts/", $file)).as_slice()),*]
  };
}

/// The fonts that ship with the app, so a template looks the same on every computer.
static BUNDLED_FONTS: [&[u8]; 25] = bundled![
  "bebas-neue/bebas-neue-latin-400-normal.ttf",
  "inter/inter-latin-400-normal.ttf",
  "inter/inter-latin-500-normal.ttf",
  "inter/inter-latin-600-normal.ttf",
  "inter/inter-latin-700-normal.ttf",
  "jetbrains-mono/jetbrains-mono-latin-400-normal.ttf",
  "jetbrains-mono/jetbrains-mono-latin-500-normal.ttf",
  "jetbrains-mono/jetbrains-mono-latin-600-normal.ttf",
  "jetbrains-mono/jetbrains-mono-latin-700-normal.ttf",
  "lora/lora-latin-400-normal.ttf",
  "lora/lora-latin-500-normal.ttf",
  "lora/lora-latin-600-normal.ttf",
  "lora/lora-latin-700-normal.ttf",
  "montserrat/montserrat-latin-400-normal.ttf",
  "montserrat/montserrat-latin-500-normal.ttf",
  "montserrat/montserrat-latin-600-normal.ttf",
  "montserrat/montserrat-latin-700-normal.ttf",
  "noto-sans/noto-sans-latin-400-normal.ttf",
  "noto-sans/noto-sans-latin-500-normal.ttf",
  "noto-sans/noto-sans-latin-600-normal.ttf",
  "noto-sans/noto-sans-latin-700-normal.ttf",
  "playfair-display/playfair-display-latin-400-normal.ttf",
  "playfair-display/playfair-display-latin-500-normal.ttf",
  "playfair-display/playfair-display-latin-600-normal.ttf",
  "playfair-display/playfair-display-latin-700-normal.ttf",
];

/// Which part of a paragraph a glyph belongs to.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Part {
  #[default]
  Text,
  /// The small raised verse number.
  Number,
}

/// How a text looks: CSS values resolved to numbers.
#[derive(Debug, Clone, PartialEq)]
pub struct TextLook {
  /// CSS font family list.
  pub family: String,
  /// Font size in stage pixels.
  pub size: f32,
  /// Font weight, 1 to 1000.
  pub weight: f32,
  /// Fill colour.
  pub color: Color,
  /// Horizontal alignment.
  pub align: TextAlign,
  /// Line height as a multiple of the font size.
  pub line_height: f32,
  /// Extra space after every letter in stage pixels.
  pub letter_spacing: f32,
  /// Draw capitals.
  pub uppercase: bool,
  /// Soft or hard shadow under the text.
  pub shadow: Option<Shadow>,
  /// Outline under the fill.
  pub stroke: Option<Stroke>,
}

impl TextLook {
  /// Resolves `style` with React's defaults; `size` replaces its font size.
  #[must_use]
  pub fn new(style: &TextStyle, size: f64) -> Self {
    let css = |text: &Option<String>| text.clone().unwrap_or_default();
    Self {
      family: family_of(style).to_string(),
      size: size as f32,
      weight: weight_of(style),
      color: parse_color(&css(&style.color)).unwrap_or(Color::WHITE),
      align: style.align.unwrap_or(TextAlign::Center),
      line_height: style.line_height.unwrap_or(1.25) as f32,
      letter_spacing: 0.0,
      uppercase: style.uppercase == Some(true),
      shadow: parse_shadow(&css(&style.shadow)),
      stroke: parse_stroke(&css(&style.stroke)).filter(|stroke| stroke.width > 0.0),
    }
  }
}

/// CSS font family list of `style`.
#[must_use]
pub fn family_of(style: &TextStyle) -> &str {
  style.font_family.as_deref().unwrap_or(DEFAULT_FAMILY)
}

/// Font weight of `style` as a number; an unknown word counts as normal (400).
#[must_use]
pub fn weight_of(style: &TextStyle) -> f32 {
  let weight = match &style.font_weight {
    None => 600.0,
    Some(CssWeight::Number(number)) => number.as_f64().unwrap_or(400.0) as f32,
    Some(CssWeight::Text(word)) => match word.trim() {
      "bold" => 700.0,
      other => other.parse().unwrap_or(400.0),
    },
  };
  weight.clamp(1.0, 1000.0)
}

/// One laid out paragraph; it may wrap into several visual lines.
pub struct Paragraph {
  layout: Layout<Part>,
  look: TextLook,
  opacity: f32,
  height: f32,
  number_gap: f32,
}

impl Paragraph {
  /// Height in stage pixels; 0 for a text without a visible character, like an empty `<div>`.
  #[must_use]
  pub fn height(&self) -> f32 {
    self.height
  }

  /// Same paragraph, drawn with `opacity` 0..1 as one picture.
  #[must_use]
  pub fn with_opacity(mut self, opacity: f32) -> Self {
    self.opacity = opacity;
    self
  }

  /// Font box `[x, y, width, height]` of every visual line, the verse number apart from its text.
  #[must_use]
  pub fn line_boxes(&self) -> Vec<[f32; 4]> {
    if self.height == 0.0 {
      return Vec::new();
    }
    let mut boxes: Vec<[f32; 4]> = Vec::new();
    for line in self.layout.lines() {
      let mut last = None;
      for item in line.items() {
        let PositionedLayoutItem::GlyphRun(run) = item else {
          continue;
        };
        let part = run.style().brush;
        let metrics = run.run().font_metrics();
        let top = run.baseline() - metrics.ascent;
        let right = run.offset() + run.advance();
        match boxes.last_mut() {
          Some(row) if last == Some(part) => row[2] = right - row[0],
          _ => {
            let height = metrics.ascent + metrics.descent;
            boxes.push([run.offset(), top, run.advance(), height]);
          }
        }
        if part == Part::Number
          && let Some(row) = boxes.last_mut()
        {
          row[2] -= self.number_gap;
        }
        last = Some(part);
      }
      if let Some(row) = boxes.last_mut() {
        row[2] -= line.metrics().hanging_advance;
      }
    }
    boxes
  }
}

/// Fonts and scratch space for text. Make one and keep it: it reads the system's font list.
pub struct FontBook {
  fonts: FontContext,
  layouts: LayoutContext<Part>,
  manager: FontMgr,
  typefaces: HashMap<(u64, u32), Option<Typeface>>,
}

impl Default for FontBook {
  fn default() -> Self {
    Self::new()
  }
}

impl FontBook {
  /// The bundled fonts, with the system's fonts for every other family and script.
  #[must_use]
  pub fn new() -> Self {
    let mut fonts = FontContext::new();
    for file in BUNDLED_FONTS {
      fonts
        .collection
        .register_fonts(Blob::new(Arc::new(file)), None);
    }
    Self {
      fonts,
      layouts: LayoutContext::new(),
      manager: FontMgr::new(),
      typefaces: HashMap::new(),
    }
  }

  /// Lays `text` out in `width` stage pixels, with an optional verse number in front.
  ///
  /// `pre_wrap` keeps spaces and line breaks; else they collapse as in normal HTML text.
  pub fn paragraph(
    &mut self,
    look: &TextLook,
    number: Option<u32>,
    text: &str,
    pre_wrap: bool,
    width: f32,
  ) -> Paragraph {
    let number = number.map(|n| n.to_string()).unwrap_or_default();
    let mut full = number.clone();
    if pre_wrap {
      full.push_str(text);
    } else {
      push_collapsed(&mut full, text);
    }
    if look.uppercase {
      full = full.to_uppercase();
    }
    let number_gap = NUMBER_GAP * look.size;
    let mut builder = self
      .layouts
      .ranged_builder(&mut self.fonts, &full, 1.0, false);
    let family = FontFamily::Source(look.family.as_str().into());
    builder.push_default(StyleProperty::FontFamily(family));
    builder.push_default(StyleProperty::FontSize(look.size));
    builder.push_default(StyleProperty::FontWeight(FontWeight::new(look.weight)));
    let line_height = LineHeight::FontSizeRelative(look.line_height);
    builder.push_default(StyleProperty::LineHeight(line_height));
    builder.push_default(StyleProperty::LetterSpacing(look.letter_spacing));
    if !number.is_empty() {
      let all = 0..number.len();
      builder.push(
        StyleProperty::FontSize(look.size * NUMBER_SIZE),
        all.clone(),
      );
      builder.push(
        StyleProperty::VerticalAlign(VerticalAlign::SUPER),
        all.clone(),
      );
      builder.push(StyleProperty::Brush(Part::Number), all);
      let last = number.len() - 1..number.len();
      builder.push(StyleProperty::LetterSpacing(number_gap), last);
    }
    let mut layout = builder.build(&full);
    layout.break_all_lines(Some(width.max(0.0)));
    let align = match look.align {
      TextAlign::Left => Alignment::Left,
      TextAlign::Center => Alignment::Center,
      TextAlign::Right => Alignment::Right,
    };
    layout.align(align, AlignmentOptions::default());
    let is_blank = full.is_empty() || (!pre_wrap && full.trim().is_empty());
    Paragraph {
      height: if is_blank { 0.0 } else { layout.height() },
      layout,
      look: look.clone(),
      opacity: 1.0,
      number_gap,
    }
  }

  /// Width in pixels of `text` on one line, 1 pixel high: multiply it with the font size.
  fn unit_width(&mut self, family: &str, weight: f32, text: &str) -> f64 {
    const SAMPLE: f32 = 100.0;
    let mut builder = self
      .layouts
      .ranged_builder(&mut self.fonts, text, 1.0, false);
    let family = FontFamily::Source(family.into());
    builder.push_default(StyleProperty::FontFamily(family));
    builder.push_default(StyleProperty::FontSize(SAMPLE));
    builder.push_default(StyleProperty::FontWeight(FontWeight::new(weight)));
    let mut layout = builder.build(text);
    layout.break_all_lines(None);
    f64::from(layout.full_width()) / f64::from(SAMPLE)
  }

  /// Runs `work` with a text measurer for `core::autofit` in the font of `style`.
  pub fn with_measurer<T>(
    &mut self,
    style: &TextStyle,
    work: impl FnOnce(&dyn Fn(&str, f64) -> f64) -> T,
  ) -> T {
    let (family, weight) = (family_of(style), weight_of(style));
    let uppercase = style.uppercase == Some(true);
    // The solver asks for the same words at every size it tries.
    let known: RefCell<HashMap<String, f64>> = RefCell::default();
    let book = RefCell::new(self);
    work(&|text, size| {
      if let Some(unit) = known.borrow().get(text) {
        return unit * size;
      }
      let unit = if uppercase {
        let capitals = text.to_uppercase();
        book.borrow_mut().unit_width(family, weight, &capitals)
      } else {
        book.borrow_mut().unit_width(family, weight, text)
      };
      known.borrow_mut().insert(text.to_string(), unit);
      unit * size
    })
  }

  /// Draws `paragraph` with its top left corner at `origin`.
  ///
  /// # Side Effects
  /// Draws on `canvas`; keeps the fonts it needed.
  pub fn draw(&mut self, canvas: &Canvas, paragraph: &Paragraph, origin: Point) {
    if paragraph.height == 0.0 {
      return;
    }
    let mut parts: Vec<(Part, Vec<GlyphLine>)> = Vec::new();
    for line in paragraph.layout.lines() {
      for item in line.items() {
        let PositionedLayoutItem::GlyphRun(run) = item else {
          continue;
        };
        let source = run.run();
        let Some(typeface) = self.typeface(source.font()) else {
          continue;
        };
        let mut font = Font::from_typeface(typeface, source.font_size());
        // No snapping to pixels: a small preview shows the same shapes as the big output.
        font.set_subpixel(true);
        font.set_hinting(FontHinting::None);
        font.set_linear_metrics(true);
        font.set_baseline_snap(false);
        font.set_embolden(source.synthesis().embolden());
        if let Some(degrees) = source.synthesis().skew() {
          font.set_skew_x(-degrees.to_radians().tan());
        }
        let (glyphs, points) = run
          .positioned_glyphs()
          .map(|glyph| (glyph.id as u16, Point::new(glyph.x, glyph.y)))
          .unzip();
        let part = run.style().brush;
        let row = GlyphLine {
          font,
          glyphs,
          points,
        };
        match parts.iter_mut().find(|(known, _)| *known == part) {
          Some((_, rows)) => rows.push(row),
          None => parts.push((part, vec![row])),
        }
      }
    }
    // An element with an opacity is painted after the plain text around it.
    parts.sort_by_key(|(part, _)| *part == Part::Number);
    canvas.save();
    canvas.translate(origin);
    with_opacity(canvas, paragraph.opacity, || {
      for (part, rows) in &parts {
        let opacity = match part {
          Part::Text => 1.0,
          Part::Number => NUMBER_OPACITY,
        };
        with_opacity(canvas, opacity, || draw_rows(canvas, rows, &paragraph.look));
      }
    });
    canvas.restore();
  }

  /// The Skia font of a parley font, or `None` when Skia cannot read it.
  fn typeface(&mut self, font: &FontData) -> Option<Typeface> {
    let key = (font.data.id(), font.index);
    let manager = &self.manager;
    let found = self.typefaces.entry(key).or_insert_with(|| {
      let typeface = manager.new_from_data(Data::new_copy(font.data.data()), font.index);
      if typeface.is_none() {
        tracing::warn!(index = font.index, "Skia cannot read a font");
      }
      typeface
    });
    found.clone()
  }
}

/// Glyphs of one font on one visual line.
struct GlyphLine {
  font: Font,
  glyphs: Vec<u16>,
  points: Vec<Point>,
}

/// Runs `draw`; with an `opacity` below 1 its result is blended as one picture.
///
/// # Side Effects
/// Draws on `canvas`; its state is the same afterwards.
pub(crate) fn with_opacity(canvas: &Canvas, opacity: f32, draw: impl FnOnce()) {
  let is_faded = opacity < 1.0;
  if is_faded {
    canvas.save_layer_alpha_f(None, opacity.max(0.0));
  }
  draw();
  if is_faded {
    canvas.restore();
  }
}

/// Shadow, then outline, then fill: CSS `paint-order: stroke fill`.
fn draw_rows(canvas: &Canvas, rows: &[GlyphLine], look: &TextLook) {
  if let Some(shadow) = look.shadow {
    let sigma: scalar = shadow.blur / 2.0;
    let offset = (shadow.dx, shadow.dy);
    let filter =
      image_filters::drop_shadow_only(offset, (sigma, sigma), shadow.color, None, None, None);
    let mut paint = Paint::default();
    paint.set_image_filter(filter);
    canvas.save_layer(&SaveLayerRec::default().paint(&paint));
    draw_glyphs(canvas, rows, look);
    canvas.restore();
  }
  draw_glyphs(canvas, rows, look);
}

fn draw_glyphs(canvas: &Canvas, rows: &[GlyphLine], look: &TextLook) {
  let mut fill = Paint::default();
  fill.set_anti_alias(true);
  let outline = look.stroke.map(|stroke| {
    let mut paint = fill.clone();
    paint.set_style(PaintStyle::Stroke);
    paint.set_stroke_width(stroke.width);
    paint.set_color(stroke.color);
    paint
  });
  fill.set_color(look.color);
  for paint in outline.iter().chain([&fill]) {
    for row in rows {
      let points = GlyphPositions::Points(&row.points);
      canvas.draw_glyphs_at(&row.glyphs, points, Point::default(), &row.font, paint);
    }
  }
}

/// Appends `text` as HTML shows it: runs of spaces, tabs and line breaks become one space.
/// None is left at the end, and at the start only behind a verse number.
fn push_collapsed(full: &mut String, text: &str) {
  let is_space = |c: char| matches!(c, ' ' | '\t' | '\n' | '\r');
  let mut words = text.split(is_space).filter(|word| !word.is_empty());
  if !full.is_empty() && text.starts_with(is_space) {
    full.push(' ');
  }
  full.push_str(words.next().unwrap_or_default());
  for word in words {
    full.push(' ');
    full.push_str(word);
  }
}
