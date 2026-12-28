//! presenting_stage::video -- Moving pictures: the videos on stage and the clip of the Media preview.
//! Layer: stage  Rank: 2
//! Invariant: files are read on a worker thread per video; at most two pictures wait in memory.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, SyncSender};
use std::time::Instant;

use presenting_core::audio::{AudioEvent, AudioPlayer};
use presenting_core::stage_host::STAGE_WIDTH;
use presenting_core::types::{AudioState, AudioStatus};
use presenting_core::video::{ClipPlayer, VideoFrame, VideoInfo, VideoOpener, VideoRequest};
use skia_safe::{AlphaType, ColorType, Data, Image, ImageInfo, images};

/// Widths a video is read at: the smallest one that is not narrower than the frame.
const WIDTHS: [u32; 4] = [640, 960, 1280, 1920];
/// Width of the Media preview's clip; the pane is at most 480 px wide.
const CLIP_WIDTH: u32 = 640;
/// A video this late starts its clock again from the picture on screen instead of rushing after it.
const STALL_MS: f64 = 500.0;

/// What the worker thread sends, in this order: `Started`, pictures, `End`; or only `Failed`.
enum Message {
  Started(VideoInfo),
  Picture(VideoFrame),
  End,
  Failed(String),
}

#[derive(Debug, Clone, PartialEq)]
enum Status {
  /// No picture yet.
  Opening,
  Running,
  /// The last picture was shown for its time.
  Ended,
  /// Text for the user.
  Failed(String),
}

/// One video on a clock that the caller gives.
pub(crate) struct Playback {
  request: VideoRequest,
  messages: Receiver<Message>,
  /// Messages sent by the worker and taken in here.
  sent: Arc<AtomicUsize>,
  taken: usize,
  info: Option<VideoInfo>,
  status: Status,
  /// Pictures shown or left out so far.
  count: u32,
  /// When the first picture was, or would have been, shown. `None` while the clock stands.
  anchor_ms: Option<f64>,
}

impl Playback {
  /// Starts to read; the pictures come with `advance`.
  ///
  /// # Side Effects
  /// Starts a thread, which ends when the playback is dropped or the video is over.
  pub(crate) fn open(opener: &VideoOpener, request: VideoRequest) -> Self {
    let (sender, messages) = mpsc::sync_channel(1); // one more waits in the blocked `send`
    let sent = Arc::<AtomicUsize>::default();
    let (opener, count, asked) = (Arc::clone(opener), Arc::clone(&sent), request.clone());
    std::thread::spawn(move || read(&opener, &asked, &sender, &count));
    Self {
      request,
      messages,
      sent,
      taken: 0,
      info: None,
      status: Status::Opening,
      count: 0,
      anchor_ms: None,
    }
  }

  fn step_ms(&self) -> f64 {
    self
      .info
      .map_or(0.0, |info| 1000.0 / info.frames_per_sec.max(1.0))
  }

  fn has_news(&self) -> bool {
    self.sent.load(Ordering::Acquire) != self.taken
  }

  /// Whether the worker still gets ready what can wait: two messages, or the end of the video.
  pub(crate) fn is_loading(&self) -> bool {
    let has_ended = Arc::strong_count(&self.sent) == 1;
    !has_ended && self.sent.load(Ordering::Acquire) - self.taken < 2
  }

  /// Whether the video still has pictures to come.
  fn is_open(&self) -> bool {
    matches!(self.status, Status::Opening | Status::Running)
  }

  /// Whether the time of the next picture has come.
  fn is_next_due(&self, now_ms: f64) -> bool {
    let next = |anchor: f64| anchor + f64::from(self.count) * self.step_ms();
    self.count == 0 || self.anchor_ms.is_some_and(|anchor| now_ms >= next(anchor))
  }

  /// Whether `advance(now_ms, true)` can change something.
  fn is_due(&self, now_ms: f64) -> bool {
    let is_standing = self.count > 0 && self.anchor_ms.is_none();
    self.is_open() && (is_standing || self.has_news() && self.is_next_due(now_ms))
  }

  /// Moves to `now_ms` and returns the picture that shows from now on, when it is a new one. While
  /// the clock does not run, only the first picture comes.
  fn advance(&mut self, now_ms: f64, is_running: bool) -> Option<VideoFrame> {
    if !is_running {
      self.anchor_ms = None;
    } else if self.count > 0 && self.anchor_ms.is_none() {
      self.anchor_ms = Some(now_ms - f64::from(self.count - 1) * self.step_ms());
    }
    let mut newest = None;
    while self.is_open() && self.has_news() && self.is_next_due(now_ms) {
      // The worker counts a message just before it sends it: this waits a moment at most.
      let Ok(message) = self.messages.recv() else {
        break;
      };
      self.taken += 1;
      match message {
        Message::Started(info) => self.info = Some(info),
        Message::Picture(frame) => {
          self.status = Status::Running;
          self.count += 1;
          newest = Some(frame);
          if self.count == 1 && is_running {
            self.anchor_ms = Some(now_ms);
          }
        }
        Message::End => self.status = Status::Ended,
        Message::Failed(reason) => self.status = Status::Failed(reason),
      }
    }
    let next = |anchor: f64| anchor + f64::from(self.count) * self.step_ms();
    if self
      .anchor_ms
      .is_some_and(|anchor| now_ms > next(anchor) + STALL_MS)
    {
      self.anchor_ms = None;
    }
    newest
  }

  /// Moves to `target_sec` in the file instead of along the clock; as `advance` otherwise.
  pub(crate) fn go_to(&mut self, target_sec: f64) -> Option<VideoFrame> {
    self.anchor_ms = Some(self.request.start_sec * 1000.0);
    self.advance(target_sec * 1000.0, true)
  }

  /// Place of the last picture that `go_to` gave; `None` before the first one.
  pub(crate) fn shown_sec(&self) -> Option<f64> {
    let steps = f64::from(self.count.checked_sub(1)?);
    Some(self.request.start_sec + steps * self.step_ms() / 1000.0)
  }

  /// Whether `go_to(target_sec)` has more to give, now or when the worker is ready.
  pub(crate) fn has_more(&self, target_sec: f64) -> bool {
    let next_ms = self.request.start_sec * 1000.0 + f64::from(self.count) * self.step_ms();
    self.is_open() && (self.count == 0 || next_ms <= target_sec * 1000.0)
  }

  /// Whether its first picture waits.
  pub(crate) fn is_ready(&self) -> bool {
    self.count == 0 && self.sent.load(Ordering::Acquire) - self.taken >= 2
  }

  pub(crate) fn request(&self) -> &VideoRequest {
    &self.request
  }

  /// Whether the file is still being opened.
  pub(crate) fn is_opening(&self) -> bool {
    self.status == Status::Opening
  }

  /// Place of the picture on screen in the file, in seconds.
  fn position_sec(&self) -> f64 {
    let is_over = self.status == Status::Ended;
    let steps = self.count.saturating_sub(u32::from(!is_over));
    let position = self.request.start_sec + f64::from(steps) * self.step_ms() / 1000.0;
    match self.info.and_then(|info| info.duration_sec) {
      Some(duration) if self.request.is_looping && duration > 0.0 => position % duration,
      _ => position,
    }
  }
}

/// Reads one video for a `Playback` until its receiver is gone.
fn read(
  opener: &VideoOpener,
  request: &VideoRequest,
  sender: &SyncSender<Message>,
  sent: &AtomicUsize,
) {
  let send = |message| {
    sent.fetch_add(1, Ordering::Release);
    sender.send(message).is_ok()
  };
  let mut reader = match opener(request) {
    Ok(reader) => reader,
    Err(reason) => {
      tracing::warn!(src = %request.src, %reason, "Could not play a video");
      send(Message::Failed(reason));
      return;
    }
  };
  if !send(Message::Started(reader.info())) {
    return;
  }
  while let Some(frame) = reader.next_frame() {
    if !send(Message::Picture(frame)) {
      return;
    }
  }
  drop(reader);
  send(Message::End);
}

/// A video on stage.
struct Live {
  playback: Playback,
  /// The picture on screen; it stays while the file is opened again.
  image: Option<Image>,
}

/// The videos on stage by address. Without an opener it is off, and videos show their still picture.
#[derive(Default)]
pub struct VideoStore {
  opener: Option<VideoOpener>,
  width: u32,
  live: HashMap<String, Live>,
}

impl VideoStore {
  /// A store that opens its videos with `opener`.
  #[must_use]
  pub fn new(opener: VideoOpener) -> Self {
    Self {
      opener: Some(opener),
      ..Self::default()
    }
  }

  /// Whether videos move.
  #[must_use]
  pub fn is_on(&self) -> bool {
    self.opener.is_some()
  }

  /// Plays exactly the videos of `wanted` (address, loop) for frames `width` pixels wide; closes the
  /// others. A video that already plays goes on.
  pub fn keep(&mut self, wanted: &[(String, bool)], width: u32) {
    let Some(opener) = &self.opener else {
      return;
    };
    self
      .live
      .retain(|src, _| wanted.iter().any(|(kept, _)| kept == src));
    self.width = self.width.max(reading_width(width));
    let width = self.width;
    for (index, (src, is_looping)) in wanted.iter().enumerate() {
      if wanted[..index].iter().any(|(other, _)| other == src) {
        continue;
      }
      let mut request = VideoRequest {
        src: src.clone(),
        start_sec: 0.0,
        width,
        is_looping: *is_looping,
      };
      let mut image = None;
      if let Some(live) = self.live.get_mut(src) {
        let old = &live.playback.request;
        let is_same = (old.width, old.is_looping) == (width, *is_looping);
        // A video that is over starts again only when it shall loop now.
        let is_over = live.playback.status == Status::Ended;
        if is_same || !(live.playback.is_open() || is_over && *is_looping) {
          continue;
        }
        if !is_over {
          request.start_sec = live.playback.position_sec();
        }
        image = live.image.take();
      }
      let playback = Playback::open(opener, request);
      self.live.insert(src.clone(), Live { playback, image });
    }
  }

  /// Moves every video to `now_ms`; true when one shows a new picture.
  pub fn advance(&mut self, now_ms: i64) -> bool {
    let mut has_new = false;
    for live in self.live.values_mut() {
      if let Some(frame) = live.playback.advance(now_ms as f64, true) {
        live.image = to_image(&frame);
        has_new = true;
      }
    }
    has_new
  }

  /// Whether `advance(now_ms)` can bring a new picture.
  #[must_use]
  pub fn is_due(&self, now_ms: i64) -> bool {
    let mut videos = self.live.values();
    videos.any(|live| live.playback.is_due(now_ms as f64))
  }

  /// Whether a worker is busy with the next pictures.
  #[must_use]
  pub fn is_loading(&self) -> bool {
    self.live.values().any(|live| live.playback.is_loading())
  }

  /// Whether pictures still come.
  #[must_use]
  pub fn is_playing(&self) -> bool {
    self.live.values().any(|live| live.playback.is_open())
  }

  /// Whether `src` has a picture, or never gets one.
  #[must_use]
  pub fn is_decoded(&self, src: &str) -> bool {
    let live = self.live.get(src);
    live.is_some_and(|live| live.image.is_some() || !live.playback.is_open())
  }

  /// The picture of `src` on screen now.
  #[must_use]
  pub fn get(&self, src: &str) -> Option<Image> {
    self.live.get(src)?.image.clone()
  }

  /// Whether `src` cannot be played.
  #[must_use]
  pub fn is_broken(&self, src: &str) -> bool {
    let is_failed = |live: &Live| matches!(live.playback.status, Status::Failed(_));
    self.live.get(src).is_some_and(is_failed)
  }

  /// Forgets that `src` could not be played, so it is tried again.
  pub fn retry_broken(&mut self, src: &str) {
    if self.is_broken(src) {
      self.live.remove(src);
    }
  }
}

/// Width to read a video at for frames of `width` pixels.
pub(crate) fn reading_width(width: u32) -> u32 {
  let fitting = WIDTHS.into_iter().find(|w| *w >= width);
  fitting.unwrap_or(STAGE_WIDTH)
}

/// `frame` for Skia.
pub(crate) fn to_image(frame: &VideoFrame) -> Option<Image> {
  let size = (frame.width as i32, frame.height as i32);
  let info = ImageInfo::new(size, ColorType::RGBA8888, AlphaType::Opaque, None);
  let row = frame.width as usize * 4;
  images::raster_from_data(&info, Data::new_copy(&frame.rgba), row)
}

/// The silent clip of the Media preview.
pub struct StageClip {
  opener: VideoOpener,
  state: Option<AudioState>, // the last one given to `apply`, with a source
  playback: Option<Playback>,
  /// A place to go to once the picture of the last one is there: the slider moves faster than files open.
  next_sec: Option<f64>,
  picture: Option<VideoFrame>,
  event: Option<AudioEvent>,
  clock: Instant,
}

impl StageClip {
  /// A player without a clip.
  #[must_use]
  pub fn new(opener: VideoOpener) -> Self {
    Self {
      opener,
      state: None,
      playback: None,
      next_sec: None,
      picture: None,
      event: None,
      clock: Instant::now(),
    }
  }

  /// Opens the loaded clip at `seconds`.
  fn open(&mut self, seconds: f64) {
    let Some(state) = &self.state else {
      return;
    };
    let request = VideoRequest {
      src: state.src.clone().unwrap_or_default(),
      start_sec: seconds.max(0.0),
      width: CLIP_WIDTH,
      is_looping: state.loop_playback == Some(true),
    };
    self.playback = Some(Playback::open(&self.opener, request));
    self.next_sec = None;
  }

  /// Moves the clip to `now_ms`.
  fn advance(&mut self, now_ms: f64) {
    let is_running = self.is_running();
    let Some(playback) = self.playback.as_mut().filter(|playback| playback.is_open()) else {
      return;
    };
    if let Some(frame) = playback.advance(now_ms, is_running) {
      self.picture = Some(frame);
    }
    if let Status::Failed(_) = playback.status
      && playback.request.start_sec > 0.0
    {
      playback.status = Status::Ended; // the slider was moved to the very end
    }
    if playback.status != Status::Opening
      && let Some(seconds) = self.next_sec
    {
      self.open(seconds);
      return;
    }
    match &playback.status {
      Status::Ended if is_running => self.event = Some(AudioEvent::Ended),
      Status::Failed(reason) => self.event = Some(AudioEvent::Failed(reason.clone())),
      _ => {}
    }
  }

  fn is_running(&self) -> bool {
    let status = self.state.as_ref().map(|state| state.status);
    status == Some(AudioStatus::Playing)
  }
}

impl AudioPlayer for StageClip {
  fn apply(&mut self, state: &AudioState) {
    if state.src.is_none() || state.status == AudioStatus::Idle {
      self.state = None;
      self.playback = None;
      self.next_sec = None;
      self.picture = None;
      self.event = None;
      return;
    }
    let was_running = self.is_running();
    let before = self.state.replace(state.clone());
    let same = before.filter(|before| before.src == state.src);
    let (Some(before), Some(playback)) = (same, &self.playback) else {
      self.picture = None;
      self.event = None;
      self.open(0.0);
      return;
    };
    let is_other_loop = before.loop_playback != state.loop_playback;
    if playback.status == Status::Ended {
      if self.is_running() && !was_running {
        self.open(0.0);
      }
    } else if is_other_loop && playback.is_open() {
      self.open(self.position_sec());
    }
  }

  fn poll(&mut self) -> Option<AudioEvent> {
    self.event.take()
  }

  fn seek(&mut self, seconds: f64) {
    match &self.playback {
      None => {}
      Some(playback) if playback.status == Status::Opening => self.next_sec = Some(seconds),
      Some(_) => self.open(seconds),
    }
  }

  fn position_sec(&self) -> f64 {
    let shown = self.playback.as_ref().map(Playback::position_sec);
    self.next_sec.or(shown).unwrap_or(0.0)
  }
}

impl ClipPlayer for StageClip {
  fn take_picture(&mut self) -> Option<VideoFrame> {
    self.advance(self.clock.elapsed().as_secs_f64() * 1000.0);
    self.picture.take()
  }

  fn is_moving(&self) -> bool {
    let is_running = self.is_running();
    self.playback.as_ref().is_some_and(|playback| {
      playback.status == Status::Opening || is_running && playback.is_open()
    })
  }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
  use std::sync::Mutex;
  use std::time::Duration;

  use presenting_core::video::VideoReader;

  use super::*;

  /// Requests seen by the fake opener.
  type Asked = Arc<Mutex<Vec<(f64, bool)>>>;

  /// A video of 5 pictures, 10 per second; picture `n` has the red value `n`.
  struct Fake {
    next: u32,
    is_looping: bool,
  }

  impl VideoReader for Fake {
    fn info(&self) -> VideoInfo {
      VideoInfo {
        frames_per_sec: 10.0,
        duration_sec: Some(0.5),
      }
    }

    fn next_frame(&mut self) -> Option<VideoFrame> {
      if self.next == 5 && self.is_looping {
        self.next = 0;
      }
      let red = u8::try_from(self.next).unwrap();
      self.next += 1;
      (red < 5).then(|| VideoFrame {
        width: 2,
        height: 1,
        rgba: [red, 0, 0, 255].repeat(2),
      })
    }
  }

  fn fake() -> (VideoOpener, Asked) {
    let asked = Asked::default();
    let log = Arc::clone(&asked);
    let opener: VideoOpener = Arc::new(move |request| {
      log
        .lock()
        .unwrap()
        .push((request.start_sec, request.is_looping));
      if request.src == "gone" {
        return Err("no such file".to_string());
      }
      Ok(Box::new(Fake {
        next: (request.start_sec * 10.0).round() as u32,
        is_looping: request.is_looping,
      }))
    });
    (opener, asked)
  }

  fn state(src: &str, status: AudioStatus, is_looping: bool) -> AudioState {
    AudioState {
      src: Some(src.to_string()),
      status,
      volume: 1.0,
      loop_playback: Some(is_looping),
    }
  }

  /// Waits until the worker has filled its two places, or is done.
  fn settle(clip: &StageClip) {
    let limit = Instant::now() + Duration::from_secs(20);
    while clip.playback.as_ref().is_some_and(Playback::is_loading) {
      assert!(Instant::now() < limit, "the worker never got ready");
      std::thread::sleep(Duration::from_millis(1));
    }
  }

  /// Red value of the picture that comes at `now_ms`.
  fn red(clip: &mut StageClip, now_ms: f64) -> Option<u8> {
    settle(clip);
    clip.advance(now_ms);
    clip.picture.take().map(|frame| frame.rgba[0])
  }

  #[test]
  fn clip_shows_each_picture_at_its_time_and_ends() {
    let (opener, _) = fake();
    let mut clip = StageClip::new(opener);
    assert!(!clip.is_moving());
    clip.apply(&state("a", AudioStatus::Playing, false));
    assert!(clip.is_moving());
    assert_eq!(red(&mut clip, 1000.0), Some(0));
    assert_eq!(red(&mut clip, 1099.0), None);
    assert_eq!(red(&mut clip, 1100.0), Some(1));
    // Late: picture 2 is left out.
    assert_eq!(red(&mut clip, 1310.0), Some(3));
    assert!((clip.position_sec() - 0.3).abs() < 1e-9);
    assert_eq!(red(&mut clip, 1400.0), Some(4));
    assert_eq!((red(&mut clip, 1499.0), clip.poll()), (None, None));
    assert_eq!(red(&mut clip, 1500.0), None);
    assert_eq!(clip.poll(), Some(AudioEvent::Ended));
    assert_eq!(clip.poll(), None);
    assert!(!clip.is_moving());
    assert!((clip.position_sec() - 0.5).abs() < 1e-9);

    // Play again starts at the beginning, as in a browser.
    clip.apply(&state("a", AudioStatus::Paused, false));
    clip.apply(&state("a", AudioStatus::Playing, false));
    assert_eq!(red(&mut clip, 5000.0), Some(0));
  }

  #[test]
  fn clip_stands_while_paused_and_goes_on_from_there() {
    let (opener, asked) = fake();
    let mut clip = StageClip::new(opener);
    clip.apply(&state("a", AudioStatus::Playing, true));
    red(&mut clip, 0.0);
    assert_eq!(red(&mut clip, 100.0), Some(1));
    clip.apply(&state("a", AudioStatus::Paused, true));
    assert_eq!(red(&mut clip, 900.0), None);
    assert!(!clip.is_moving());
    clip.apply(&state("a", AudioStatus::Playing, true));
    assert_eq!(red(&mut clip, 2000.0), None);
    assert_eq!(red(&mut clip, 2099.0), None);
    assert_eq!(red(&mut clip, 2100.0), Some(2));
    // A window that stood still for long does not rush through what it missed.
    assert!(red(&mut clip, 60_000.0).is_some());
    red(&mut clip, 60_010.0);
    assert_eq!(red(&mut clip, 60_050.0), None);
    assert_eq!(asked.lock().unwrap().len(), 1, "the file stays open");
  }

  #[test]
  fn clip_loops_and_tells_the_place_in_the_file() {
    let (opener, asked) = fake();
    let mut clip = StageClip::new(opener);
    clip.apply(&state("a", AudioStatus::Playing, true));
    let seen: Vec<_> = (0..7)
      .map(|n| red(&mut clip, f64::from(n) * 100.0).unwrap())
      .collect();
    assert_eq!(seen, [0, 1, 2, 3, 4, 0, 1]);
    assert!((clip.position_sec() - 0.1).abs() < 1e-9);
    assert_eq!(clip.poll(), None);
    // The loop is switched off: the file is opened again at this place.
    clip.apply(&state("a", AudioStatus::Playing, false));
    assert_eq!(red(&mut clip, 700.0), Some(1));
    let asked = asked.lock().unwrap().clone();
    assert_eq!(asked.len(), 2);
    assert!((asked[1].0 - 0.1).abs() < 1e-9 && !asked[1].1, "{asked:?}");
  }

  #[test]
  fn clip_seeks_while_paused_and_keeps_only_the_newest_place() {
    let (opener, asked) = fake();
    let mut clip = StageClip::new(opener);
    clip.apply(&state("a", AudioStatus::Paused, false));
    for seconds in [0.1, 0.2, 0.3] {
      clip.seek(seconds); // the first picture is not there yet
    }
    assert!((clip.position_sec() - 0.3).abs() < 1e-9);
    assert!(clip.is_moving(), "a picture still comes");
    red(&mut clip, 0.0);
    assert_eq!(red(&mut clip, 10.0), Some(3));
    assert!(!clip.is_moving());
    let starts: Vec<_> = asked.lock().unwrap().iter().map(|a| a.0).collect();
    assert_eq!(starts, [0.0, 0.3]);
    clip.apply(&state("a", AudioStatus::Playing, false));
    red(&mut clip, 100.0);
    assert_eq!(red(&mut clip, 200.0), Some(4));
  }

  #[test]
  fn clip_that_fails_says_so_once() {
    let (opener, _) = fake();
    let mut clip = StageClip::new(opener);
    clip.apply(&state("gone", AudioStatus::Playing, false));
    assert_eq!(red(&mut clip, 0.0), None);
    let failed = AudioEvent::Failed("no such file".to_string());
    assert_eq!((clip.poll(), clip.poll()), (Some(failed), None));
    assert!(!clip.is_moving());
    clip.apply(&AudioState {
      src: None,
      ..state("", AudioStatus::Idle, false)
    });
    assert_eq!(clip.position_sec(), 0.0);
    // The next clip shows nothing of the last one.
    clip.apply(&state("a", AudioStatus::Playing, false));
    assert_eq!(red(&mut clip, 100.0), Some(0));
    clip.apply(&state("b", AudioStatus::Idle, false));
    assert!(clip.take_picture().is_none());
    assert!(clip.playback.is_none());
  }
}
