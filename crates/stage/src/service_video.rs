//! presenting_stage::service_video -- The picture of the live service video (React `OutputVideoLayer`).
//! Layer: stage  Rank: 2 (depends on video)
//! Invariant: it follows the published clock; the sound of the Control machine makes that clock.

use presenting_core::types::{VideoPlaybackState, VideoPlaybackStatus};
use presenting_core::video::{VideoOpener, VideoRequest};
use presenting_core::video_sync::{DRIFT_THRESHOLD_MS, extrapolate_position_sec};
use skia_safe::Image;

use crate::video::{Playback, reading_width, to_image};

/// The video that is live, if any.
#[derive(Default)]
pub struct ServiceVideo {
  opener: Option<VideoOpener>,
  /// Width the pictures are read at; 0 until a frame was drawn.
  width: u32,
  live: Option<Live>,
}

/// One video with its readers.
struct Live {
  current: Playback,
  /// Takes over when its time has come: the next round of a loop, or a wider or punctual picture.
  next: Option<Playback>,
  image: Option<Image>,
  seek_rev: u64,
  /// The picture must go to another place than the next one of `current`.
  is_jump: bool,
  is_moving: bool,
}

/// The picture may be this far from the clock after a jump (React: `DRIFT_THRESHOLD_MS`).
const NEAR_SEC: f64 = DRIFT_THRESHOLD_MS / 1000.0;
/// A smaller step back of the clock is a correction: the picture waits for it.
const BACK_SEC: f64 = 0.5;
/// A picture this late does not catch up by itself.
const LATE_SEC: f64 = 1.0;
/// Another reader starts this far ahead of the clock, so it is ready in time.
const LEAD_SEC: f64 = 0.5;
/// The reader of the next round of a loop starts this long before the end.
const ROUND_LEAD_SEC: f64 = 1.0;
/// Readers start at least this long before the end: at the end itself there is no picture.
const LAST_START_SEC: f64 = 0.5;

/// Where to start a reader for the picture at `target_sec`.
fn start_for(target_sec: f64, duration_sec: f64) -> f64 {
  if duration_sec > 0.0 {
    target_sec.min(duration_sec - LAST_START_SEC).max(0.0)
  } else {
    target_sec
  }
}

impl Live {
  /// Goes to another place when the clock jumped; the reader that waits may be the right one already.
  fn jump(&mut self, state: &VideoPlaybackState, target_sec: f64, open: &dyn Fn(f64) -> Playback) {
    if self.seek_rev != state.seek_rev {
      self.seek_rev = state.seek_rev;
      self.is_jump = true;
    }
    if let Some(shown_sec) = self.current.shown_sec() {
      let round = state.loop_playback && state.duration_sec > 0.0;
      let back = if round {
        BACK_SEC.min(state.duration_sec / 2.0)
      } else {
        BACK_SEC
      };
      self.is_jump |= target_sec < shown_sec - back;
      self.is_jump &= (target_sec - shown_sec).abs() > NEAR_SEC;
    }
    if !self.is_jump {
      return;
    }
    let is_near = |start_sec: f64| (target_sec - start_sec).abs() <= NEAR_SEC;
    let is_next = |next: &mut Playback| is_near(next.request().start_sec);
    if let Some(next) = self.next.take_if(is_next) {
      self.current = next;
    } else if !self.current.is_opening() {
      self.next = None;
      self.current = open(start_for(target_sec, state.duration_sec));
    } else if !is_near(self.current.request().start_sec) {
      return; // one file at a time: a dragged slider moves faster than files open
    }
    self.is_jump = false;
  }

  /// Gets the reader ready that takes over later, and lets it take over.
  fn prepare(
    &mut self,
    state: &VideoPlaybackState,
    target_sec: f64,
    width: u32,
    open: &dyn Fn(f64) -> Playback,
  ) {
    let is_playing = state.status == VideoPlaybackStatus::Playing;
    let duration_sec = state.duration_sec;
    let is_round = |next: &Playback| next.request().start_sec == 0.0;
    self
      .next
      .take_if(|next| next.request().width < width || is_round(next) && !state.loop_playback);
    let is_due = |next: &mut Playback| {
      !is_round(next) && next.is_ready() && target_sec >= next.request().start_sec
    };
    if let Some(next) = self.next.take_if(is_due) {
      self.current = next;
    }
    if self.next.is_some() || self.is_jump {
      return;
    }
    let is_narrow = self.current.request().width < width;
    if is_narrow && !is_playing {
      if !self.current.is_opening() {
        self.current = open(start_for(target_sec, duration_sec));
      }
      return;
    }
    let has_end = duration_sec > 0.0;
    if state.loop_playback && is_playing && has_end && target_sec > duration_sec - ROUND_LEAD_SEC {
      self.next = Some(open(0.0));
      return;
    }
    let shown_sec = self.current.shown_sec();
    let is_late = shown_sec.is_some_and(|shown| target_sec - shown > LATE_SEC);
    let ahead_sec = target_sec + LEAD_SEC;
    let is_in_time = !has_end || ahead_sec < duration_sec;
    if is_playing && is_in_time && (is_narrow || is_late && self.current.has_more(target_sec)) {
      self.next = Some(open(ahead_sec));
    }
  }
}

impl ServiceVideo {
  /// A layer that opens its videos with `opener`.
  #[must_use]
  pub fn new(opener: VideoOpener) -> Self {
    Self {
      opener: Some(opener),
      ..Self::default()
    }
  }

  /// An empty layer for the next video, which is read as wide as this one from its start.
  #[must_use]
  pub fn successor(&self) -> Self {
    Self {
      opener: self.opener.clone(),
      width: self.width,
      live: None,
    }
  }

  /// Whether videos move; without an opener they show a still picture.
  #[must_use]
  pub fn is_on(&self) -> bool {
    self.opener.is_some()
  }

  /// Reads the pictures wide enough for frames of `width` pixels from now on.
  pub fn fit(&mut self, width: u32) {
    self.width = self.width.max(reading_width(width));
  }

  /// Brings the picture to the place of `state` at `epoch_ms`; true when it is another one.
  ///
  /// # Side Effects
  /// Starts and ends threads that read the file.
  pub fn follow(&mut self, state: Option<&VideoPlaybackState>, epoch_ms: i64) -> bool {
    let (Some(state), Some(opener)) = (state, &self.opener) else {
      self.width = 0; // the next video starts small again
      return self.live.take().is_some_and(|live| live.image.is_some());
    };
    if self.width == 0 {
      return false;
    }
    let target_sec = extrapolate_position_sec(state, epoch_ms as f64);
    let width = self.width;
    let open = |start_sec| {
      let request = VideoRequest {
        src: state.src.clone(),
        start_sec,
        width,
        is_looping: false,
      };
      Playback::open(opener, request)
    };
    let same = self.live.as_mut();
    let Some(live) = same.filter(|live| live.current.request().src == state.src) else {
      let had_image = self.live.as_ref().is_some_and(|live| live.image.is_some());
      self.live = Some(Live {
        current: open(start_for(target_sec, state.duration_sec)),
        next: None,
        image: None,
        seek_rev: state.seek_rev,
        is_jump: false,
        is_moving: true,
      });
      return had_image;
    };
    live.jump(state, target_sec, &open);
    live.prepare(state, target_sec, width, &open);
    let frame = live.current.go_to(target_sec);
    if let Some(frame) = &frame {
      live.image = to_image(frame);
    }
    live.is_moving = state.status == VideoPlaybackStatus::Playing
      || live.is_jump
      || live.next.is_some()
      || live.current.has_more(target_sec);
    frame.is_some()
  }

  /// The picture to show now.
  #[must_use]
  pub fn image(&self) -> Option<&Image> {
    self.live.as_ref()?.image.as_ref()
  }

  /// Whether `follow` must be asked again at every frame of the screen.
  #[must_use]
  pub fn is_moving(&self) -> bool {
    self.live.as_ref().is_some_and(|live| live.is_moving)
  }

  /// Whether a worker is busy with the next pictures.
  #[must_use]
  pub fn is_loading(&self) -> bool {
    self.live.as_ref().is_some_and(|live| {
      live.current.is_loading() || live.next.as_ref().is_some_and(Playback::is_loading)
    })
  }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
  use std::sync::atomic::{AtomicBool, Ordering};
  use std::sync::{Arc, Mutex};
  use std::time::{Duration, Instant};

  use presenting_core::types::VideoPlaybackStatus::{Ended, Paused, Playing};
  use presenting_core::video::{VideoFrame, VideoInfo, VideoReader};

  use super::*;

  /// Start and width of every opened file.
  type Asked = Arc<Mutex<Vec<(f64, u32)>>>;

  /// A video of 3 s with 10 pictures a second; picture `n` has the red value `n`.
  struct Fake {
    next: u8,
  }

  impl VideoReader for Fake {
    fn info(&self) -> VideoInfo {
      VideoInfo {
        frames_per_sec: 10.0,
        duration_sec: Some(3.0),
      }
    }

    fn next_frame(&mut self) -> Option<VideoFrame> {
      let red = self.next;
      self.next += 1;
      (red < 30).then(|| VideoFrame {
        width: 2,
        height: 1,
        rgba: [red, 0, 0, 255].repeat(2),
      })
    }
  }

  fn layer() -> (ServiceVideo, Asked) {
    layer_behind(&Arc::new(AtomicBool::new(true)))
  }

  /// A layer whose files open only while `gate` is true.
  fn layer_behind(gate: &Arc<AtomicBool>) -> (ServiceVideo, Asked) {
    let asked = Asked::default();
    let (log, gate) = (Arc::clone(&asked), Arc::clone(gate));
    let opener: VideoOpener = Arc::new(move |request| {
      assert!(!request.is_looping, "a loop is two readers");
      log.lock().unwrap().push((request.start_sec, request.width));
      while !gate.load(Ordering::SeqCst) {
        std::thread::sleep(Duration::from_millis(1));
      }
      if request.src == "gone" {
        return Err("no such file".to_string());
      }
      let next = (request.start_sec * 10.0 - 0.001).ceil() as u8;
      Ok(Box::new(Fake { next }))
    });
    let mut layer = ServiceVideo::new(opener);
    layer.fit(480);
    (layer, asked)
  }

  /// `src` playing from its start at time 0.
  fn playing(src: &str) -> VideoPlaybackState {
    VideoPlaybackState {
      src: src.to_string(),
      status: Playing,
      position_sec: 0.0,
      sent_at: 0.0,
      duration_sec: 3.0,
      loop_playback: false,
      volume: 1.0,
      muted: false,
      seek_rev: 0,
    }
  }

  fn starts(asked: &Asked) -> Vec<f64> {
    asked
      .lock()
      .unwrap()
      .iter()
      .map(|(start, _)| *start)
      .collect()
  }

  /// Waits until the workers have filled their places, or are done.
  fn settle(layer: &ServiceVideo) {
    let limit = Instant::now() + Duration::from_secs(20);
    while layer.is_loading() {
      assert!(Instant::now() < limit, "a worker never got ready");
      std::thread::sleep(Duration::from_millis(1));
    }
  }

  /// Red value of the picture on screen at `now_ms`, once every reader had time to be ready.
  fn red(layer: &mut ServiceVideo, state: &VideoPlaybackState, now_ms: i64) -> Option<u8> {
    for _ in 0..4 {
      layer.follow(Some(state), now_ms);
      settle(layer);
    }
    shown(layer)
  }

  fn shown(layer: &ServiceVideo) -> Option<u8> {
    let pixmap = layer.image()?.peek_pixels()?;
    pixmap.bytes().map(|bytes| bytes[0])
  }

  #[test]
  fn service_video_plays_stands_and_ends_with_the_clock() {
    let (mut layer, asked) = layer();
    let state = playing("a");
    assert_eq!(red(&mut layer, &state, 0), Some(0));
    assert_eq!(red(&mut layer, &state, 99), Some(0));
    assert_eq!(red(&mut layer, &state, 100), Some(1));
    for now_ms in (200..=700).step_by(100) {
      red(&mut layer, &state, now_ms);
    }
    assert_eq!(shown(&layer), Some(7));
    assert!(layer.is_moving());
    let paused = VideoPlaybackState {
      status: Paused,
      position_sec: 0.75,
      ..state.clone()
    };
    assert_eq!(red(&mut layer, &paused, 60_000), Some(7));
    assert!(!layer.is_moving(), "nothing comes while it stands");
    let again = VideoPlaybackState {
      status: Playing,
      sent_at: 60_000.0,
      ..paused
    };
    assert_eq!(red(&mut layer, &again, 60_060), Some(8));
    for now_ms in (60_150..62_300).step_by(100) {
      red(&mut layer, &again, now_ms);
    }
    let ended = VideoPlaybackState {
      status: Ended,
      position_sec: 3.0,
      ..again
    };
    assert_eq!(
      red(&mut layer, &ended, 63_000),
      Some(29),
      "the last picture stays"
    );
    assert!(!layer.is_moving());
    assert_eq!(starts(&asked), [0.0], "one reader for all of it");
    layer.follow(None, 64_000);
    assert!(layer.image().is_none() && !layer.is_moving());
  }

  #[test]
  fn service_video_jumps_to_the_place_that_was_asked_for() {
    let (mut layer, asked) = layer();
    let state = playing("a");
    red(&mut layer, &state, 0);
    let far = VideoPlaybackState {
      status: Paused,
      position_sec: 2.0,
      seek_rev: 1,
      ..state.clone()
    };
    layer.follow(Some(&far), 300);
    assert!(shown(&layer).is_some(), "the old picture stays until then");
    assert!(layer.is_moving(), "a picture still comes");
    assert_eq!(red(&mut layer, &far, 300), Some(20));
    assert!(!layer.is_moving());
    let back = VideoPlaybackState {
      position_sec: 1.0,
      seek_rev: 2,
      ..far.clone()
    };
    assert_eq!(red(&mut layer, &back, 300), Some(10));
    // A step that nobody sees opens nothing.
    let near = VideoPlaybackState {
      position_sec: 1.1,
      seek_rev: 3,
      ..far.clone()
    };
    assert_eq!(red(&mut layer, &near, 300), Some(11));
    assert_eq!(starts(&asked), [0.0, 2.0, 1.0]);
    // The very end has no picture of its own: the last one shows.
    let end = VideoPlaybackState {
      position_sec: 3.0,
      seek_rev: 4,
      ..far
    };
    assert_eq!(red(&mut layer, &end, 300), Some(29));
  }

  #[test]
  fn service_video_opens_only_the_newest_place_of_a_drag() {
    let gate = Arc::new(AtomicBool::new(false));
    let (mut layer, asked) = layer_behind(&gate);
    let state = playing("a");
    layer.follow(Some(&state), 0);
    let moved = |(seek_rev, position_sec)| VideoPlaybackState {
      status: Paused,
      position_sec,
      seek_rev,
      ..state.clone()
    };
    for step in [(1, 0.8), (2, 1.6), (3, 2.2)] {
      layer.follow(Some(&moved(step)), 10); // the first file is still being opened
      assert!(layer.is_moving());
    }
    gate.store(true, Ordering::SeqCst);
    assert_eq!(red(&mut layer, &moved((3, 2.2)), 10), Some(22));
    assert_eq!(starts(&asked), [0.0, 2.2]);
  }

  #[test]
  fn service_video_loops_without_a_wait() {
    let (mut layer, asked) = layer();
    let state = VideoPlaybackState {
      loop_playback: true,
      ..playing("a")
    };
    for now_ms in (0..=2900).step_by(100) {
      red(&mut layer, &state, now_ms);
    }
    assert_eq!(shown(&layer), Some(29));
    assert_eq!(starts(&asked), [0.0, 0.0], "the next round is ready");
    assert!(layer.follow(Some(&state), 3000));
    assert_eq!(shown(&layer), Some(0), "at once");
    // The end is told a moment later, as a jump to the start.
    let restarted = VideoPlaybackState {
      sent_at: 3040.0,
      seek_rev: 1,
      ..state
    };
    red(&mut layer, &restarted, 3040);
    assert_eq!(red(&mut layer, &restarted, 3140), Some(1));
    assert_eq!(asked.lock().unwrap().len(), 2, "no other reader");

    // The loop is switched off in time: the last picture stays.
    for now_ms in (3240..=5840).step_by(100) {
      red(&mut layer, &restarted, now_ms);
    }
    let once = VideoPlaybackState {
      loop_playback: false,
      ..restarted
    };
    assert_eq!(red(&mut layer, &once, 6100), Some(29));
    assert_eq!(red(&mut layer, &once, 9000), Some(29));
  }

  #[test]
  fn service_video_gets_wider_without_a_stop() {
    let (mut layer, asked) = layer();
    let state = playing("a");
    red(&mut layer, &state, 0);
    red(&mut layer, &state, 100);
    layer.fit(1900);
    layer.fit(480); // the small window still asks
    assert_eq!(red(&mut layer, &state, 200), Some(2));
    assert_eq!(
      red(&mut layer, &state, 300),
      Some(3),
      "the old reader goes on"
    );
    assert_eq!(*asked.lock().unwrap(), [(0.0, 640), (0.7, 1920)]);
    for now_ms in (400..=1000).step_by(100) {
      let picture = red(&mut layer, &state, now_ms);
      assert_eq!(picture, u8::try_from(now_ms / 100).ok());
    }
    assert_eq!(asked.lock().unwrap().len(), 2);
    let paused = VideoPlaybackState {
      status: Paused,
      position_sec: 1.0,
      ..state
    };
    red(&mut layer, &paused, 1000);
    layer.follow(None, 1000);
    layer.fit(480);
    red(&mut layer, &paused, 1000);
    assert_eq!(
      asked.lock().unwrap()[2],
      (1.0, 640),
      "small again for the next video"
    );
    layer.fit(1900);
    red(&mut layer, &paused, 1000);
    assert_eq!(shown(&layer), Some(10));
    assert_eq!(
      asked.lock().unwrap()[3],
      (1.0, 1920),
      "at once while it stands"
    );
  }

  #[test]
  fn service_video_catches_up_and_waits() {
    let (mut layer, asked) = layer();
    let state = playing("a");
    red(&mut layer, &state, 0);
    // The app stood still for 1.5 s: another reader starts ahead of the clock.
    red(&mut layer, &state, 1500);
    assert_eq!(starts(&asked), [0.0, 2.0]);
    assert_eq!(red(&mut layer, &state, 2000), Some(20));
    // The sound began a little later than thought: the picture waits for it.
    let later = VideoPlaybackState {
      position_sec: 1.8,
      sent_at: 2000.0,
      ..state
    };
    assert_eq!(red(&mut layer, &later, 2000), Some(20));
    assert_eq!(red(&mut layer, &later, 2300), Some(21));
    assert_eq!(starts(&asked), [0.0, 2.0]);
  }

  #[test]
  fn service_video_shows_nothing_of_the_last_one_or_of_a_broken_one() {
    let (mut layer, asked) = layer();
    assert!(red(&mut layer, &playing("a"), 500).is_some());
    layer.follow(Some(&playing("b")), 500);
    assert_eq!(shown(&layer), None);
    assert_eq!(red(&mut layer, &playing("gone"), 0), None);
    let count = asked.lock().unwrap().len();
    red(&mut layer, &playing("gone"), 5000);
    assert_eq!(
      asked.lock().unwrap().len(),
      count,
      "it is not tried all the time"
    );
    assert!(!ServiceVideo::default().is_on());
    assert!(!ServiceVideo::default().follow(Some(&playing("a")), 0));
  }
}
