//! presenting_infra::video_reader -- Reads the pictures of a video file through `FFmpeg`.
//! Layer: infra  Rank: 1 (depends on core and media_probe)
//! Invariant: dropping a reader ends its `FFmpeg` process.

use std::io::{BufRead, BufReader, ErrorKind, Read};
use std::path::Path;
use std::process::{Child, ChildStdout, Command, Stdio};

use presenting_core::video::{VideoFrame, VideoInfo, VideoReader};

use crate::media_probe::get_ffmpeg_path;

/// Faster videos are thinned out to this rate.
const MAX_RATE: &str = "60";
/// Used when `FFmpeg` does not tell the rate.
const USUAL_RATE: f64 = 30.0;

/// A running `FFmpeg` that writes pictures.
pub struct FfmpegVideo {
  child: Child,
  output: BufReader<ChildStdout>,
  info: VideoInfo,
  first: Option<VideoFrame>, // read by `open`
}

impl FfmpegVideo {
  /// Start reading `path` at `start_sec`, at most `width` pixels wide.
  ///
  /// # Errors
  /// Returns a text for the user when `FFmpeg` cannot be started or finds no picture.
  ///
  /// # Side Effects
  /// Starts a process and waits for its first picture.
  pub fn open(path: &Path, start_sec: f64, width: u32, is_looping: bool) -> Result<Self, String> {
    // Square pixels, even sizes, never larger than the file.
    let scale = format!(
      "scale=w='max(2,trunc(min({width},iw*sar)/2)*2)':h='max(2,trunc(ow/dar/2)*2)':flags=bilinear"
    );
    let mut command = Command::new(get_ffmpeg_path());
    command.args(["-nostdin", "-hide_banner", "-nostats", "-v", "info"]);
    // Rounded down, so the picture at this place is not left out.
    let start_ms = (start_sec.max(0.0) * 1000.0 + 0.001).floor();
    command.args(["-ss", &format!("{:.3}", start_ms / 1000.0)]);
    if is_looping {
      command.args(["-stream_loop", "-1"]);
    }
    command
      .arg("-i")
      .arg(path)
      .args(["-map", "0:v:0", "-vf", &scale, "-fps_mode", "cfr"])
      .args(["-fpsmax", MAX_RATE, "-pix_fmt", "rgba"])
      .args(["-f", "image2pipe", "-c:v", "pam", "pipe:1"])
      .stdin(Stdio::null())
      .stdout(Stdio::piped())
      .stderr(Stdio::piped());
    #[cfg(windows)]
    {
      use std::os::windows::process::CommandExt;
      command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let mut child = command.spawn().map_err(|error| {
      if error.kind() == ErrorKind::NotFound {
        "FFmpeg was not found. It is needed to play video.".to_string()
      } else {
        format!("FFmpeg could not be started: {error}")
      }
    })?;
    let report = child.stderr.take().ok_or("FFmpeg has no report")?;
    let output = child.stdout.take().ok_or("FFmpeg has no output")?;
    let mut video = Self {
      child,
      output: BufReader::new(output),
      info: read_report(BufReader::new(report)),
      first: None,
    };
    video.first = video.read_frame();
    if video.first.is_none() {
      return Err("There is no picture in the file.".to_string());
    }
    Ok(video)
  }

  /// The next picture from the pipe: a text header with the size, then the pixels.
  fn read_frame(&mut self) -> Option<VideoFrame> {
    let (mut width, mut height) = (0, 0);
    let mut line = String::new();
    loop {
      line.clear();
      if self.output.read_line(&mut line).ok()? == 0 {
        return None;
      }
      match line.trim_end().split_once(' ') {
        Some(("WIDTH", value)) => width = value.parse().ok()?,
        Some(("HEIGHT", value)) => height = value.parse().ok()?,
        None if line.trim_end() == "ENDHDR" => break,
        _ => {}
      }
    }
    let size = width as usize * height as usize * 4;
    let mut rgba = Vec::with_capacity(size);
    let limit = u64::try_from(size).ok()?;
    let read = self.output.by_ref().take(limit).read_to_end(&mut rgba);
    (read.ok()? == size && size > 0).then_some(VideoFrame {
      width,
      height,
      rgba,
    })
  }
}

impl Drop for FfmpegVideo {
  fn drop(&mut self) {
    let _ = self.child.kill();
    let _ = self.child.wait();
  }
}

/// Reads the report up to the line about the pictures `FFmpeg` writes. Closing it there is safe:
/// `FFmpeg` drops the messages it cannot write.
fn read_report(report: impl BufRead) -> VideoInfo {
  let mut info = VideoInfo {
    frames_per_sec: USUAL_RATE,
    duration_sec: None,
  };
  let mut is_output = false;
  for line in report.split(b'\n').map_while(Result::ok) {
    let line = String::from_utf8_lossy(&line);
    is_output |= line.starts_with("Output #0");
    let line = line.trim_start();
    if !is_output {
      info.duration_sec = info.duration_sec.or_else(|| parse_duration(line));
    } else if line.starts_with("Stream #") {
      info.frames_per_sec = parse_rate(line).unwrap_or(USUAL_RATE);
      break;
    }
  }
  info
}

impl VideoReader for FfmpegVideo {
  fn info(&self) -> VideoInfo {
    self.info
  }

  fn next_frame(&mut self) -> Option<VideoFrame> {
    self.first.take().or_else(|| self.read_frame())
  }
}

/// Rate in a line such as `Stream #0:0: Video: pam, rgba, 640x360, q=2-31, 200 kb/s, 29.97 fps, 29.97 tbn`.
fn parse_rate(line: &str) -> Option<f64> {
  let (before, _) = line.split_once(" fps")?;
  let rate: f64 = before.rsplit(' ').next()?.parse().ok()?;
  (rate > 0.0).then_some(rate)
}

/// Seconds in a line such as `Duration: 00:01:02.50, start: 0.000000, bitrate: 12166 kb/s`.
fn parse_duration(line: &str) -> Option<f64> {
  let text = line.trim_start().strip_prefix("Duration: ")?;
  let mut seconds = 0.0;
  for part in text.split(',').next()?.split(':') {
    seconds = seconds * 60.0 + part.parse::<f64>().ok()?;
  }
  Some(seconds)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
  use std::process::Command;

  use super::*;
  use crate::media_probe::get_ffmpeg_path;

  /// Writes a test file with `FFmpeg`: 12 red pictures, then 12 blue ones, 25 fps.
  fn sample(path: &Path, size: &str) {
    let source = format!(
      "color=c=red:s={size}:r=25:d=0.48[a];color=c=blue:s={size}:r=25:d=0.48[b];[a][b]concat"
    );
    let mut command = Command::new(get_ffmpeg_path());
    command.args([
      "-nostdin",
      "-v",
      "error",
      "-y",
      "-filter_complex",
      &source,
      "-pix_fmt",
      "yuv420p",
    ]);
    let output = command.arg(path).output().expect("run ffmpeg");
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{error}");
  }

  /// `r` or `b` for each picture, up to `limit`.
  fn colors(reader: &mut FfmpegVideo, limit: usize) -> String {
    let frames = std::iter::from_fn(|| reader.next_frame()).take(limit);
    let color = |frame: VideoFrame| {
      assert_eq!(frame.rgba.len(), (frame.width * frame.height * 4) as usize);
      let red = frame.rgba[0] > 200 && frame.rgba[2] < 50;
      let blue = frame.rgba[2] > 200 && frame.rgba[0] < 50;
      assert!(red != blue, "{:?}", &frame.rgba[..4]);
      if red { 'r' } else { 'b' }
    };
    frames.map(color).collect()
  }

  fn runs(red: usize, blue: usize) -> String {
    "r".repeat(red) + &"b".repeat(blue)
  }

  #[test]
  fn video_gives_every_picture_once_or_in_a_loop() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a clip é.mp4");
    sample(&path, "160x90");
    let open = |start, width, looping| FfmpegVideo::open(&path, start, width, looping).unwrap();

    let mut once = open(0.0, 640, false);
    let info = once.info();
    assert_eq!(info.frames_per_sec, 25.0);
    assert!((info.duration_sec.unwrap() - 0.96).abs() < 0.05, "{info:?}");
    assert_eq!(colors(&mut once, 100), runs(12, 12));
    assert!(once.next_frame().is_none());

    let two_and_a_half = runs(12, 12).repeat(2) + &runs(12, 1);
    assert_eq!(colors(&mut open(0.0, 640, true), 61), two_and_a_half);
    // From the middle: the rest, then the whole clip again.
    let from_middle = "b".repeat(4) + &runs(12, 12);
    assert_eq!(colors(&mut open(0.8, 640, true), 28), from_middle);

    let small = open(0.0, 64, false).next_frame().unwrap();
    assert_eq!((small.width, small.height), (64, 36));
    let whole = open(0.0, 640, false).next_frame().unwrap();
    assert_eq!((whole.width, whole.height), (160, 90), "never made larger");
  }

  #[test]
  fn video_in_portrait_keeps_its_shape() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tall.mp4");
    sample(&path, "90x160");
    let frame = FfmpegVideo::open(&path, 0.0, 46, false)
      .unwrap()
      .next_frame();
    let frame = frame.unwrap();
    assert_eq!((frame.width, frame.height), (46, 80));
  }

  #[test]
  fn video_that_cannot_be_read_is_an_error() {
    let dir = tempfile::tempdir().unwrap();
    let text = dir.path().join("notes.mp4");
    std::fs::write(&text, "not a video").unwrap();
    for path in [text, dir.path().join("missing.mp4")] {
      let error = FfmpegVideo::open(&path, 0.0, 640, false).err().unwrap();
      assert!(error.contains("no picture"), "{error}");
    }
  }

  #[test]
  fn video_reads_the_report_of_ffmpeg() {
    let line = |rate: &str| {
      format!("  Stream #0:0(und): Video: pam, rgba(pc), 640x360, q=2-31, 200 kb/s, {rate}, 30 tbn")
    };
    assert_eq!(parse_rate(&line("29.97 fps")), Some(29.97));
    assert_eq!(parse_rate(&line("60 fps")), Some(60.0));
    assert_eq!(parse_rate(&line("0 fps")), None);
    assert_eq!(parse_rate("  Stream #0:0: Video: pam"), None);
    let line = "  Duration: 01:01:02.50, start: 0.000000, bitrate: 12166 kb/s";
    assert_eq!(parse_duration(line), Some(3662.5));
    assert_eq!(parse_duration("  Duration: N/A, bitrate: N/A"), None);
  }
}
