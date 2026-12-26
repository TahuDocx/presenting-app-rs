//! Writes the frames of `tests/fixtures/text_scenes.json` as raw RGBA files, to compare with React's pictures.
//! Run: `cargo run -p presenting-stage --example scene_frames -- <folder>`, then read each `<scene>.rgba`
//! as 1920x1080 RGBA, for example with `ffmpeg -f rawvideo -pix_fmt rgba -s 1920x1080 -i song.rgba song.png`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::print_stdout)]

use std::path::Path;
use std::time::Instant;

use presenting_core::stage_host::{STAGE_WIDTH, StageRenderHost};
use presenting_core::types::OutputState;
use presenting_stage::renderer::StageRenderer;
use serde_json::Value;

fn main() {
  let folder = std::env::args().nth(1).expect("a folder for the frames");
  let text = include_str!("../tests/fixtures/text_scenes.json");
  let scenes: Vec<Value> = serde_json::from_str(text).unwrap();
  let start = Instant::now();
  let mut renderer = StageRenderer::new();
  println!("fonts: {:.1} ms", start.elapsed().as_secs_f64() * 1000.0);
  for scene in &scenes {
    let name = scene["name"].as_str().unwrap();
    let state: OutputState = serde_json::from_value(scene["state"].clone()).unwrap();
    renderer.set_state(&state);
    let first = Instant::now();
    let mut frame = renderer.render(0, STAGE_WIDTH);
    let first = first.elapsed().as_secs_f64() * 1000.0;
    let again = Instant::now();
    renderer.render(0, 436);
    let small = again.elapsed().as_secs_f64() * 1000.0;
    println!("{name}: 1920 px {first:.1} ms, 436 px {small:.1} ms");
    // Text over black, as on the stage: premultiplied colours stay, only alpha becomes opaque.
    frame.rgba.chunks_exact_mut(4).for_each(|px| px[3] = 255);
    std::fs::write(Path::new(&folder).join(format!("{name}.rgba")), &frame.rgba).unwrap();
  }
}
