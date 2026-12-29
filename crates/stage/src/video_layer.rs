//! presenting_stage::video_layer -- Fades of the service video: in, out, and from one video to the next (D34; React cuts).
//! Layer: stage  Rank: 2 (depends on service_video, dissolve)
//! Invariant: the live video is solid only after its fade; until then the slide below must stay as it was.

use presenting_core::types::VideoPlaybackState;
use presenting_core::video::VideoOpener;
use skia_safe::Image;

use crate::background::DECODE_WAIT_MS;
use crate::dissolve::Ramp;
use crate::service_video::ServiceVideo;

/// A video that was live before; it goes on until the fade is over.
struct Old {
  video: ServiceVideo,
  playback: VideoPlaybackState,
  ramp: Ramp,
}

/// One video to draw.
#[derive(Clone, Copy)]
pub struct VideoView<'a> {
  /// Address of the video.
  pub src: &'a str,
  /// Its picture now, once there is one.
  pub image: Option<&'a Image>,
  /// Opacity of the picture and of the black around it.
  pub opacity: f32,
}

/// The live service video with its fade, and the one before it.
pub struct VideoLayer {
  live: ServiceVideo,
  /// What `live` plays; `None` without a video.
  playback: Option<VideoPlaybackState>,
  old: Option<Old>,
  /// Opacity of the live video.
  ramp: Ramp,
  /// The fade has not begun: what comes next has no picture yet.
  is_waiting: bool,
  wait_start_ms: Option<i64>,
}

impl Default for VideoLayer {
  fn default() -> Self {
    Self::with(ServiceVideo::default())
  }
}

impl VideoLayer {
  /// A layer that opens its videos with `opener`; without one (`default`) they show a still picture.
  #[must_use]
  pub fn new(opener: VideoOpener) -> Self {
    Self::with(ServiceVideo::new(opener))
  }

  fn with(live: ServiceVideo) -> Self {
    Self {
      live,
      playback: None,
      old: None,
      ramp: Ramp::at(1.0),
      is_waiting: false,
      wait_start_ms: None,
    }
  }

  /// Makes `next` the live video (`None`: nothing). Another video than before starts a fade of `duration_ms`,
  /// 0 for none; the same one only takes over its new place.
  pub fn set(&mut self, next: Option<&VideoPlaybackState>, duration_ms: f64) {
    let before = std::mem::replace(&mut self.playback, next.cloned());
    if before.as_ref().map(|video| &video.src) == next.map(|video| &video.src) {
      return;
    }
    let fades = duration_ms > 0.0;
    let following = self.live.successor();
    let video = std::mem::replace(&mut self.live, following);
    let next_ramp = if fades && next.is_some() {
      Ramp::between(0.0, 1.0, duration_ms)
    } else {
      Ramp::at(1.0)
    };
    let ramp = std::mem::replace(&mut self.ramp, next_ramp);
    let was_waiting = std::mem::replace(&mut self.is_waiting, fades);
    self.wait_start_ms = None;
    // A video that never became visible is dropped; what was on screen stays.
    if let Some(playback) = before.filter(|_| !was_waiting) {
      self.old = Some(Old {
        video,
        playback,
        ramp,
      });
    }
    if let Some(old) = &mut self.old {
      let target = if next.is_some() { 1.0 } else { 0.0 };
      old.ramp.retarget(target, duration_ms);
    }
    self.old.take_if(|_| !fades);
  }

  /// Brings the pictures to the time of `epoch_ms`; true when there is another one.
  ///
  /// # Side Effects
  /// Starts and ends threads that read the files.
  pub fn follow(&mut self, epoch_ms: i64) -> bool {
    let live = self.live.follow(self.playback.as_ref(), epoch_ms);
    let old = self
      .old
      .as_mut()
      .is_some_and(|old| old.video.follow(Some(&old.playback), epoch_ms));
    live || old
  }

  /// Moves the fade to `now_ms`. `is_next_ready`: what fades in, a still picture or the background below a
  /// video that goes, can be drawn; a moving video is asked here.
  pub fn advance(&mut self, now_ms: i64, is_next_ready: bool) {
    if self.is_waiting {
      let waited = now_ms - *self.wait_start_ms.get_or_insert(now_ms);
      let is_ready = if self.playback.is_some() && self.live.is_on() {
        self.live.image().is_some()
      } else {
        is_next_ready
      };
      if !is_ready && waited < DECODE_WAIT_MS {
        return;
      }
      self.is_waiting = false;
    }
    self.ramp.advance(now_ms);
    if let Some(old) = &mut self.old {
      old.ramp.advance(now_ms);
    }
    let is_live = self.playback.is_some();
    let is_solid = is_live && self.ramp.is_done();
    self
      .old
      .take_if(|old| is_solid || !is_live && old.ramp.is_done());
  }

  /// Whether a video fades in, or waits to: the slide below it still shows.
  #[must_use]
  pub fn is_fading_in(&self) -> bool {
    self.playback.is_some() && !self.ramp.is_done()
  }

  /// True while another `advance` can change the view.
  #[must_use]
  pub fn is_animating(&self) -> bool {
    self.old.is_some() || self.is_fading_in()
  }

  /// The videos to draw, bottom first.
  pub fn view(&self) -> impl Iterator<Item = VideoView<'_>> {
    let old = self.old.iter().map(|old| VideoView {
      src: &old.playback.src,
      image: old.video.image(),
      opacity: old.ramp.value(),
    });
    let live = self.playback.iter().map(|playback| VideoView {
      src: &playback.src,
      image: self.live.image(),
      opacity: self.ramp.value(),
    });
    old.chain(live)
  }

  /// Whether videos move; without an opener they show a still picture.
  #[must_use]
  pub fn is_on(&self) -> bool {
    self.live.is_on()
  }

  /// Reads the pictures wide enough for frames of `width` pixels from now on.
  pub fn fit(&mut self, width: u32) {
    self.live.fit(width);
  }

  /// Whether `follow` must be asked again at every frame of the screen.
  #[must_use]
  pub fn is_moving(&self) -> bool {
    self.live.is_moving() || self.old.as_ref().is_some_and(|old| old.video.is_moving())
  }

  /// Whether a worker is busy with the next pictures.
  #[must_use]
  pub fn is_loading(&self) -> bool {
    self.live.is_loading() || self.old.as_ref().is_some_and(|old| old.video.is_loading())
  }
}
