//! presenting_audio::output -- The default sound device, and a timer that stands in for it.
//! Layer: audio  Rank: 1 (depends on queue; the only module that uses `cpal`)
//! Invariant: the device callback only takes samples from the queue; it never reads files or logs.

use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{BufferSize, ErrorKind, StreamConfig};

use crate::queue::{CHANNELS, SampleQueue};

/// The queue, shared by the window, the reading thread and the sound device.
pub type SharedQueue = Arc<Mutex<SampleQueue>>;

/// Something that takes samples from the queue at its own speed.
pub trait Output {
  /// Samples per second and channel.
  fn rate(&self) -> u32;
  /// Start or stop taking samples.
  fn set_running(&mut self, running: bool);
}

/// The system's default output device. On Windows it follows when the user picks another one.
pub struct DeviceOutput {
  stream: cpal::Stream,
  rate: u32,
  queue: SharedQueue,
}

impl DeviceOutput {
  /// Open the device; it is silent until `set_running`.
  ///
  /// # Errors
  /// Returns a text for the user when there is no usable device.
  pub fn open(queue: SharedQueue) -> Result<Self, String> {
    let device = cpal::default_host()
      .default_output_device()
      .ok_or("No sound device was found.")?;
    let failed = |error: cpal::Error| format!("The sound device cannot be used: {error}");
    let rate = device
      .default_output_config()
      .map_err(failed)?
      .sample_rate();
    let config = StreamConfig {
      channels: CHANNELS as u16,
      sample_rate: rate,
      buffer_size: BufferSize::Default,
    };
    let source = Arc::clone(&queue);
    let broken = Arc::clone(&queue);
    let stream = device
      .build_output_stream(
        config,
        move |out: &mut [f32], _| lock(&source).fill(out),
        move |error| report(&broken, &error),
        None,
      )
      .map_err(failed)?;
    Ok(Self {
      stream,
      rate,
      queue,
    })
  }
}

impl Output for DeviceOutput {
  fn rate(&self) -> u32 {
    self.rate
  }

  fn set_running(&mut self, running: bool) {
    let result = if running {
      self.stream.play()
    } else {
      self.stream.pause()
    };
    if let Err(error) = result {
      report(&self.queue, &error);
    }
  }
}

/// Samples per second of a `TimedOutput`.
const TIMED_RATE: u32 = 48_000;
/// How often a `TimedOutput` takes samples.
const TIMED_STEP: Duration = Duration::from_millis(10);

/// Takes samples at the right speed without a device: nobody hears them, but the time goes on.
pub struct TimedOutput {
  queue: SharedQueue,
  /// The thread that takes samples ends with this.
  running: Option<Arc<()>>,
}

impl TimedOutput {
  /// An output that stands until `set_running`.
  #[must_use]
  pub fn new(queue: SharedQueue) -> Self {
    Self {
      queue,
      running: None,
    }
  }
}

impl Output for TimedOutput {
  fn rate(&self) -> u32 {
    TIMED_RATE
  }

  fn set_running(&mut self, running: bool) {
    if !running {
      self.running = None;
    } else if self.running.is_none() {
      let token = Arc::new(());
      let alive = Arc::downgrade(&token);
      self.running = Some(token);
      let queue = Arc::clone(&self.queue);
      thread::spawn(move || {
        let start = Instant::now();
        let mut taken = 0;
        loop {
          thread::sleep(TIMED_STEP);
          let due = (start.elapsed().as_secs_f64() * f64::from(TIMED_RATE)) as usize;
          let mut samples = vec![0.0; (due - taken) * CHANNELS];
          let mut queue = lock(&queue);
          if alive.strong_count() == 0 {
            return;
          }
          queue.fill(&mut samples);
          taken = due;
        }
      });
    }
  }
}

/// Lock `queue`; a thread that panicked with the lock leaves usable samples behind.
pub fn lock(queue: &Mutex<SampleQueue>) -> std::sync::MutexGuard<'_, SampleQueue> {
  queue.lock().unwrap_or_else(PoisonError::into_inner)
}

/// End the sound when the stream cannot go on; a late buffer or a followed device change is no reason.
fn report(queue: &Mutex<SampleQueue>, error: &cpal::Error) {
  if matches!(
    error.kind(),
    ErrorKind::Xrun | ErrorKind::RealtimeDenied | ErrorKind::DeviceChanged
  ) {
    return;
  }
  lock(queue).lose_device(format!("The sound device stopped: {error}"));
}
