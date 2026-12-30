//! Measures the running message: drawing time over a slide and over a video, and with the message off.
//! Run: `cargo run -p presenting-app --example ticker_check -- <video>`
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::print_stdout)]

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use presenting_core::messages::SavedMessage;
use presenting_core::stage_host::{StageRenderHost, WallClock};
use presenting_core::types::{BackgroundPriority, OutputState, create_initial_output_state};
use presenting_core::video::VideoOpener;
use presenting_core::video_sync::start_playback;
use presenting_infra::video_reader::FfmpegVideo;
use presenting_stage::renderer::StageRenderer;

/// How long each case is watched; the first part does not count.
const PART: Duration = Duration::from_millis(3000);
const WARM_UP: Duration = Duration::from_millis(1000);

fn main() {
  let video = std::env::args().nth(1).expect("a video file");
  let opener: VideoOpener = Arc::new(|asked| {
    let path = PathBuf::from(&asked.src);
    let video = FfmpegVideo::open(&path, asked.start_sec, asked.width, asked.is_looping)?;
    Ok(Box::new(video))
  });
  let mut slide = create_initial_output_state(BackgroundPriority::Slide, None, None, None, 0.0);
  slide.content.lines = vec!["Amazing grace how sweet the sound".into()];
  let message = SavedMessage {
    text: "Welcome! Coffee and tea are ready in the hall after the service.".into(),
    ..SavedMessage::new("a")
  };
  for width in [436, 1920] {
    for (name, has_video, has_message) in [
      ("message over a slide", false, true),
      ("video alone", true, false),
      ("message over a video", true, true),
    ] {
      let mut stage = StageRenderer::new().with_videos(Arc::clone(&opener));
      let start = Instant::now();
      let now = || i64::try_from(start.elapsed().as_millis()).unwrap();
      let state = OutputState {
        video_playback: Some(has_video.then(|| start_playback(&video, 60.0, now() as f64))),
        message: has_message.then(|| message.to_ticker()),
        ..slide.clone()
      };
      stage.set_state(&state);
      let mut drawing = Vec::new();
      while start.elapsed() < PART {
        stage.set_clock(WallClock {
          epoch_ms: now(),
          ..WallClock::default()
        });
        if stage.needs_frame(now()) {
          let draw = Instant::now();
          stage.render(now(), width);
          if start.elapsed() > WARM_UP {
            drawing.push(draw.elapsed().as_secs_f64() * 1000.0);
          }
        }
        std::thread::sleep(Duration::from_millis(2));
      }
      drawing.sort_unstable_by(f64::total_cmp);
      let seconds = (PART - WARM_UP).as_secs_f64();
      let at = |share: f64| {
        let index = (drawing.len() as f64 * share) as usize;
        drawing.get(index).copied().unwrap_or_default()
      };
      println!(
        "{width} px, {name}: {:.0} pictures a second, drawing {:.1} ms, 95 % below {:.1}",
        drawing.len() as f64 / seconds,
        at(0.5),
        at(0.95),
      );
    }
  }
}
