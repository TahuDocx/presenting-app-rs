//! presenting_audio::decoder -- Reads a media file as stereo samples through `FFmpeg`.
//! Layer: audio  Rank: 1 (depends on queue and infra)
//! Invariant: dropping a decoder ends its `FFmpeg` process.

use std::io::{ErrorKind, Read};
use std::path::Path;
use std::process::{Child, ChildStdout, Command, Stdio};

use presenting_infra::media_probe::get_ffmpeg_path;

use crate::queue::CHANNELS;

/// Most bytes of one block: 85 ms at 48 kHz.
const BLOCK_BYTES: usize = 32 * 1024;
/// `FFmpeg` makes stereo from one channel at 0.707 of its level; browsers, and so React, use all of it.
const MONO_LEVEL: &str = r"volume=if(eq(nb_channels\,1)\,sqrt(2)\,1):precision=float";
/// Bytes of one stereo frame of `f32` samples.
const FRAME_BYTES: usize = CHANNELS * 4;

/// A running `FFmpeg` that writes samples.
pub struct Decoder {
  child: Child,
  output: ChildStdout,
  bytes: Vec<u8>, // read, but not yet a whole frame
}

impl Decoder {
  /// Start reading `path` at `seconds`, resampled to `rate`.
  ///
  /// # Errors
  /// Returns a text for the user when `FFmpeg` cannot be started.
  ///
  /// # Side Effects
  /// Starts a process.
  pub fn open(path: &Path, seconds: f64, rate: u32) -> Result<Self, String> {
    let mut command = Command::new(get_ffmpeg_path());
    command
      .args([
        "-nostdin",
        "-v",
        "quiet",
        "-ss",
        &format!("{seconds:.3}"),
        "-i",
      ])
      .arg(path)
      .args(["-map", "0:a:0", "-af", MONO_LEVEL, "-f", "f32le"])
      .args(["-ac", &CHANNELS.to_string(), "-ar", &rate.to_string()])
      .arg("pipe:1")
      .stdin(Stdio::null())
      .stderr(Stdio::null())
      .stdout(Stdio::piped());
    #[cfg(windows)]
    {
      use std::os::windows::process::CommandExt;
      command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let mut child = command.spawn().map_err(|error| {
      if error.kind() == ErrorKind::NotFound {
        "FFmpeg was not found. It is needed to play sound.".to_string()
      } else {
        format!("FFmpeg could not be started: {error}")
      }
    })?;
    let output = child.stdout.take().ok_or("FFmpeg has no output")?;
    Ok(Self {
      child,
      output,
      bytes: Vec::new(),
    })
  }

  /// The next samples, whole frames only; `None` at the end of the file. Waits for `FFmpeg`.
  pub fn next_block(&mut self) -> Option<Vec<f32>> {
    while self.bytes.len() < FRAME_BYTES {
      let old = self.bytes.len();
      self.bytes.resize(BLOCK_BYTES, 0);
      let count = self.output.read(&mut self.bytes[old..]).unwrap_or(0);
      self.bytes.truncate(old + count);
      if count == 0 {
        return None;
      }
    }
    let whole = self.bytes.len() - self.bytes.len() % FRAME_BYTES;
    let samples = self.bytes[..whole]
      .chunks_exact(4)
      .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
      .collect();
    self.bytes.drain(..whole);
    Some(samples)
  }
}

impl Drop for Decoder {
  fn drop(&mut self) {
    let _ = self.child.kill();
    let _ = self.child.wait();
  }
}
