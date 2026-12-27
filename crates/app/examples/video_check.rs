//! Measures a moving background under lyrics, as the live preview and the Output window draw it.
//! Run: `cargo run -p presenting-app --example video_check -- <video> [seconds]`
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::print_stdout)]

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use presenting_core::stage_host::StageRenderHost;
use presenting_core::types::{
  BackgroundKind, BackgroundPriority, BackgroundSpec, create_initial_output_state,
};
use presenting_core::video::VideoOpener;
use presenting_infra::video_reader::FfmpegVideo;
use presenting_stage::renderer::StageRenderer;

fn main() {
  let mut args = std::env::args().skip(1);
  let path = args.next().expect("a video file");
  let seconds: u64 = args.next().map_or(8, |text| text.parse().unwrap());
  let opener: VideoOpener = Arc::new(|asked| {
    let path = PathBuf::from(&asked.src);
    let video = FfmpegVideo::open(&path, asked.start_sec, asked.width, asked.is_looping)?;
    Ok(Box::new(video))
  });
  let mut state = create_initial_output_state(BackgroundPriority::Slide, None, None, None, 0.0);
  state.content.lines = vec![
    "Amazing grace how sweet the sound".into(),
    "That saved a wretch like me".into(),
  ];
  state.background = Some(BackgroundSpec {
    kind: BackgroundKind::Video,
    src: path,
    fit: None,
    muted: None,
    loop_playback: Some(true),
  });
  for width in [436, 1920] {
    let mut stage = StageRenderer::new().with_videos(Arc::clone(&opener));
    let start = Instant::now();
    let now = || i64::try_from(start.elapsed().as_millis()).unwrap();
    stage.set_state(&state);
    let mut shown: Vec<Duration> = Vec::new();
    let mut drawing: Vec<Duration> = Vec::new();
    let mut darkest = u32::MAX;
    while start.elapsed() < Duration::from_secs(seconds) {
      if stage.needs_frame(now()) {
        let begin = Instant::now();
        let frame = stage.render(now(), width);
        // The top quarter: the lyrics below it are bright, whatever is behind them.
        let top = &frame.rgba[..frame.rgba.len() / 4];
        let light: u32 = top
          .chunks_exact(4)
          .step_by(97)
          .map(|px| u32::from(px[0]) + u32::from(px[1]) + u32::from(px[2]))
          .sum();
        // The first draws have no picture yet.
        if light > 0 || !shown.is_empty() {
          shown.push(start.elapsed());
          drawing.push(begin.elapsed());
          darkest = darkest.min(light);
        }
      }
      std::thread::sleep(Duration::from_millis(4));
    }
    let gap = shown
      .windows(2)
      .map(|pair| pair[1] - pair[0])
      .max()
      .unwrap();
    drawing.sort_unstable();
    let rate = (shown.len() - 1) as f64 / (shown[shown.len() - 1] - shown[0]).as_secs_f64();
    println!(
      "{width} px: first picture {:.0} ms, {rate:.1} pictures per second, longest gap {:.0} ms, drawing {:.1} ms (95 %: {:.1}), {}",
      shown[0].as_secs_f64() * 1000.0,
      gap.as_secs_f64() * 1000.0,
      drawing[drawing.len() / 2].as_secs_f64() * 1000.0,
      drawing[drawing.len() * 95 / 100].as_secs_f64() * 1000.0,
      if darkest > 0 {
        "no black picture"
      } else {
        "BLACK PICTURES"
      }
    );
  }
}
