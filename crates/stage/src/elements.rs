//! presenting_stage::elements -- Places and draws the elements of a slide (React `renderLayoutElement`).
//! Layer: stage  Rank: 2
//! Invariant: an element's box is a share of the safe area; text is centred in its box from top to bottom.

use presenting_core::autofit::{AutoFitInput, compute_auto_fit_font_size};
use presenting_core::types::{
  BackgroundFit, BackgroundKind, LayoutElement, LayoutElementType, SlideContent,
};
use skia_safe::{BlurStyle, Canvas, ClipOp, Color, Color4f, MaskFilter, Paint, Point, RRect, Rect};

use crate::css::{parse_color, parse_shadow};
use crate::media::{PictureStore, draw_picture};
use crate::text::{DEFAULT_SIZE, FontBook, Paragraph, TextLook, with_opacity};
use crate::video::VideoStore;

/// Width of an element's border in stage pixels.
const BORDER: f32 = 2.0;
/// Colour in place of a video that has no still picture.
pub(crate) const VIDEO_COLOR: Color = Color::from_rgb(0x14, 0x12, 0x0F);

/// What drawing needs besides the canvas.
pub struct Tools {
  /// Fonts and text layout.
  pub fonts: FontBook,
  /// Loaded pictures.
  pub pictures: PictureStore,
  /// Videos that play; off for thumbnails.
  pub videos: VideoStore,
}

/// Space between the paragraphs of a slide in stage pixels.
const LINE_GAP: f32 = 12.0;
/// Scripture reference: size, weight and opacity, and the space above it as a share of its own size.
const REFERENCE_SIZE: f64 = 0.5;
const REFERENCE_WEIGHT: f32 = 500.0;
const REFERENCE_OPACITY: f32 = 0.85;
const REFERENCE_MARGIN: f32 = 0.55;

/// The placed text of one element, relative to the element's top left corner.
pub struct TextBlock {
  font_size: f32,
  paragraphs: Vec<(Point, Paragraph)>,
}

impl TextBlock {
  /// Font size after auto-shrink, in stage pixels.
  #[must_use]
  pub fn font_size(&self) -> f32 {
    self.font_size
  }

  /// Font box `[x, y, width, height]` of every visual line, top first.
  #[must_use]
  pub fn line_boxes(&self) -> Vec<[f32; 4]> {
    let boxes = self.paragraphs.iter().flat_map(|(at, paragraph)| {
      let moved = move |[x, y, w, h]: [f32; 4]| [x + at.x, y + at.y, w, h];
      paragraph.line_boxes().into_iter().map(moved)
    });
    boxes.collect()
  }

  fn draw(&self, fonts: &mut FontBook, canvas: &Canvas) {
    for (at, paragraph) in &self.paragraphs {
      fonts.draw(canvas, paragraph, *at);
    }
  }
}

/// A paragraph before layout: verse number and text.
type Line = (Option<u32>, String);

/// The lines a text element shows; `None` for other kinds of element.
fn lines_of(element: &LayoutElement, content: &SlideContent) -> Option<Vec<Line>> {
  let own = element.text.as_deref().unwrap_or_default();
  match element.element_type {
    LayoutElementType::Content => {
      let spans = content.verse_spans.iter().flatten();
      let spans: Vec<Line> = spans
        .map(|span| (span.verse_number, span.text.clone()))
        .collect();
      if spans.is_empty() {
        let lines = content.lines.iter();
        return Some(lines.map(|line| (None, line.clone())).collect());
      }
      Some(spans)
    }
    LayoutElementType::Text => Some(vec![(None, own.to_string())]),
    LayoutElementType::Copyright => {
      let text = content.copyright.as_deref().unwrap_or(own);
      Some(vec![(None, text.to_string())])
    }
    _ => None,
  }
}

/// The slide's reference, when `element` shows the slide's content.
fn reference_of<'a>(element: &LayoutElement, content: &'a SlideContent) -> Option<&'a str> {
  let is_content = element.element_type == LayoutElementType::Content;
  let reference = content.reference.as_deref().filter(|_| is_content);
  reference.filter(|text| !text.is_empty())
}

/// Font size of `element` in a box of `width` x `height` (React `resolveElementFontSize`).
fn font_size(
  fonts: &mut FontBook,
  element: &LayoutElement,
  content: &SlideContent,
  width: f64,
  height: f64,
) -> f64 {
  let style = &element.style;
  let base = style.font_size.unwrap_or(DEFAULT_SIZE);
  let lines = lines_of(element, content).unwrap_or_default();
  let is_content = element.element_type == LayoutElementType::Content;
  let lines: Vec<String> = if is_content {
    let numbered = lines.into_iter().map(|(number, text)| match number {
      Some(number) => format!("{number} {text}"),
      None => text,
    });
    numbered.collect()
  } else {
    let texts = lines.iter().filter(|(_, text)| !text.is_empty());
    let rows = texts.flat_map(|(_, text)| text.split('\n'));
    rows.map(str::to_string).collect()
  };
  if style.auto_shrink != Some(true) || lines.is_empty() {
    return base;
  }
  let extra = reference_of(element, content).map(|_| base * REFERENCE_SIZE * 1.6);
  fonts.with_measurer(style, |measure| {
    compute_auto_fit_font_size(&AutoFitInput {
      lines: &lines,
      box_width_px: width,
      box_height_px: height,
      max_font_size_px: base,
      min_font_size_px: style.min_size.unwrap_or(16.0),
      line_height: style.line_height.unwrap_or(1.25),
      padding_px: style.padding,
      gap_px: is_content.then_some(f64::from(LINE_GAP)),
      extra_height_px: extra,
      measurer: &measure,
    })
  })
}

/// Lays out the text of `element` on a stage of `stage_width` x `stage_height` (the safe area).
///
/// `None` for an element that shows no text.
pub fn place_text(
  fonts: &mut FontBook,
  element: &LayoutElement,
  content: &SlideContent,
  stage_width: f32,
  stage_height: f32,
) -> Option<TextBlock> {
  let lines = lines_of(element, content)?;
  let width = element.w * f64::from(stage_width);
  let height = element.h * f64::from(stage_height);
  let size = font_size(fonts, element, content, width, height);
  let look = TextLook::new(&element.style, size);
  let padding = element.style.padding.unwrap_or(0.0).max(0.0) as f32;
  let inner = (width as f32 - padding * 2.0).max(0.0);
  let pre_wrap = element.element_type == LayoutElementType::Text;

  let mut paragraphs: Vec<(f32, Paragraph)> = lines
    .iter()
    .map(|(number, text)| {
      let paragraph = fonts.paragraph(&look, *number, text, pre_wrap, inner);
      (0.0, paragraph)
    })
    .collect();
  if let Some(reference) = reference_of(element, content) {
    let look = TextLook {
      weight: REFERENCE_WEIGHT,
      ..TextLook::new(&element.style, size * REFERENCE_SIZE)
    };
    let paragraph = fonts.paragraph(&look, None, reference, false, inner);
    let paragraph = paragraph.with_opacity(REFERENCE_OPACITY);
    paragraphs.push((REFERENCE_MARGIN * look.size, paragraph));
  }

  let gaps = paragraphs.len().saturating_sub(1) as f32 * LINE_GAP;
  let heights = paragraphs.iter().map(|(margin, p)| margin + p.height());
  let total: f32 = heights.sum::<f32>() + gaps;
  // CSS `justify-content: center`: a text that is too tall sticks out equally at both ends.
  let mut y = (height as f32 - total) / 2.0;
  let paragraphs = paragraphs.into_iter().map(|(margin, paragraph)| {
    let at = Point::new(padding, y + margin);
    y = at.y + paragraph.height() + LINE_GAP;
    (at, paragraph)
  });
  Some(TextBlock {
    font_size: size as f32,
    paragraphs: paragraphs.collect(),
  })
}

/// The timer element `element` as a text element that says `text`; a timer never shrinks its text.
#[must_use]
pub fn with_timer_text(element: &LayoutElement, text: &str) -> LayoutElement {
  let mut element = element.clone();
  element.element_type = LayoutElementType::Text;
  element.text = Some(text.to_string());
  element.style.auto_shrink = None;
  element
}

/// Draws `element` in the safe area, whose top left corner is the canvas origin. A timer element
/// comes through `with_timer_text`; as it is, it draws nothing.
///
/// # Side Effects
/// Draws on `canvas`; its state is the same afterwards. Asks for pictures it does not have.
pub fn draw_element(
  tools: &mut Tools,
  canvas: &Canvas,
  element: &LayoutElement,
  content: &SlideContent,
  stage_width: f32,
  stage_height: f32,
) {
  let left = element.x as f32 * stage_width;
  let top = element.y as f32 * stage_height;
  let area = Rect::from_wh(
    element.w as f32 * stage_width,
    element.h as f32 * stage_height,
  );
  canvas.save();
  canvas.translate((left, top));
  if let Some(degrees) = element.rotation.filter(|degrees| *degrees != 0.0) {
    canvas.rotate(degrees as f32, Some(area.center()));
  }
  let opacity = element.opacity.unwrap_or(1.0) as f32;
  with_opacity(canvas, opacity, || match element.element_type {
    LayoutElementType::Shape => draw_box(canvas, element, area, |_| {}),
    LayoutElementType::Image | LayoutElementType::Media => {
      if let Some((src, kind)) = picture_of(element) {
        draw_box(canvas, element, area, |inner| {
          draw_source(tools, canvas, src, kind, inner, BackgroundFit::Cover);
        });
      }
    }
    _ => {
      let block = place_text(
        &mut tools.fonts,
        element,
        content,
        stage_width,
        stage_height,
      );
      if let Some(block) = block {
        block.draw(&mut tools.fonts, canvas);
      }
    }
  });
  canvas.restore();
}

/// Address and kind of the picture that `element` shows; `None` for other elements.
#[must_use]
pub fn picture_of(element: &LayoutElement) -> Option<(&str, BackgroundKind)> {
  let kind = match element.element_type {
    LayoutElementType::Image => BackgroundKind::Image,
    LayoutElementType::Media => BackgroundKind::Video,
    _ => return None,
  };
  let src = element.src.as_deref().filter(|src| !src.is_empty())?;
  Some((src, kind))
}

/// Draws the picture `src` in `area`, or a video's dark stand-in when it cannot be read.
///
/// # Side Effects
/// Draws on `canvas`; asks for the picture when it is not there yet.
pub fn draw_source(
  tools: &mut Tools,
  canvas: &Canvas,
  src: &str,
  kind: BackgroundKind,
  area: Rect,
  fit: BackgroundFit,
) {
  let (image, is_broken) = if kind == BackgroundKind::Video && tools.videos.is_on() {
    (tools.videos.get(src), tools.videos.is_broken(src))
  } else {
    tools.pictures.request(src, kind);
    (tools.pictures.get(src), tools.pictures.is_broken(src))
  };
  if let Some(image) = image {
    draw_picture(canvas, &image, area, fit);
  } else if kind == BackgroundKind::Video && is_broken {
    canvas.draw_rect(area, &Paint::new(Color4f::from(VIDEO_COLOR), None));
  }
}

/// CSS box of `element`: shadow around it, fill (shapes only), `inside`, then a 2 px border.
fn draw_box(canvas: &Canvas, element: &LayoutElement, area: Rect, inside: impl FnOnce(Rect)) {
  let css = |text: &Option<String>| text.clone().unwrap_or_default();
  let radius = element.radius.unwrap_or(0.0).max(0.0) as f32;
  let outline = RRect::new_rect_xy(area, radius, radius);
  if let Some(shadow) = parse_shadow(&css(&element.shadow)) {
    canvas.save();
    canvas.clip_rrect(outline, ClipOp::Difference, true);
    let mut paint = Paint::new(Color4f::from(shadow.color), None);
    paint.set_anti_alias(true);
    paint.set_mask_filter(MaskFilter::blur(BlurStyle::Normal, shadow.blur / 2.0, None));
    canvas.draw_rrect(outline.with_offset((shadow.dx, shadow.dy)), &paint);
    canvas.restore();
  }
  let is_shape = element.element_type == LayoutElementType::Shape;
  if let Some(fill) = parse_color(&css(&element.fill)).filter(|_| is_shape) {
    let mut paint = Paint::new(Color4f::from(fill), None);
    paint.set_anti_alias(true);
    canvas.draw_rrect(outline, &paint);
  }
  let border = parse_color(&css(&element.stroke));
  let inset = if border.is_some() { BORDER } else { 0.0 };
  let inner_area = area.with_inset((inset, inset));
  let inner_radius = (radius - inset).max(0.0);
  canvas.save();
  let clip = RRect::new_rect_xy(inner_area, inner_radius, inner_radius);
  canvas.clip_rrect(clip, None, true);
  inside(inner_area);
  canvas.restore();
  if let Some(color) = border {
    let mut paint = Paint::new(Color4f::from(color), None);
    paint.set_anti_alias(true);
    canvas.draw_drrect(outline, clip, &paint);
  }
}
