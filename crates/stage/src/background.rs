//! presenting_stage::background -- Fade state of the background layer (React OutputView `bg_transition`).
//! Layer: stage  Rank: 2
//! Invariant: a new background fades in over the old one, which stays opaque until the new one is solid.

use presenting_core::types::BackgroundSpec;

use crate::dissolve::{FADE_CLEANUP_PAD_MS, Ramp};

/// Longest wait for the new picture to be decoded before it fades in anyway.
pub const DECODE_WAIT_MS: i64 = 500;

/// Whether a Black or Logo cover hides the stage, now and in the state before.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Cover {
  /// A cover is on in the new state.
  pub now: bool,
  /// A cover was on in the previous state.
  pub before: bool,
}

/// One background picture.
#[derive(Debug, Clone)]
struct Layer {
  key: u64,
  spec: BackgroundSpec,
  ramp: Ramp,
}

/// Fade state of the background layer.
#[derive(Debug, Clone, Default)]
pub struct BackgroundFade {
  active: Option<Layer>,
  outgoing: Option<Layer>,
  /// The active picture is not decoded yet and stays invisible.
  waiting: bool,
  wait_start_ms: Option<i64>,
  duration_ms: f64,
  /// When the active picture became ready, or the fade to nothing began.
  start_ms: Option<i64>,
}

impl BackgroundFade {
  /// Returns a layer that already shows `desired` (`None`: black) without a fade.
  #[must_use]
  pub fn new(desired: Option<(u64, &BackgroundSpec)>) -> Self {
    let mut fade = Self::default();
    fade.set(desired, 0.0, Cover::default());
    fade
  }

  /// Makes `desired` (key and picture) the background to show; `None` is black.
  ///
  /// The same key keeps the running fade and only takes over changes inside the picture's settings.
  pub fn set(&mut self, desired: Option<(u64, &BackgroundSpec)>, duration_ms: f64, cover: Cover) {
    if self.active.as_ref().map(|layer| layer.key) == desired.map(|(key, _)| key) {
      if let (Some(layer), Some((_, spec))) = (&mut self.active, desired)
        && layer.spec != *spec
      {
        layer.spec = spec.clone();
      }
      return;
    }
    let fades = duration_ms > 0.0;
    // A picture that never became visible is dropped; what was on screen stays.
    let previous = if self.waiting {
      self.outgoing.take()
    } else {
      self.active.take().or_else(|| self.outgoing.take())
    };
    self.outgoing = previous.filter(|_| fades);
    if let Some(layer) = &mut self.outgoing {
      let target = if desired.is_none() && !cover.now {
        0.0
      } else {
        1.0
      };
      layer.ramp.retarget(target, duration_ms);
    }
    self.waiting = desired.is_some() && fades && !cover.before;
    self.active = desired.map(|(key, spec)| Layer {
      key,
      spec: spec.clone(),
      ramp: if self.waiting {
        Ramp::between(0.0, 1.0, duration_ms)
      } else {
        Ramp::at(1.0)
      },
    });
    self.wait_start_ms = None;
    self.duration_ms = duration_ms;
    self.start_ms = None;
  }

  /// Moves the fades to `now_ms`. `active_decoded` tells whether the active picture can be drawn;
  /// a picture that cannot be read counts as decoded.
  pub fn advance(&mut self, now_ms: i64, active_decoded: bool) {
    if let Some(layer) = &mut self.outgoing {
      layer.ramp.advance(now_ms);
    }
    if self.waiting {
      let waited = now_ms - *self.wait_start_ms.get_or_insert(now_ms);
      if !active_decoded && waited < DECODE_WAIT_MS {
        return;
      }
      self.waiting = false;
    }
    if let Some(layer) = &mut self.active {
      layer.ramp.advance(now_ms);
    }
    let elapsed = (now_ms - *self.start_ms.get_or_insert(now_ms)) as f64;
    if elapsed >= self.duration_ms + FADE_CLEANUP_PAD_MS {
      self.outgoing = None;
    }
  }

  /// True while another `advance` can change the view.
  #[must_use]
  pub fn is_animating(&self) -> bool {
    self.outgoing.is_some()
      || self
        .active
        .as_ref()
        .is_some_and(|layer| !layer.ramp.is_done())
  }

  /// Returns the pictures to draw over black with their opacity, bottom first.
  pub fn view(&self) -> impl Iterator<Item = (&BackgroundSpec, f32)> {
    self
      .outgoing
      .iter()
      .chain(&self.active)
      .map(|layer| (&layer.spec, layer.ramp.value()))
  }
}
