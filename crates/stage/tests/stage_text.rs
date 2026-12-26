//! Text of the content layer: sizes, line breaks and positions equal React's `OutputView` in Chromium.
//! `fixtures/text_scenes.json` is written by `tools/node/stage/text-main.cjs` (branch `wire`).
#![allow(clippy::unwrap_used, clippy::expect_used)]

use presenting_core::stage_host::{StageFrame, StageRenderHost};
use presenting_core::types::{LayoutElementType, OutputState, ShowState};
use presenting_stage::elements::place_text;
use presenting_stage::layers::{foreground_elements, safe_area};
use presenting_stage::renderer::StageRenderer;
use presenting_stage::text::FontBook;
use serde_json::Value;

/// Stage pixels a text may be off from Chromium.
const TOLERANCE: f64 = 1.5;

fn scenes() -> Vec<Value> {
  serde_json::from_str(include_str!("fixtures/text_scenes.json")).unwrap()
}

fn state(name: &str) -> OutputState {
  let scenes = scenes();
  let scene = scenes.iter().find(|scene| scene["name"] == name);
  serde_json::from_value(scene.expect(name)["state"].clone()).unwrap()
}

/// Rows of the frame between `from` and `to` that hold a visible pixel.
fn inked_rows(frame: &StageFrame, from: u32, to: u32) -> usize {
  let row_bytes = frame.width as usize * 4;
  let rows = frame.rgba.chunks_exact(row_bytes);
  let rows = rows.skip(from as usize).take((to - from) as usize);
  rows
    .filter(|row| row.chunks_exact(4).any(|px| px[3] > 0 && px[0] > 128))
    .count()
}

#[test]
fn stage_text_boxes_equal_react() {
  let mut fonts = FontBook::new();
  let mut checked = 0;
  for scene in scenes() {
    let name = scene["name"].as_str().unwrap();
    let state: OutputState = serde_json::from_value(scene["state"].clone()).unwrap();
    let (left, top, width, height) = safe_area(&state);
    for expected in scene["texts"].as_array().unwrap() {
      let elements = foreground_elements(&state);
      let id = expected["id"].as_str().unwrap();
      let element = elements.into_iter().find(|el| el.id == id).unwrap();
      let block = place_text(&mut fonts, element, &state.content, width, height).unwrap();
      let size = expected["size"].as_f64().unwrap();
      assert_eq!(f64::from(block.font_size()), size, "{name} {id} font size");
      let boxes = block.line_boxes();
      let want = expected["lines"].as_array().unwrap();
      assert_eq!(
        boxes.len(),
        want.len(),
        "{name} {id} visual lines: {boxes:?}"
      );
      let origin = [
        f64::from(left) + element.x * f64::from(width),
        f64::from(top) + element.y * f64::from(height),
        0.0,
        0.0,
      ];
      for (line, (got, want)) in boxes.iter().zip(want).enumerate() {
        for side in 0..4 {
          let got = f64::from(got[side]) + origin[side];
          let want = want[side].as_f64().unwrap();
          let off = (got - want).abs();
          assert!(
            off <= TOLERANCE,
            "{name} {id} line {line} side {side}: {got} is not {want}"
          );
          checked += 1;
        }
      }
    }
  }
  assert!(checked >= 100, "{checked} values compared");
}

#[test]
fn stage_text_draws_the_reference_below_the_verse() {
  let mut renderer = StageRenderer::new();
  renderer.set_state(&state("verse"));
  let with = renderer.render(0, 1920);
  assert_eq!((with.width, with.height), (1920, 1080));
  // Chromium: the last verse line ends at y 612, the reference is at 642 to 675.
  assert!(inked_rows(&with, 410, 612) > 60);
  assert!(inked_rows(&with, 645, 675) > 10);
  assert_eq!(inked_rows(&with, 0, 400) + inked_rows(&with, 680, 1080), 0);

  let mut plain = state("verse");
  plain.content.reference = None;
  renderer.set_state(&plain);
  // Without the reference the verse moves down to the middle, and nothing is below it.
  assert_eq!(inked_rows(&renderer.render(0, 1920), 650, 1080), 0);
}

#[test]
fn stage_text_follows_the_layer_flags_and_the_width() {
  let mut renderer = StageRenderer::new();
  assert!(!renderer.needs_frame(0));
  let mut song = state("song");
  renderer.set_state(&song);
  assert!(renderer.needs_frame(0));
  let small = renderer.render(0, 436);
  assert_eq!((small.width, small.height), (436, 245));
  assert!(inked_rows(&small, 100, 145) > 10);
  assert!(!renderer.needs_frame(0), "nothing changed since the frame");
  renderer.set_state(&song);
  assert!(!renderer.needs_frame(0), "the same state again");

  song.show_state = ShowState::Clear;
  renderer.set_state(&song);
  assert!(renderer.needs_frame(0));
  let cleared = renderer.render(0, 436);
  assert_eq!(cleared, StageFrame::black(436), "no text");
}

/// Mean difference per inked pixel between the frame at `1920 / shrink` px and the big one averaged down.
fn scaling_error(name: &str, shrink: usize) -> f64 {
  let mut renderer = StageRenderer::new();
  renderer.set_state(&state(name));
  let big = renderer.render(0, 1920);
  let width = 1920 / shrink;
  let small = renderer.render(0, width as u32);
  let (mut off, mut ink) = (0.0, 0.0);
  for (at, px) in small.rgba.chunks_exact(4).enumerate() {
    let (left, top) = (at % width * shrink, at / width * shrink);
    let block = (0..shrink * shrink).map(|i| {
      let pixel = (top + i / shrink) * 1920 + left + i % shrink;
      f64::from(big.rgba[pixel * 4])
    });
    let mean = block.sum::<f64>() / (shrink * shrink) as f64;
    off += (mean - f64::from(px[0])).abs();
    ink += mean;
  }
  off / ink
}

#[test]
fn stage_text_small_frames_are_the_big_one_scaled_down() {
  for name in ["verse", "song"] {
    let error = scaling_error(name, 5);
    // Thin strokes always differ a little: 0.34 for the verse. Glyphs snapped to pixels gave 0.45.
    assert!(error < 0.4, "{name}: {error:.3}");
  }
}

#[test]
fn stage_text_shadow_and_stroke_are_drawn() {
  let mut renderer = StageRenderer::new();
  // On a light green slide, so that dark pixels can only come from the shadow or the outline.
  let mut shown = state("song");
  let mut light = shown.template.elements[0].clone();
  light.id = "light".to_string();
  light.element_type = LayoutElementType::Shape;
  light.is_background = Some(true);
  light.fill = Some("#80FF80".to_string());
  (light.x, light.y, light.w, light.h) = (0.0, 0.0, 1.0, 1.0);
  shown.template.elements.push(light);
  let dark = |frame: &StageFrame| {
    let pixels = frame.rgba.chunks_exact(4);
    pixels.filter(|px| px[1] < 200).count()
  };
  renderer.set_state(&shown);
  assert!(dark(&renderer.render(0, 1920)) > 5000, "the soft shadow");
  shown.template.elements[0].style.shadow = None;
  renderer.set_state(&shown);
  assert_eq!(dark(&renderer.render(0, 1920)), 0);
  shown.template.elements[0].style.stroke = Some("4px #000000".to_string());
  renderer.set_state(&shown);
  assert!(dark(&renderer.render(0, 1920)) > 5000, "the outline");
}

#[test]
fn stage_text_survives_odd_input() {
  let mut renderer = StageRenderer::new();
  let mut odd = state("title");
  odd.content.lines = vec![
    String::new(),
    " ".to_string(),
    "\u{1F64F} 主耶稣 نعمة".to_string(),
  ];
  for element in &mut odd.template.elements {
    element.style.color = Some("nope".to_string());
    element.style.font_family = Some("No Such Font".to_string());
    element.rotation = Some(30.0);
    element.opacity = Some(0.5);
    element.w = 0.0;
  }
  renderer.set_state(&odd);
  let frame = renderer.render(0, 0);
  assert_eq!(frame.rgba.len(), (frame.width * frame.height * 4) as usize);
  odd.template.elements[1].w = 0.8;
  renderer.set_state(&odd);
  assert_ne!(renderer.render(0, 1920), StageFrame::black(1920));
}
