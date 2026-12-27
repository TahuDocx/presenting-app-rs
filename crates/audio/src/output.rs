//! presenting_audio::output -- The default sound device.
//! Layer: audio  Rank: 1 (depends on queue; the only module that uses `cpal`)
//! Invariant: the device callback only takes samples from the queue; it never reads files or logs.

use std::sync::{Arc, Mutex, PoisonError};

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
