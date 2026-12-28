//! Writes the frames of the scenes in `tests/fixtures` as raw RGBA files, to compare with React's pictures.
//! Run: `cargo run -p presenting-stage --example scene_frames -- <folder>`, then read each `<scene>.rgba`
//! as 1920x1080 RGBA, for example with `ffmpeg -f rawvideo -pix_fmt rgba -s 1920x1080 -i song.rgba song.png`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::print_stdout)]

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use presenting_core::stage_host::{STAGE_WIDTH, StageRenderHost, WallClock};
use presenting_core::types::OutputState;
use presenting_stage::renderer::StageRenderer;
use serde_json::Value;
use skia_safe::{Color, EncodedImageFormat, surfaces};

/// The picture of the scenes: red, 300 x 240.
fn picture() -> Vec<u8> {
  let mut surface = surfaces::raster_n32_premul((300, 240)).unwrap();
  surface.canvas().clear(Color::RED);
  let image = surface.image_snapshot();
  let data = image.encode(None, EncodedImageFormat::PNG, None).unwrap();
  data.as_bytes().to_vec()
}

fn main() {
  let folder = std::env::args().nth(1).expect("a folder for the frames");
  let start = Instant::now();
  let mut renderer = StageRenderer::with_loader(Arc::new(|_, _| Some(picture())));
  println!("fonts: {:.1} ms", start.elapsed().as_secs_f64() * 1000.0);
  for text in [
    include_str!("../tests/fixtures/text_scenes.json"),
    include_str!("../tests/fixtures/overlay_scenes.json"),
  ] {
    let scenes: Vec<Value> = serde_json::from_str(text).unwrap();
    for scene in &scenes {
      let name = scene["name"].as_str().unwrap();
      let state: OutputState = serde_json::from_value(scene["state"].clone()).unwrap();
      renderer.set_clock(WallClock {
        epoch_ms: scene["now"].as_i64().unwrap_or(0),
        utc_offset_minutes: scene["utcOffset"].as_i64().unwrap_or(0) as i32,
        ..WallClock::default()
      });
      renderer.set_state(&state);
      while renderer.is_loading() {
        std::thread::sleep(Duration::from_millis(2));
      }
      let first = Instant::now();
      let frame = renderer.render(0, STAGE_WIDTH);
      let first = first.elapsed().as_secs_f64() * 1000.0;
      let again = Instant::now();
      renderer.render(0, 436);
      let small = again.elapsed().as_secs_f64() * 1000.0;
      println!("{name}: 1920 px {first:.1} ms, 436 px {small:.1} ms");
      std::fs::write(Path::new(&folder).join(format!("{name}.rgba")), &frame.rgba).unwrap();
    }
  }
}
