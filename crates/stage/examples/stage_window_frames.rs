//! Draws every scene of `stage_scenes.json` as the Stage window shows it, to compare with React's pictures.
//! Run: `cargo run -p presenting-stage --example stage_window_frames -- <folder>`; prints the time per picture.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::print_stdout)]

use std::path::PathBuf;
use std::time::Instant;

use presenting_core::stage_host::{STAGE_WIDTH, StageRenderHost, WallClock};
use presenting_core::types::OutputState;
use presenting_stage::stage_display::StageDisplay;
use serde_json::Value;
use skia_safe::{AlphaType, ColorType, Data, EncodedImageFormat, ImageInfo, images};

fn main() {
  let folder = PathBuf::from(std::env::args().nth(1).expect("a folder"));
  let start = Instant::now();
  let mut stage = StageDisplay::new();
  println!("fonts: {:.1} ms", start.elapsed().as_secs_f64() * 1000.0);
  let text = include_str!("../tests/fixtures/stage_scenes.json");
  let scenes: Vec<Value> = serde_json::from_str(text).unwrap();
  for scene in &scenes {
    let name = scene["name"].as_str().unwrap();
    let state: OutputState = serde_json::from_value(scene["state"].clone()).unwrap();
    stage.set_clock(WallClock {
      epoch_ms: scene["now"].as_i64().unwrap(),
      utc_offset_minutes: scene["utcOffset"].as_i64().unwrap() as i32,
      ..WallClock::default()
    });
    stage.set_state(&state);
    let first = Instant::now();
    stage.render(0, STAGE_WIDTH);
    let first = first.elapsed().as_secs_f64() * 1000.0;
    let again = Instant::now();
    let frame = stage.render(0, STAGE_WIDTH);
    let again = again.elapsed().as_secs_f64() * 1000.0;
    println!("{name}: first {first:.1} ms, again {again:.1} ms");
    let size = (frame.width as i32, frame.height as i32);
    let info = ImageInfo::new(size, ColorType::RGBA8888, AlphaType::Premul, None);
    let data = Data::new_copy(&frame.rgba);
    let image = images::raster_from_data(&info, data, frame.width as usize * 4).unwrap();
    let png = image.encode(None, EncodedImageFormat::PNG, None).unwrap();
    std::fs::write(folder.join(format!("{name}.png")), png.as_bytes()).unwrap();
  }
}
