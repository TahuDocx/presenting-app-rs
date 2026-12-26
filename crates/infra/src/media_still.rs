//! presenting_infra::media_still -- One still picture of a video or an unusual picture format, by `FFmpeg`.
//! Layer: infra  Rank: 1 (depends only on core)
//! Invariant: read only; the picture comes back in memory, nothing is written to disk.

use std::path::Path;
use std::process::{Command, Stdio};

use presenting_core::error::{AppError, AppErrorCode, AppResult};

use crate::media_probe::get_ffmpeg_path;

/// Moment of the still in seconds: React's thumbnails use `#t=0.1`, because a first frame is often black.
const STILL_AT_SEC: &str = "0.1";

/// PNG of `file_path` shortly after its start, at most 1920 pixels wide. Blocks until `FFmpeg` ends.
///
/// # Errors
/// `MediaFailed` when `FFmpeg` is missing or finds no picture in the file.
pub fn read_media_still(file_path: &Path) -> AppResult<Vec<u8>> {
  // A picture or a very short clip has nothing at 0.1 s: take its first frame then.
  let first = still_at(file_path, STILL_AT_SEC)?;
  if !first.is_empty() {
    return Ok(first);
  }
  let start = still_at(file_path, "0")?;
  if start.is_empty() {
    return Err(failed(file_path, "no picture in the file"));
  }
  Ok(start)
}

fn failed(file_path: &Path, detail: &str) -> AppError {
  let message = format!("Could not read a picture from {}", file_path.display());
  AppError::new(AppErrorCode::MediaFailed, message).with_detail(detail.to_string())
}

/// PNG of the frame at `seconds`; empty when there is none.
fn still_at(file_path: &Path, seconds: &str) -> AppResult<Vec<u8>> {
  let mut command = Command::new(get_ffmpeg_path());
  command
    .args(["-nostdin", "-v", "error", "-ss", seconds, "-i"])
    .arg(file_path)
    .args(["-frames:v", "1", "-vf", "scale='min(1920,iw)':-1"])
    .args(["-f", "image2pipe", "-c:v", "png", "pipe:1"])
    .stdin(Stdio::null());
  #[cfg(windows)]
  {
    use std::os::windows::process::CommandExt;
    command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
  }
  let output = command
    .output()
    .map_err(|error| failed(file_path, &error.to_string()))?;
  if !output.status.success() && output.stdout.is_empty() && seconds == "0" {
    let detail = String::from_utf8_lossy(&output.stderr);
    return Err(failed(file_path, detail.trim()));
  }
  Ok(output.stdout)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
  use super::*;

  /// Writes a red test file of `seconds` with `FFmpeg`.
  fn sample(path: &Path, seconds: &str) {
    let mut command = Command::new(get_ffmpeg_path());
    let source = format!("color=c=red:s=160x90:r=25:d={seconds}");
    command.args(["-v", "error", "-y", "-f", "lavfi", "-i", &source]);
    let output = command.arg(path).output().expect("run ffmpeg");
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{error}");
  }

  #[test]
  fn still_of_a_clip_a_short_clip_and_a_webp() {
    let dir = tempfile::tempdir().unwrap();
    for (name, seconds) in [
      ("clip.mp4", "1"),
      ("short é.mp4", "0.04"),
      ("a b.webp", "0.04"),
    ] {
      let path = dir.path().join(name);
      sample(&path, seconds);
      let png = read_media_still(&path).expect(name);
      assert!(png.starts_with(b"\x89PNG"), "{name}");
    }
  }

  #[test]
  fn still_of_a_file_without_a_picture_is_an_error() {
    let dir = tempfile::tempdir().unwrap();
    let text = dir.path().join("notes.mp4");
    std::fs::write(&text, "not a video").unwrap();
    for path in [text, dir.path().join("missing.mp4")] {
      let error = read_media_still(&path).unwrap_err();
      assert_eq!(error.code, AppErrorCode::MediaFailed);
    }
  }
}
