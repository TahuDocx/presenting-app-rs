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

/// Keeps the sound at its place in the video when it begins later than the pictures. Comes after
/// `MONO_LEVEL`: this filter may already make stereo.
const IN_PLACE: &str = "aresample=async=1:first_pts=0";

/// The sound of a video, filled up with silence to the length of the video.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fill {
  /// Length of the video in seconds; `None` when nobody knows it, then nothing is filled up.
  pub length_sec: Option<f64>,
  /// False when the video has no sound: everything is silence.
  pub has_sound: bool,
}

/// A running `FFmpeg` that writes samples.
pub struct Decoder {
  child: Child,
  output: ChildStdout,
  bytes: Vec<u8>, // read, but not yet a whole frame
}

impl Decoder {
  /// Start reading `path` at `seconds`, resampled to `rate`; `fill` for the sound of a video.
  ///
  /// # Errors
  /// Returns a text for the user when `FFmpeg` cannot be started.
  ///
  /// # Side Effects
  /// Starts a process.
  pub fn open(path: &Path, seconds: f64, rate: u32, fill: Option<Fill>) -> Result<Self, String> {
    let mut command = Command::new(get_ffmpeg_path());
    command.args(["-nostdin", "-v", "quiet"]);
    if fill.is_some_and(|fill| !fill.has_sound) {
      command.args(["-f", "lavfi", "-i", "anullsrc"]);
    } else {
      command
        .args(["-ss", &format!("{seconds:.3}"), "-i"])
        .arg(path);
      let filter = match fill {
        Some(Fill {
          length_sec: Some(_),
          ..
        }) => format!("{MONO_LEVEL},{IN_PLACE},apad"),
        Some(_) => format!("{MONO_LEVEL},{IN_PLACE}"),
        None => MONO_LEVEL.to_string(),
      };
      command.args(["-map", "0:a:0", "-af", &filter]);
    }
    if let Some(length) = fill.and_then(|fill| fill.length_sec) {
      command.args(["-t", &format!("{:.3}", (length - seconds).max(0.0))]);
    }
    command
      .args(["-f", "f32le"])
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
