//! presenting_stage::dissolve -- Opacity ramps and the cross-dissolve of one layer (React `useCrossDissolve`).
//! Layer: stage  Rank: 2
//! Invariant: no clock inside; time only enters through `advance(now_ms)`, which starts a waiting fade.

/// Extra time an outgoing layer stays after its fade, as in React.
pub const FADE_CLEANUP_PAD_MS: f64 = 30.0;

/// CSS `ease-out`, `cubic-bezier(0, 0, 0.58, 1)`, for a time share `t` in 0..1.
#[must_use]
pub fn ease_out(t: f64) -> f32 {
  bezier(0.0, t)
}

/// CSS `ease-in-out`, `cubic-bezier(0.42, 0, 0.58, 1)`, for a time share `t` in 0..1.
#[must_use]
pub fn ease_in_out(t: f64) -> f32 {
  bezier(0.42, t)
}

/// CSS `cubic-bezier(x1, 0, 0.58, 1)`.
fn bezier(x1: f64, t: f64) -> f32 {
  if t <= 0.0 {
    return 0.0;
  }
  if t >= 1.0 {
    return 1.0;
  }
  let (mut low, mut high) = (0.0_f64, 1.0_f64);
  for _ in 0..40 {
    let s = f64::midpoint(low, high);
    let x = 3.0 * (1.0 - s) * s * ((1.0 - s) * x1 + s * 0.58) + s * s * s;
    if x < t {
      low = s;
    } else {
      high = s;
    }
  }
  let s = f64::midpoint(low, high);
  (3.0 * (1.0 - s) * s * s + s * s * s) as f32
}

/// An opacity that moves to a target with `ease_out`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ramp {
  value: f32,
  from: f32,
  to: f32,
  duration_ms: f64,
  start_ms: Option<i64>,
}

impl Ramp {
  /// Returns a ramp that rests at `value`.
  #[must_use]
  pub fn at(value: f32) -> Self {
    Self {
      value,
      from: value,
      to: value,
      duration_ms: 0.0,
      start_ms: None,
    }
  }

  /// Returns a ramp that goes from `from` to `to` once it is advanced.
  #[must_use]
  pub fn between(from: f32, to: f32, duration_ms: f64) -> Self {
    let mut ramp = Self::at(from);
    ramp.retarget(to, duration_ms);
    ramp
  }

  /// Sends the ramp to `to` from its last value; it starts at the next `advance`.
  ///
  /// `duration_ms` is for a full 0..1 way: part of the way takes that part of the time, as Chromium
  /// does when a transition is reversed. The same target again changes nothing.
  pub fn retarget(&mut self, to: f32, duration_ms: f64) {
    if to == self.to {
      return;
    }
    *self = Self {
      value: self.value,
      from: self.value,
      to,
      duration_ms: duration_ms * f64::from((to - self.value).abs()),
      start_ms: None,
    };
  }

  /// Moves the ramp to `now_ms`; the first call after a new target starts it.
  pub fn advance(&mut self, now_ms: i64) {
    if self.is_done() {
      return;
    }
    let elapsed = (now_ms - *self.start_ms.get_or_insert(now_ms)) as f64;
    self.value = if elapsed >= self.duration_ms {
      self.to
    } else {
      self.from + (self.to - self.from) * ease_out(elapsed / self.duration_ms)
    };
  }

  /// Opacity at the last `advance`.
  #[must_use]
  pub fn value(&self) -> f32 {
    self.value
  }

  /// True when the target is reached.
  #[must_use]
  pub fn is_done(&self) -> bool {
    self.value == self.to
  }
}

/// How a layer change behaves while a Black or Logo cover is on screen.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DissolveOptions {
  /// The outgoing picture stays opaque, because a cover is fading in above it.
  pub hold: bool,
  /// The new picture shows at once, because a cover is fading out above it.
  pub instant: bool,
}

/// One picture of a layer: `payload` is a copy made when `key` arrived.
#[derive(Debug, Clone)]
struct Slot<T> {
  key: u64,
  payload: T,
  ramp: Ramp,
}

/// What to draw for one layer, `outgoing` first.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DissolveView<'a, T> {
  /// Payload and opacity of the previous picture while it fades.
  pub outgoing: Option<(&'a T, f32)>,
  /// Opacity of the current picture; draw it from the current state, not from a payload.
  pub active: Option<f32>,
}

/// Cross-dissolve of one layer: the new picture fades in while the old one fades out.
#[derive(Debug, Clone)]
pub struct Dissolve<T> {
  active: Option<Slot<T>>,
  outgoing: Option<Slot<T>>,
  duration_ms: f64,
  start_ms: Option<i64>,
  settled: bool,
}

impl<T: Clone> Dissolve<T> {
  /// Returns a layer that already shows `key` (`None`: nothing) without a fade.
  #[must_use]
  pub fn new(key: Option<u64>, payload: &T) -> Self {
    Self {
      active: key.map(|key| Slot {
        key,
        payload: payload.clone(),
        ramp: Ramp::at(1.0),
      }),
      outgoing: None,
      duration_ms: 0.0,
      start_ms: None,
      settled: true,
    }
  }

  /// Makes `key` the picture to show (`None`: nothing). The same key again changes nothing.
  ///
  /// `payload` is copied only when the key is new. The fade starts at the next `advance`.
  pub fn set(&mut self, key: Option<u64>, payload: &T, duration_ms: f64, options: DissolveOptions) {
    if self.active.as_ref().map(|slot| slot.key) == key {
      return;
    }
    let instant = duration_ms <= 0.0 || options.instant;
    let replaced = self.active.take().map(|slot| Slot {
      ramp: if options.hold {
        Ramp::at(1.0)
      } else {
        Ramp::between(1.0, 0.0, duration_ms)
      },
      ..slot
    });
    self.outgoing = if instant {
      None
    } else {
      replaced.or_else(|| self.outgoing.take())
    };
    self.active = key.map(|key| Slot {
      key,
      payload: payload.clone(),
      ramp: if instant {
        Ramp::at(1.0)
      } else {
        Ramp::between(0.0, 1.0, duration_ms)
      },
    });
    self.duration_ms = duration_ms;
    self.start_ms = None;
    self.settled = instant;
  }

  /// Moves the fade to `now_ms` and drops the outgoing picture when its time is over.
  pub fn advance(&mut self, now_ms: i64) {
    if self.settled {
      return;
    }
    let elapsed = (now_ms - *self.start_ms.get_or_insert(now_ms)) as f64;
    for slot in self.active.iter_mut().chain(&mut self.outgoing) {
      slot.ramp.advance(now_ms);
    }
    if elapsed >= self.duration_ms + FADE_CLEANUP_PAD_MS {
      self.outgoing = None;
    }
    self.settled = elapsed >= self.duration_ms && self.outgoing.is_none();
  }

  /// True while another `advance` can change the view.
  #[must_use]
  pub fn is_animating(&self) -> bool {
    !self.settled
  }

  /// Key of the picture that fades out, for a caller that keeps drawn pictures.
  #[must_use]
  pub fn outgoing_key(&self) -> Option<u64> {
    self.outgoing.as_ref().map(|slot| slot.key)
  }

  /// Returns what to draw, as of the last `advance`.
  #[must_use]
  pub fn view(&self) -> DissolveView<'_, T> {
    DissolveView {
      outgoing: self
        .outgoing
        .as_ref()
        .map(|slot| (&slot.payload, slot.ramp.value())),
      active: self.active.as_ref().map(|slot| slot.ramp.value()),
    }
  }
}
