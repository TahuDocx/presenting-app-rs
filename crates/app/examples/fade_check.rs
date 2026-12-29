//! Measures the fades of a service video: from a slide with a moving background, to another video, and back.
//! Run: `cargo run -p presenting-app --example fade_check -- <video> <other video>`
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::print_stdout)]

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use presenting_core::stage_host::{StageRenderHost, WallClock};
use presenting_core::types::{
  BackgroundKind, BackgroundPriority, BackgroundSpec, OutputState, create_initial_output_state,
};
use presenting_core::video::VideoOpener;
use presenting_core::video_sync::start_playback;
use presenting_infra::video_reader::FfmpegVideo;
use presenting_stage::renderer::StageRenderer;

/// How long each part is watched, and how much of it counts as the fade: the wait for the first picture
/// (at most 500 ms) and 300 ms.
const PART: Duration = Duration::from_millis(2500);
const FADE: Duration = Duration::from_millis(800);

fn main() {
  let mut args = std::env::args().skip(1);
  let [first, second] = [(); 2].map(|()| args.next().expect("two video files"));
  let opener: VideoOpener = Arc::new(|asked| {
    let path = PathBuf::from(&asked.src);
    let video = FfmpegVideo::open(&path, asked.start_sec, asked.width, asked.is_looping)?;
    Ok(Box::new(video))
  });
  let mut slide = create_initial_output_state(BackgroundPriority::Slide, None, None, None, 0.0);
  slide.content.lines = vec!["Amazing grace how sweet the sound".into()];
  slide.background = Some(BackgroundSpec {
    kind: BackgroundKind::Video,
    src: first.clone(),
    fit: None,
    muted: None,
    loop_playback: Some(true),
  });
  for width in [436, 1920] {
    let mut stage = StageRenderer::new().with_videos(Arc::clone(&opener));
    let start = Instant::now();
    let now = || i64::try_from(start.elapsed().as_millis()).unwrap();
    let with = |src: &str| OutputState {
      video_playback: Some(Some(start_playback(src, 1.0, now() as f64))),
      ..slide.clone()
    };
    for part in [
      "slide",
      "slide to video",
      "video to video",
      "video to slide",
    ] {
      let state = match part {
        "slide to video" => with(&first),
        "video to video" => with(&second),
        _ => slide.clone(),
      };
      stage.set_state(&state);
      let begin = Instant::now();
      let (mut shown, mut drawing) = (Vec::new(), Vec::new());
      while begin.elapsed() < PART {
        stage.set_clock(WallClock {
          epoch_ms: now(),
          ..WallClock::default()
        });
        if stage.needs_frame(now()) {
          let draw = Instant::now();
          stage.render(now(), width);
          if begin.elapsed() < FADE {
            shown.push(begin.elapsed());
            drawing.push(draw.elapsed());
          }
        }
        std::thread::sleep(Duration::from_millis(4));
      }
      drawing.sort_unstable();
      let gaps = shown.windows(2).map(|pair| pair[1] - pair[0]);
      println!(
        "{width} px, {part}: {} pictures in {} ms, longest gap {} ms, drawing {:.1} ms (longest {:.1})",
        shown.len(),
        FADE.as_millis(),
        gaps.max().unwrap_or_default().as_millis(),
        drawing[drawing.len() / 2].as_secs_f64() * 1000.0,
        drawing[drawing.len() - 1].as_secs_f64() * 1000.0,
      );
    }
  }
}
