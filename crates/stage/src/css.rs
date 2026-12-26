//! presenting_stage::css -- Reads the CSS colours, shadows and strokes that templates store as text.
//! Layer: stage  Rank: 2
//! Invariant: anything outside the listed forms gives `None`; nothing here panics on user text.

use skia_safe::Color;

/// A `text-shadow` or `box-shadow`: `<x>px <y>px <blur>px <colour>`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shadow {
  /// Offset to the right in stage pixels.
  pub dx: f32,
  /// Offset down in stage pixels.
  pub dy: f32,
  /// CSS blur radius in stage pixels, never negative (a Skia blur sigma is half of it).
  pub blur: f32,
  /// Shadow colour.
  pub color: Color,
}

/// A `-webkit-text-stroke`: `<width>px <colour>`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stroke {
  /// Line width in stage pixels, never negative; half of it lies outside the glyph.
  pub width: f32,
  /// Line colour.
  pub color: Color,
}

/// Reads `#RGB`, `#RGBA`, `#RRGGBB`, `#RRGGBBAA`, `rgb(r, g, b)` or `rgba(r, g, b, a)`.
///
/// Channels are clamped to 0..255; alpha is 0..1 or a percentage. Colour names give `None`.
#[must_use]
pub fn parse_color(text: &str) -> Option<Color> {
  let text = text.trim().to_ascii_lowercase();
  if let Some(hex) = text.strip_prefix('#') {
    return parse_hex(hex);
  }
  let args = text
    .strip_prefix("rgba(")
    .or_else(|| text.strip_prefix("rgb("))?
    .strip_suffix(')')?;
  let parts: Vec<&str> = args.split(',').map(str::trim).collect();
  let (channels, alpha) = match parts.as_slice() {
    [r, g, b] => ([r, g, b], 1.0),
    [r, g, b, a] => ([r, g, b], parse_alpha(a)?),
    _ => return None,
  };
  let [r, g, b] = channels.map(|part| parse_number(part).map(to_byte));
  Some(Color::from_argb(to_byte(alpha * 255.0), r?, g?, b?))
}

/// Reads `<x>px <y>px <blur>px <colour>`; a bare `0` counts as `0px`.
#[must_use]
pub fn parse_shadow(text: &str) -> Option<Shadow> {
  let (dx, rest) = split_length(text)?;
  let (dy, rest) = split_length(rest)?;
  let (blur, rest) = split_length(rest)?;
  (blur >= 0.0).then_some(())?;
  Some(Shadow {
    dx,
    dy,
    blur,
    color: parse_color(rest)?,
  })
}

/// Reads `<width>px <colour>`; a bare `0` counts as `0px`.
#[must_use]
pub fn parse_stroke(text: &str) -> Option<Stroke> {
  let (width, rest) = split_length(text)?;
  (width >= 0.0).then_some(())?;
  Some(Stroke {
    width,
    color: parse_color(rest)?,
  })
}

/// Reads the digits after `#`; three- and four-digit forms repeat every digit.
fn parse_hex(hex: &str) -> Option<Color> {
  let digits: Vec<u8> = hex
    .chars()
    .map(|c| c.to_digit(16).map(|digit| digit as u8))
    .collect::<Option<_>>()?;
  let bytes: Vec<u8> = match digits.len() {
    3 | 4 => digits.iter().map(|digit| digit * 17).collect(),
    6 | 8 => digits
      .chunks_exact(2)
      .map(|pair| pair[0] * 16 + pair[1])
      .collect(),
    _ => return None,
  };
  let alpha = bytes.get(3).copied().unwrap_or(255);
  Some(Color::from_argb(alpha, bytes[0], bytes[1], bytes[2]))
}

/// Reads an alpha value, `0.5` or `50%`, clamped to 0..1.
fn parse_alpha(text: &str) -> Option<f32> {
  let alpha = match text.strip_suffix('%') {
    Some(percent) => parse_number(percent)? / 100.0,
    None => parse_number(text)?,
  };
  Some(alpha.clamp(0.0, 1.0))
}

/// Reads a finite number (`f32::from_str` alone also takes `inf` and `nan`).
fn parse_number(text: &str) -> Option<f32> {
  text.parse::<f32>().ok().filter(|value| value.is_finite())
}

/// Rounds a channel to a byte, clamped to 0..255.
fn to_byte(value: f32) -> u8 {
  value.round().clamp(0.0, 255.0) as u8
}

/// Splits the first word off `text` and reads it as a pixel length.
fn split_length(text: &str) -> Option<(f32, &str)> {
  let (word, rest) = text.trim_start().split_once(char::is_whitespace)?;
  let length = match word.to_ascii_lowercase().strip_suffix("px") {
    Some(number) => parse_number(number)?,
    None => parse_number(word).filter(|value| *value == 0.0)?,
  };
  Some((length, rest))
}
