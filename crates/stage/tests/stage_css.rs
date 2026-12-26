//! CSS text values of templates; expected values printed by Chromium (`tools/node/stage/probe-page.tsx`).
#![allow(clippy::unwrap_used, clippy::expect_used)]

use presenting_stage::css::{Shadow, Stroke, parse_color, parse_shadow, parse_stroke};
use skia_safe::Color;

#[test]
fn stage_css_reads_colours() {
  for (text, r, g, b, a) in [
    ("#fff", 255, 255, 255, 255),
    ("#F2BB2D", 242, 187, 45, 255),
    ("#0008", 0, 0, 0, 136),
    ("#11223344", 17, 34, 51, 68),
    (" #abc ", 170, 187, 204, 255),
    ("rgb(1, 2, 3)", 1, 2, 3, 255),
    ("rgba(13, 11, 8, 0.78)", 13, 11, 8, 199),
    ("rgba(0,0,0,.5)", 0, 0, 0, 128),
    ("RGBA(255, 0, 0, 50%)", 255, 0, 0, 128),
    ("rgb(300, -5, 1.6)", 255, 0, 2, 255),
    ("rgba(1, 2, 3, 7)", 1, 2, 3, 255),
  ] {
    assert_eq!(
      parse_color(text),
      Some(Color::from_argb(a, r, g, b)),
      "{text}"
    );
  }
}

#[test]
fn stage_css_rejects_other_colours() {
  for text in [
    "",
    "#",
    "#12",
    "#12345",
    "#ggg",
    "#ééé",
    "rgb(1, 2)",
    "rgb(1, 2, 3, 4, 5)",
    "rgba (1, 2, 3, 1)",
    "rgb(1, 2, x)",
    "rgb(nan, 2, 3)",
    "red",
  ] {
    assert_eq!(parse_color(text), None, "{text}");
  }
}

#[test]
fn stage_css_reads_shadows() {
  let shadow = |dx, dy, blur, color| {
    Some(Shadow {
      dx,
      dy,
      blur,
      color,
    })
  };
  assert_eq!(
    parse_shadow("0 4px 20px rgba(0, 0, 0, 0.75)"),
    shadow(0.0, 4.0, 20.0, Color::from_argb(191, 0, 0, 0))
  );
  assert_eq!(
    parse_shadow("0 2px 10px rgba(0, 0, 0, 0.65)"),
    shadow(0.0, 2.0, 10.0, Color::from_argb(166, 0, 0, 0))
  );
  assert_eq!(
    parse_shadow("  -3px  1.5PX 0 #ff0000"),
    shadow(-3.0, 1.5, 0.0, Color::RED)
  );
  for text in [
    "",
    "none",
    "0 4px 20px",
    "4 4px 2px #000",
    "0 4px -1px #000",
    "0 4px 20px 2px #000",
    "0 4px 20px nope",
    "0 4px infpx #000",
  ] {
    assert_eq!(parse_shadow(text), None, "{text}");
  }
}

#[test]
fn stage_css_reads_strokes() {
  let stroke = |width, color| Some(Stroke { width, color });
  assert_eq!(parse_stroke("2px #000000"), stroke(2.0, Color::BLACK));
  assert_eq!(
    parse_stroke("1.5px rgba(255, 0, 0, 0.5)"),
    stroke(1.5, Color::from_argb(128, 255, 0, 0))
  );
  assert_eq!(parse_stroke("0 #fff"), stroke(0.0, Color::WHITE));
  for text in ["", "2px", "2 #000", "-1px #000", "2px #000 #fff"] {
    assert_eq!(parse_stroke(text), None, "{text}");
  }
}
