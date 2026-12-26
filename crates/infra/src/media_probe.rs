//! infra::media_probe -- Pure media kind inference, codec classification, transcode args, and progress parsing.
//! Layer: infra  Rank: 1 (depends only on core)
//! Invariant: Pure functions with no process spawning or filesystem I/O; matches React `ffmpeg.ts` behavior and warning strings.

use std::ffi::OsStr;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use presenting_core::error::{AppError, AppErrorCode, AppResult};
use presenting_core::js_text::js_trim;
use presenting_core::media::{MediaCodecStatus, MediaKind};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// React `{ codecStatus, codecWarning? }`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodecClassification {
  /// Whether the media plays natively or requires transcoding.
  pub codec_status: MediaCodecStatus,
  /// Human-readable warning explaining why transcoding is recommended.
  pub codec_warning: Option<String>,
}

const IMAGE_EXTENSIONS: &[&str] = &["png", "jpg", "jpeg", "webp", "gif", "svg", "bmp", "avif"];
const AUDIO_EXTENSIONS: &[&str] = &["mp3", "wav", "ogg", "aac", "m4a", "flac"];

const NATIVE_VIDEO_CODECS: &[&str] = &["h264", "vp8", "vp9", "av1", "theora"];
const NATIVE_AUDIO_CODECS: &[&str] = &[
  "aac",
  "mp3",
  "opus",
  "vorbis",
  "flac",
  "pcm_s16le",
  "pcm_f32le",
];
const NEEDS_TRANSCODE_CONTAINERS: &[&str] = &[".mov", ".mkv", ".avi", ".wmv"];

/// Infer broad media kind (`Image`, `Video`, or `Audio`) from a file path's extension.
#[must_use]
pub fn infer_media_kind_from_path(file_path: &Path) -> MediaKind {
  let Some(ext) = file_path
    .extension()
    .and_then(|value| value.to_str())
    .map(str::to_lowercase)
  else {
    return MediaKind::Video;
  };
  if IMAGE_EXTENSIONS.contains(&ext.as_str()) {
    return MediaKind::Image;
  }
  if AUDIO_EXTENSIONS.contains(&ext.as_str()) {
    return MediaKind::Audio;
  }
  MediaKind::Video
}

/// Classify whether a probed media file plays natively or needs H.264/AAC MP4 transcoding.
#[must_use]
pub fn classify_media_codec(
  kind: MediaKind,
  ext: &str,
  video_codec: Option<&str>,
  audio_codec: Option<&str>,
  container: Option<&str>,
) -> CodecClassification {
  let normalized_ext = ext.to_lowercase();
  let normalized_v = video_codec
    .map(|value| js_trim(&value.to_lowercase()).to_string())
    .filter(|value| !value.is_empty());
  let normalized_a = audio_codec
    .map(|value| js_trim(&value.to_lowercase()).to_string())
    .filter(|value| !value.is_empty());

  if kind == MediaKind::Image {
    if matches!(normalized_ext.as_str(), ".heic" | ".tif" | ".tiff") {
      return CodecClassification {
        codec_status: MediaCodecStatus::NeedsTranscode,
        codec_warning: Some(format!(
          "{} image format is not supported in Chromium",
          normalized_ext.to_uppercase()
        )),
      };
    }
    return CodecClassification {
      codec_status: MediaCodecStatus::Native,
      codec_warning: None,
    };
  }

  if kind == MediaKind::Audio {
    if let Some(audio) = normalized_a.as_deref()
      && !NATIVE_AUDIO_CODECS.contains(&audio)
      && audio != "pcm_s24le"
    {
      return CodecClassification {
        codec_status: MediaCodecStatus::NeedsTranscode,
        codec_warning: Some(format!("Audio codec \"{audio}\" may not play natively")),
      };
    }
    return CodecClassification {
      codec_status: MediaCodecStatus::Native,
      codec_warning: None,
    };
  }

  if NEEDS_TRANSCODE_CONTAINERS.contains(&normalized_ext.as_str()) {
    let ext_upper = normalized_ext.to_uppercase();
    let codec_label = match normalized_v.as_deref() {
      Some(video) => format!("{ext_upper} ({video})"),
      None => ext_upper,
    };
    return CodecClassification {
      codec_status: MediaCodecStatus::NeedsTranscode,
      codec_warning: Some(format!(
        "{codec_label} container may require transcoding to H.264 MP4"
      )),
    };
  }

  if let Some(video) = normalized_v.as_deref()
    && !NATIVE_VIDEO_CODECS.contains(&video)
  {
    return CodecClassification {
      codec_status: MediaCodecStatus::NeedsTranscode,
      codec_warning: Some(format!(
        "Video codec \"{video}\" is not universally native; transcode to H.264 MP4"
      )),
    };
  }

  if let Some(audio) = normalized_a.as_deref()
    && !NATIVE_AUDIO_CODECS.contains(&audio)
  {
    return CodecClassification {
      codec_status: MediaCodecStatus::NeedsTranscode,
      codec_warning: Some(format!(
        "Audio codec \"{audio}\" should be transcoded to AAC"
      )),
    };
  }

  if let Some(fmt) = container
    && fmt.to_lowercase().contains("matroska")
    && normalized_ext != ".webm"
  {
    return CodecClassification {
      codec_status: MediaCodecStatus::NeedsTranscode,
      codec_warning: Some("Matroska container should be transcoded to MP4".to_string()),
    };
  }

  CodecClassification {
    codec_status: MediaCodecStatus::Native,
    codec_warning: None,
  }
}

/// Build deterministic H.264 / AAC MP4 FFmpeg transcoding CLI arguments.
#[must_use]
pub fn build_transcode_to_mp4_args(input_path: &str, temp_output_path: &str) -> Vec<String> {
  [
    "-y",
    "-i",
    input_path,
    "-c:v",
    "libx264",
    "-preset",
    "veryfast",
    "-crf",
    "20",
    "-pix_fmt",
    "yuv420p",
    "-c:a",
    "aac",
    "-b:a",
    "192k",
    "-movflags",
    "+faststart",
    "-progress",
    "pipe:1",
    "-nostats",
    temp_output_path,
  ]
  .into_iter()
  .map(String::from)
  .collect()
}

/// Parse elapsed seconds from an FFmpeg `-progress` `out_time_us=` or `out_time_ms=` line.
#[must_use]
pub fn parse_out_time_seconds(line: &str) -> Option<f64> {
  let raw = line
    .strip_prefix("out_time_us=")
    .or_else(|| line.strip_prefix("out_time_ms="))?;
  let text = js_trim(raw);
  let value: f64 = if text.is_empty() {
    0.0
  } else {
    text.parse().ok()?
  };
  if value.is_finite() && value >= 0.0 {
    Some(value / 1_000_000.0)
  } else {
    None
  }
}

/// One trimmed ffmpeg `-progress` line -> percent to report (React lines 416-429).
#[must_use]
pub fn progress_percent_from_line(line: &str, duration_sec: Option<f64>) -> Option<u8> {
  if let (Some(elapsed_sec), Some(duration)) = (parse_out_time_seconds(line), duration_sec)
    && duration > 0.0
  {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let pct = ((elapsed_sec / duration) * 100.0).round().clamp(0.0, 99.0) as u8;
    return Some(pct);
  }
  if line == "progress=end" {
    return Some(99);
  }
  None
}

/// Probed media metadata matching React's `MediaProbeMetadata`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaProbeMetadata {
  /// Broad media category.
  pub kind: MediaKind,
  /// File size in bytes.
  pub size_bytes: u64,
  /// Duration in seconds when reported by ffprobe.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub duration_sec: Option<f64>,
  /// Pixel width of the video or image stream.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub width: Option<u32>,
  /// Pixel height of the video or image stream.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub height: Option<u32>,
  /// Video codec name reported by ffprobe.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub video_codec: Option<String>,
  /// Audio codec name reported by ffprobe.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub audio_codec: Option<String>,
  /// Container `format_name` reported by ffprobe.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub container: Option<String>,
  /// Whether the media plays natively or requires transcoding.
  pub codec_status: MediaCodecStatus,
  /// Human-readable warning explaining why transcoding is recommended.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub codec_warning: Option<String>,
}

/// `env_value` if non-empty, else `<exe_dir>/<name><EXE_SUFFIX>` if that file exists, else
/// the bare `<name><EXE_SUFFIX>` (found on PATH at spawn time).
#[must_use]
pub fn resolve_tool_path(name: &str, env_value: Option<&str>, exe_dir: Option<&Path>) -> PathBuf {
  if let Some(value) = env_value
    && !value.trim().is_empty()
  {
    return PathBuf::from(value);
  }
  let file_name = format!("{name}{}", std::env::consts::EXE_SUFFIX);
  if let Some(dir) = exe_dir {
    let candidate = dir.join(&file_name);
    if candidate.is_file() {
      return candidate;
    }
  }
  PathBuf::from(file_name)
}

/// `resolve_tool_path("ffmpeg", env PRESENTING_FFMPEG, dir of current_exe)`.
#[must_use]
pub fn get_ffmpeg_path() -> PathBuf {
  let env_value = std::env::var("PRESENTING_FFMPEG").ok();
  let exe_dir = std::env::current_exe()
    .ok()
    .and_then(|path| path.parent().map(Path::to_path_buf));
  resolve_tool_path("ffmpeg", env_value.as_deref(), exe_dir.as_deref())
}

/// Same with `"ffprobe"` and env `PRESENTING_FFPROBE`.
#[must_use]
pub fn get_ffprobe_path() -> PathBuf {
  let env_value = std::env::var("PRESENTING_FFPROBE").ok();
  let exe_dir = std::env::current_exe()
    .ok()
    .and_then(|path| path.parent().map(Path::to_path_buf));
  resolve_tool_path("ffprobe", env_value.as_deref(), exe_dir.as_deref())
}

fn parse_finite_number(raw: Option<&Value>) -> Option<f64> {
  match raw? {
    Value::Number(num) => num.as_f64().filter(|value| value.is_finite()),
    Value::String(text) => {
      let trimmed = js_trim(text);
      if trimmed.is_empty() {
        return None;
      }
      trimmed
        .parse::<f64>()
        .ok()
        .filter(|value| value.is_finite())
    }
    _ => None,
  }
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn parse_dimension(raw: Option<&Value>) -> Option<u32> {
  let value = parse_finite_number(raw)?;
  if value < 0.0 || value > f64::from(u32::MAX) {
    return None;
  }
  Some(value as u32)
}

fn run_ffprobe(args: &[&OsStr]) -> Option<String> {
  let mut cmd = Command::new(get_ffprobe_path());
  cmd.args(args);
  #[cfg(windows)]
  {
    use std::os::windows::process::CommandExt;
    cmd.creation_flags(0x0800_0000);
  }
  let output = cmd.output().ok()?;
  if !output.status.success() {
    return None;
  }
  String::from_utf8(output.stdout).ok()
}

/// Metadata from ffprobe JSON stdout (React lines 256-284); `None` when the JSON does not parse.
#[must_use]
pub fn metadata_from_ffprobe_json(
  stdout: &str,
  ext: &str,
  base_kind: MediaKind,
  size_bytes: u64,
) -> Option<MediaProbeMetadata> {
  let parsed: Value = serde_json::from_str(stdout).ok()?;
  let streams = parsed
    .get("streams")
    .and_then(Value::as_array)
    .map_or(&[][..], Vec::as_slice);
  let video_stream = streams
    .iter()
    .find(|stream| stream.get("codec_type").and_then(Value::as_str) == Some("video"));
  let audio_stream = streams
    .iter()
    .find(|stream| stream.get("codec_type").and_then(Value::as_str) == Some("audio"));

  let kind = if video_stream.is_some() {
    MediaKind::Video
  } else if audio_stream.is_some() {
    MediaKind::Audio
  } else {
    base_kind
  };

  let format_obj = parsed.get("format");
  let duration_sec = parse_finite_number(format_obj.and_then(|fmt| fmt.get("duration")))
    .or_else(|| parse_finite_number(video_stream.and_then(|stream| stream.get("duration"))))
    .or_else(|| parse_finite_number(audio_stream.and_then(|stream| stream.get("duration"))));
  let video_codec = video_stream
    .and_then(|stream| stream.get("codec_name"))
    .and_then(Value::as_str)
    .map(String::from);
  let audio_codec = audio_stream
    .and_then(|stream| stream.get("codec_name"))
    .and_then(Value::as_str)
    .map(String::from);
  let container = format_obj
    .and_then(|fmt| fmt.get("format_name"))
    .and_then(Value::as_str)
    .map(String::from);
  let classification = classify_media_codec(
    kind,
    ext,
    video_codec.as_deref(),
    audio_codec.as_deref(),
    container.as_deref(),
  );

  Some(MediaProbeMetadata {
    kind,
    size_bytes,
    duration_sec,
    width: parse_dimension(video_stream.and_then(|stream| stream.get("width"))),
    height: parse_dimension(video_stream.and_then(|stream| stream.get("height"))),
    video_codec,
    audio_codec,
    container,
    codec_status: classification.codec_status,
    codec_warning: classification.codec_warning,
  })
}

/// Probe a local media file with `ffprobe` for dimensions, duration, codecs, and compatibility.
///
/// # Errors
/// Returns `AppErrorCode::NotFound` if `file_path` does not exist or cannot be stat'd.
pub fn probe_media_file(file_path: &Path) -> AppResult<MediaProbeMetadata> {
  let resolved_path = std::path::absolute(file_path).unwrap_or_else(|_| file_path.to_path_buf());
  let stats = std::fs::metadata(&resolved_path).map_err(|err| {
    AppError::new(
      AppErrorCode::NotFound,
      format!("Media file not found: {}", resolved_path.display()),
    )
    .with_detail(err.to_string())
  })?;
  let size_bytes = stats.len();
  let ext = resolved_path
    .extension()
    .and_then(|value| value.to_str())
    .map(|value| format!(".{}", value.to_lowercase()))
    .unwrap_or_default();
  let base_kind = infer_media_kind_from_path(&resolved_path);

  if base_kind == MediaKind::Image && IMAGE_EXTENSIONS.contains(&ext.trim_start_matches('.')) {
    let classification = classify_media_codec(MediaKind::Image, &ext, None, None, None);
    let args = [
      OsStr::new("-v"),
      OsStr::new("quiet"),
      OsStr::new("-print_format"),
      OsStr::new("json"),
      OsStr::new("-show_streams"),
      resolved_path.as_os_str(),
    ];
    let (width, height) = run_ffprobe(&args)
      .and_then(|stdout| serde_json::from_str::<Value>(&stdout).ok())
      .and_then(|parsed| {
        let first = parsed.get("streams")?.as_array()?.first()?;
        Some((
          parse_dimension(first.get("width")),
          parse_dimension(first.get("height")),
        ))
      })
      .unwrap_or((None, None));
    return Ok(MediaProbeMetadata {
      kind: MediaKind::Image,
      size_bytes,
      duration_sec: None,
      width,
      height,
      video_codec: None,
      audio_codec: None,
      container: None,
      codec_status: classification.codec_status,
      codec_warning: classification.codec_warning,
    });
  }

  let args = [
    OsStr::new("-v"),
    OsStr::new("quiet"),
    OsStr::new("-print_format"),
    OsStr::new("json"),
    OsStr::new("-show_format"),
    OsStr::new("-show_streams"),
    resolved_path.as_os_str(),
  ];
  if let Some(stdout) = run_ffprobe(&args)
    && let Some(meta) = metadata_from_ffprobe_json(&stdout, &ext, base_kind, size_bytes)
  {
    return Ok(meta);
  }

  let needs_transcode = NEEDS_TRANSCODE_CONTAINERS.contains(&ext.as_str());
  Ok(MediaProbeMetadata {
    kind: base_kind,
    size_bytes,
    duration_sec: None,
    width: None,
    height: None,
    video_codec: None,
    audio_codec: None,
    container: None,
    codec_status: if needs_transcode {
      MediaCodecStatus::NeedsTranscode
    } else {
      MediaCodecStatus::Unknown
    },
    codec_warning: if needs_transcode {
      Some(format!(
        "{} file requires MP4 transcode",
        ext.to_uppercase()
      ))
    } else {
      None
    },
  })
}

/// React `TranscodeToMp4Options`; `cancel` replaces `AbortSignal`.
#[derive(Default)]
pub struct TranscodeOptions<'a> {
  /// Optional known media duration in seconds used for progress percentages.
  pub duration_sec: Option<f64>,
  /// Optional cancellation flag checked while FFmpeg runs.
  pub cancel: Option<&'a AtomicBool>,
  /// Optional callback invoked with progress percentages `0..=99` and `100` on completion.
  pub on_progress: Option<&'a mut dyn FnMut(u8)>,
}

/// `<dir>/<stem>.tmp.<pid>.<now_ms>.mp4` (React `createTempTranscodePath`).
#[must_use]
pub fn create_temp_transcode_path(output_path: &Path, pid: u32, now_ms: u128) -> PathBuf {
  let dir = output_path.parent().unwrap_or_else(|| Path::new(""));
  let stem = output_path
    .file_stem()
    .map(|value| value.to_string_lossy().into_owned())
    .unwrap_or_default();
  dir.join(format!("{stem}.tmp.{pid}.{now_ms}.mp4"))
}

fn cleanup_file_quietly(target_path: &Path) {
  let _ = std::fs::remove_file(target_path);
}

fn is_cancelled(cancel: Option<&AtomicBool>) -> bool {
  cancel.is_some_and(|flag| flag.load(Ordering::Acquire))
}

fn append_stderr_tail(buffer: &mut String, chunk: &str, max_chars: usize) {
  buffer.push_str(chunk);
  let char_count = buffer.chars().count();
  if char_count > max_chars {
    let drop_chars = char_count - max_chars;
    if let Some((byte_idx, _)) = buffer.char_indices().nth(drop_chars) {
      buffer.drain(..byte_idx);
    }
  }
}

/// Blocks until ffmpeg ends, fails, or `cancel` turns true.
///
/// # Errors
/// Returns `AppErrorCode::MediaFailed` if cancelled, FFmpeg cannot be launched, or FFmpeg exits
/// non-zero, and `AppErrorCode::IoError` if creating the output directory or renaming the temp
/// file fails.
pub fn transcode_media_to_mp4(
  input_path: &Path,
  output_path: &Path,
  options: TranscodeOptions<'_>,
) -> AppResult<()> {
  if is_cancelled(options.cancel) {
    return Err(AppError::new(
      AppErrorCode::MediaFailed,
      "Transcode was cancelled.",
    ));
  }

  let resolved_input = std::path::absolute(input_path).unwrap_or_else(|_| input_path.to_path_buf());
  let resolved_output =
    std::path::absolute(output_path).unwrap_or_else(|_| output_path.to_path_buf());
  if let Some(parent) = resolved_output.parent() {
    std::fs::create_dir_all(parent).map_err(|err| {
      AppError::new(
        AppErrorCode::IoError,
        format!("Failed to create output directory: {}", parent.display()),
      )
      .with_detail(err.to_string())
    })?;
  }

  let now_ms = SystemTime::now()
    .duration_since(UNIX_EPOCH)
    .map_or(0, |duration| duration.as_millis());
  let temp_output = create_temp_transcode_path(&resolved_output, std::process::id(), now_ms);
  let args = build_transcode_to_mp4_args(
    &resolved_input.to_string_lossy(),
    &temp_output.to_string_lossy(),
  );

  let mut cmd = Command::new(get_ffmpeg_path());
  cmd
    .args(&args)
    .stdin(Stdio::null())
    .stdout(Stdio::piped())
    .stderr(Stdio::piped());
  #[cfg(windows)]
  {
    use std::os::windows::process::CommandExt;
    cmd.creation_flags(0x0800_0000);
  }

  let mut child = cmd.spawn().map_err(|err| {
    cleanup_file_quietly(&temp_output);
    AppError::new(
      AppErrorCode::MediaFailed,
      "Failed to launch bundled FFmpeg process.",
    )
    .with_detail(err.to_string())
  })?;

  let stdout = child.stdout.take();
  let stderr = child.stderr.take();
  let (tx, rx) = mpsc::channel::<String>();

  let stdout_handle = std::thread::spawn(move || {
    if let Some(stdout) = stdout {
      let reader = BufReader::new(stdout);
      for line in reader.lines().map_while(Result::ok) {
        if tx.send(line).is_err() {
          break;
        }
      }
    }
  });

  let stderr_handle = std::thread::spawn(move || {
    let mut collected = String::new();
    if let Some(mut reader) = stderr {
      let mut buf = [0u8; 4096];
      while let Ok(read) = reader.read(&mut buf) {
        if read == 0 {
          break;
        }
        let chunk = String::from_utf8_lossy(&buf[..read]);
        append_stderr_tail(&mut collected, &chunk, 4096);
      }
    }
    collected
  });

  let duration_sec = options.duration_sec;
  let cancel = options.cancel;
  let mut on_progress = options.on_progress;
  let mut handle_line = |raw_line: &str| {
    if let Some(pct) = progress_percent_from_line(js_trim(raw_line), duration_sec)
      && let Some(cb) = on_progress.as_mut()
    {
      cb(pct);
    }
  };

  let exit_status = loop {
    match rx.recv_timeout(Duration::from_millis(50)) {
      Ok(line) => handle_line(&line),
      Err(mpsc::RecvTimeoutError::Timeout | mpsc::RecvTimeoutError::Disconnected) => {}
    }

    if is_cancelled(cancel) {
      let _ = child.kill();
      let _ = child.wait();
      let _ = stdout_handle.join();
      let _ = stderr_handle.join();
      cleanup_file_quietly(&temp_output);
      return Err(AppError::new(
        AppErrorCode::MediaFailed,
        "Transcode was cancelled.",
      ));
    }

    match child.try_wait() {
      Ok(Some(status)) => break status,
      Ok(None) => {}
      Err(err) => {
        let _ = child.kill();
        let _ = child.wait();
        let _ = stdout_handle.join();
        let _ = stderr_handle.join();
        cleanup_file_quietly(&temp_output);
        return Err(
          AppError::new(
            AppErrorCode::MediaFailed,
            "Failed while waiting for FFmpeg process.",
          )
          .with_detail(err.to_string()),
        );
      }
    }
  };

  let _ = stdout_handle.join();
  while let Ok(line) = rx.try_recv() {
    handle_line(&line);
  }
  let stderr_tail = stderr_handle.join().unwrap_or_default();

  if is_cancelled(cancel) {
    cleanup_file_quietly(&temp_output);
    return Err(AppError::new(
      AppErrorCode::MediaFailed,
      "Transcode was cancelled.",
    ));
  }

  if !exit_status.success() {
    cleanup_file_quietly(&temp_output);
    let code_text = exit_status
      .code()
      .map_or_else(|| "unknown".to_string(), |code| code.to_string());
    let mut err = AppError::new(
      AppErrorCode::MediaFailed,
      format!("FFmpeg exited with code {code_text}"),
    );
    let trimmed = js_trim(&stderr_tail);
    if !trimmed.is_empty() {
      err = err.with_detail(trimmed.to_string());
    }
    return Err(err);
  }

  std::fs::rename(&temp_output, &resolved_output).map_err(|err| {
    cleanup_file_quietly(&temp_output);
    AppError::new(
      AppErrorCode::IoError,
      "Failed to finalize transcoded MP4 file.",
    )
    .with_detail(err.to_string())
  })?;

  if let Some(cb) = on_progress.as_mut() {
    cb(100);
  }

  Ok(())
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
  use std::env::consts::EXE_SUFFIX;
  use std::fs;
  use std::path::{Path, PathBuf};
  use std::process::Command;
  use std::sync::atomic::{AtomicBool, Ordering};
  use std::time::Duration;

  use presenting_core::error::AppErrorCode;
  use presenting_core::media::{MediaCodecStatus, MediaKind};

  use super::{
    CodecClassification, TranscodeOptions, build_transcode_to_mp4_args, classify_media_codec,
    create_temp_transcode_path, get_ffmpeg_path, infer_media_kind_from_path,
    metadata_from_ffprobe_json, parse_out_time_seconds, probe_media_file,
    progress_percent_from_line, resolve_tool_path, transcode_media_to_mp4,
  };

  #[test]
  fn trimi_probe_codec() {
    use super::parse_finite_number;
    let v = |c: &str| classify_media_codec(MediaKind::Video, ".mp4", Some(c), None, None);
    for c in ["\u{feff}h264", "h264\u{feff}", "\u{feff}"] {
      assert_eq!(v(c).codec_status, MediaCodecStatus::Native);
    }
    let r = v("\u{85}h264");
    assert_eq!(r.codec_status, MediaCodecStatus::NeedsTranscode);
    assert_eq!(
      r.codec_warning,
      Some(
        "Video codec \"\u{85}h264\" is not universally native; transcode to H.264 MP4".to_string()
      )
    );
    let a = |c: &str| classify_media_codec(MediaKind::Audio, ".mp3", None, Some(c), None);
    assert_eq!(a("\u{feff}aac").codec_status, MediaCodecStatus::Native);
    let r = a("\u{85}aac");
    assert_eq!(r.codec_status, MediaCodecStatus::NeedsTranscode);
    assert_eq!(
      r.codec_warning,
      Some("Audio codec \"\u{85}aac\" may not play natively".to_string())
    );
    let n = |t: &str| parse_finite_number(Some(&serde_json::json!(t)));
    assert_eq!(n("\u{feff}12"), Some(12.0));
    assert_eq!(n("\u{85}12"), None);
    assert_eq!(n("12\u{85}"), None);
    assert_eq!(n("\u{feff}"), None);
  }

  #[test]
  fn trimi_probe_out_time() {
    assert_eq!(
      parse_out_time_seconds("out_time_us=\u{feff}5000000"),
      Some(5.0)
    );
    assert_eq!(parse_out_time_seconds("out_time_us=\u{85}5000000"), None);
    assert_eq!(parse_out_time_seconds("out_time_us=5000000\u{85}"), None);
  }

  #[test]
  fn codec_classify_cases() {
    let n = || CodecClassification {
      codec_status: MediaCodecStatus::Native,
      codec_warning: None,
    };
    let t = |msg: &str| CodecClassification {
      codec_status: MediaCodecStatus::NeedsTranscode,
      codec_warning: Some(msg.to_string()),
    };

    assert_eq!(
      classify_media_codec(MediaKind::Image, ".png", None, None, None),
      n()
    );
    assert_eq!(
      classify_media_codec(MediaKind::Image, ".HEIC", None, None, None),
      t(".HEIC image format is not supported in Chromium")
    );
    assert_eq!(
      classify_media_codec(MediaKind::Image, ".tif", None, None, None),
      t(".TIF image format is not supported in Chromium")
    );
    assert_eq!(
      classify_media_codec(MediaKind::Audio, ".mp3", None, Some("mp3"), Some("mp3")),
      n()
    );
    assert_eq!(
      classify_media_codec(MediaKind::Audio, ".wav", None, Some("pcm_s24le"), None),
      n()
    );
    assert_eq!(
      classify_media_codec(MediaKind::Audio, ".wma", None, Some("wmav2"), None),
      t("Audio codec \"wmav2\" may not play natively")
    );
    assert_eq!(
      classify_media_codec(
        MediaKind::Video,
        ".mp4",
        Some("h264"),
        Some("aac"),
        Some("mov,mp4,m4a,3gp,3g2,mj2"),
      ),
      n()
    );
    assert_eq!(
      classify_media_codec(
        MediaKind::Video,
        ".webm",
        Some("vp9"),
        Some("opus"),
        Some("matroska,webm"),
      ),
      n()
    );
    assert_eq!(
      classify_media_codec(
        MediaKind::Video,
        ".mov",
        Some("prores"),
        Some("pcm_s16le"),
        Some("mov,mp4,m4a"),
      ),
      t(".MOV (prores) container may require transcoding to H.264 MP4")
    );
    assert_eq!(
      classify_media_codec(MediaKind::Video, ".mov", None, None, None),
      t(".MOV container may require transcoding to H.264 MP4")
    );
    assert_eq!(
      classify_media_codec(
        MediaKind::Video,
        ".mp4",
        Some("hevc"),
        Some("aac"),
        Some("mov,mp4,m4a"),
      ),
      t("Video codec \"hevc\" is not universally native; transcode to H.264 MP4")
    );
    assert_eq!(
      classify_media_codec(
        MediaKind::Video,
        ".mkv",
        Some("h264"),
        Some("aac"),
        Some("matroska,webm"),
      ),
      t(".MKV (h264) container may require transcoding to H.264 MP4")
    );
    assert_eq!(
      classify_media_codec(MediaKind::Video, ".mp4", Some(" H264 "), Some("ac3"), None),
      t("Audio codec \"ac3\" should be transcoded to AAC")
    );
    assert_eq!(
      classify_media_codec(
        MediaKind::Video,
        ".mp4",
        Some("h264"),
        Some("aac"),
        Some("Matroska"),
      ),
      t("Matroska container should be transcoded to MP4")
    );
    assert_eq!(
      classify_media_codec(
        MediaKind::Video,
        ".webm",
        Some("vp8"),
        None,
        Some("matroska,webm"),
      ),
      n()
    );
    assert_eq!(
      classify_media_codec(
        MediaKind::Video,
        ".mp4",
        Some("h264"),
        Some("pcm_s24le"),
        None,
      ),
      t("Audio codec \"pcm_s24le\" should be transcoded to AAC")
    );
  }

  #[test]
  fn codec_infer_kind() {
    assert_eq!(
      infer_media_kind_from_path(Path::new("a.PNG")),
      MediaKind::Image
    );
    assert_eq!(
      infer_media_kind_from_path(Path::new("b.Mp3")),
      MediaKind::Audio
    );
    assert_eq!(
      infer_media_kind_from_path(Path::new("c.mkv")),
      MediaKind::Video
    );
    assert_eq!(
      infer_media_kind_from_path(Path::new("d.txt")),
      MediaKind::Video
    );
    assert_eq!(
      infer_media_kind_from_path(Path::new("noext")),
      MediaKind::Video
    );
    assert_eq!(
      infer_media_kind_from_path(Path::new("dir.png/file")),
      MediaKind::Video
    );
    assert_eq!(
      infer_media_kind_from_path(Path::new(".png")),
      MediaKind::Video
    );
    assert_eq!(
      infer_media_kind_from_path(Path::new("x.tar.gz")),
      MediaKind::Video
    );
    assert_eq!(
      infer_media_kind_from_path(Path::new(r"C:\m\a.JPEG")),
      MediaKind::Image
    );
  }

  #[test]
  fn codec_transcode_args() {
    assert_eq!(
      build_transcode_to_mp4_args("/in/clip.mov", "/out/clip.tmp.mp4"),
      vec![
        "-y",
        "-i",
        "/in/clip.mov",
        "-c:v",
        "libx264",
        "-preset",
        "veryfast",
        "-crf",
        "20",
        "-pix_fmt",
        "yuv420p",
        "-c:a",
        "aac",
        "-b:a",
        "192k",
        "-movflags",
        "+faststart",
        "-progress",
        "pipe:1",
        "-nostats",
        "/out/clip.tmp.mp4",
      ]
    );
  }

  #[test]
  fn outempty_progress_lines() {
    assert_eq!(parse_out_time_seconds("out_time_us="), Some(0.0));
    assert_eq!(parse_out_time_seconds("out_time_us=  "), Some(0.0));
    assert_eq!(parse_out_time_seconds("out_time_ms="), Some(0.0));
    assert_eq!(parse_out_time_seconds("out_time_us=N/A"), None);
    assert_eq!(
      progress_percent_from_line("out_time_us=", Some(10.0)),
      Some(0)
    );
    assert_eq!(progress_percent_from_line("out_time_us=", None), None);
  }

  #[test]
  fn codec_progress_lines() {
    assert_eq!(parse_out_time_seconds("out_time_us=1500000"), Some(1.5));
    assert_eq!(parse_out_time_seconds("out_time_ms=250000"), Some(0.25));
    assert_eq!(parse_out_time_seconds("out_time_us=-5"), None);
    assert_eq!(parse_out_time_seconds("out_time_us=abc"), None);
    assert_eq!(parse_out_time_seconds("frame=1"), None);

    assert_eq!(
      progress_percent_from_line("out_time_us=500000", Some(1.0)),
      Some(50)
    );
    assert_eq!(
      progress_percent_from_line("out_time_ms=1500000", Some(1.0)),
      Some(99)
    );
    assert_eq!(
      progress_percent_from_line("out_time_us=1234", Some(1.0)),
      Some(0)
    );
    assert_eq!(progress_percent_from_line("out_time_us=500000", None), None);
    assert_eq!(
      progress_percent_from_line("out_time_us=500000", Some(0.0)),
      None
    );
    assert_eq!(progress_percent_from_line("progress=end", None), Some(99));
    assert_eq!(
      progress_percent_from_line("progress=continue", Some(1.0)),
      None
    );
  }

  #[test]
  fn probe_resolve_tool_path() {
    let dir = tempfile::tempdir().unwrap();
    let exe_name = format!("ffmpeg{EXE_SUFFIX}");
    let bundled = dir.path().join(&exe_name);
    fs::write(&bundled, b"bin").unwrap();
    let empty_dir = tempfile::tempdir().unwrap();

    assert_eq!(
      resolve_tool_path("ffmpeg", Some("X:/custom/ff.exe"), Some(dir.path())),
      PathBuf::from("X:/custom/ff.exe")
    );
    assert_eq!(
      resolve_tool_path("ffmpeg", Some(""), Some(dir.path())),
      bundled
    );
    assert_eq!(
      resolve_tool_path("ffmpeg", None, Some(empty_dir.path())),
      PathBuf::from(&exe_name)
    );
    assert_eq!(
      resolve_tool_path("ffmpeg", None, None),
      PathBuf::from(&exe_name)
    );
  }

  #[test]
  fn probe_json_video() {
    let stdout = r#"{"format":{"format_name":"matroska,webm","duration":"1.000000","size":"9"},"streams":[{"codec_type":"video","codec_name":"mpeg4","width":160,"height":90},{"codec_type":"audio","codec_name":"aac","duration":"0.9"}]}"#;
    let meta = metadata_from_ffprobe_json(stdout, ".mkv", MediaKind::Video, 9).unwrap();
    assert_eq!(meta.kind, MediaKind::Video);
    assert_eq!(meta.size_bytes, 9);
    assert_eq!(meta.duration_sec, Some(1.0));
    assert_eq!(meta.width, Some(160));
    assert_eq!(meta.height, Some(90));
    assert_eq!(meta.video_codec.as_deref(), Some("mpeg4"));
    assert_eq!(meta.audio_codec.as_deref(), Some("aac"));
    assert_eq!(meta.container.as_deref(), Some("matroska,webm"));
    assert_eq!(meta.codec_status, MediaCodecStatus::NeedsTranscode);
    assert_eq!(
      meta.codec_warning.as_deref(),
      Some(".MKV (mpeg4) container may require transcoding to H.264 MP4")
    );
  }

  #[test]
  fn probe_json_audio_only_and_fallback_duration() {
    let stdout =
      r#"{"format":{},"streams":[{"codec_type":"audio","codec_name":"mp3","duration":" 2.5 "}]}"#;
    let meta = metadata_from_ffprobe_json(stdout, ".mp4", MediaKind::Video, 1).unwrap();
    assert_eq!(meta.kind, MediaKind::Audio);
    assert_eq!(meta.duration_sec, Some(2.5));
    assert_eq!(meta.width, None);
    assert_eq!(meta.video_codec, None);
    assert_eq!(meta.audio_codec.as_deref(), Some("mp3"));
    assert_eq!(meta.container, None);
    assert_eq!(meta.codec_status, MediaCodecStatus::Native);
    assert_eq!(meta.codec_warning, None);

    assert_eq!(
      metadata_from_ffprobe_json("not json", ".mp4", MediaKind::Video, 1),
      None
    );
  }

  #[test]
  fn probe_missing_file_is_not_found() {
    let tmp = tempfile::tempdir().unwrap();
    let err = probe_media_file(&tmp.path().join("nope.mp4")).unwrap_err();
    assert_eq!(err.code, AppErrorCode::NotFound);
    assert!(
      err.message.starts_with("Media file not found: "),
      "unexpected message: {}",
      err.message
    );
  }

  #[test]
  fn probe_real_mkv() {
    let tmp = tempfile::tempdir().unwrap();
    let sample_mkv = tmp.path().join("sample.mkv");
    let mut cmd = Command::new(get_ffmpeg_path());
    cmd.args([
      "-y",
      "-f",
      "lavfi",
      "-i",
      "testsrc=duration=1:size=160x90:rate=24",
      "-c:v",
      "mpeg4",
    ]);
    cmd.arg(&sample_mkv);
    #[cfg(windows)]
    {
      use std::os::windows::process::CommandExt;
      cmd.creation_flags(0x0800_0000);
    }
    let output = cmd.output().expect("spawn ffmpeg");
    assert!(
      output.status.success(),
      "ffmpeg failed: {}",
      String::from_utf8_lossy(&output.stderr)
    );

    let probed = probe_media_file(&sample_mkv).unwrap();
    assert_eq!(probed.kind, MediaKind::Video);
    assert_eq!(probed.width, Some(160));
    assert_eq!(probed.height, Some(90));
    assert!(
      probed.duration_sec.is_some_and(|d| d > 0.5),
      "unexpected duration: {:?}",
      probed.duration_sec
    );
    assert_eq!(probed.codec_status, MediaCodecStatus::NeedsTranscode);
  }

  #[test]
  fn probe_unprobeable_mkv_falls_back() {
    let tmp = tempfile::tempdir().unwrap();
    let bad_mkv = tmp.path().join("bad.mkv");
    fs::write(&bad_mkv, b"garbage").unwrap();
    let probed = probe_media_file(&bad_mkv).unwrap();
    assert_eq!(probed.kind, MediaKind::Video);
    assert_eq!(probed.size_bytes, 7);
    assert_eq!(probed.codec_status, MediaCodecStatus::NeedsTranscode);
    assert_eq!(
      probed.codec_warning.as_deref(),
      Some(".MKV file requires MP4 transcode")
    );
    assert_eq!(probed.duration_sec, None);
  }

  #[test]
  fn transcode_temp_path() {
    assert_eq!(
      create_temp_transcode_path(Path::new("/o/clip.mp4"), 42, 1000),
      Path::new("/o").join("clip.tmp.42.1000.mp4")
    );
  }

  #[test]
  fn transcode_pre_cancelled() {
    let tmp = tempfile::tempdir().unwrap();
    let input = tmp.path().join("in.mkv");
    let output = tmp.path().join("out.mp4");
    let cancel = AtomicBool::new(true);

    let err = transcode_media_to_mp4(
      &input,
      &output,
      TranscodeOptions {
        cancel: Some(&cancel),
        ..TranscodeOptions::default()
      },
    )
    .unwrap_err();

    assert_eq!(err.code, AppErrorCode::MediaFailed);
    assert_eq!(err.message, "Transcode was cancelled.");
    assert!(!output.exists());
  }

  #[test]
  fn transcode_real_mkv_reports_progress() {
    let tmp = tempfile::tempdir().unwrap();
    let source_mkv = tmp.path().join("sample.mkv");
    let output_mp4 = tmp.path().join("sample.mp4");
    let mut cmd = Command::new(get_ffmpeg_path());
    cmd.args([
      "-y",
      "-f",
      "lavfi",
      "-i",
      "testsrc=duration=1:size=160x90:rate=24",
      "-c:v",
      "mpeg4",
    ]);
    cmd.arg(&source_mkv);
    #[cfg(windows)]
    {
      use std::os::windows::process::CommandExt;
      cmd.creation_flags(0x0800_0000);
    }
    let output = cmd.output().expect("spawn ffmpeg");
    assert!(
      output.status.success(),
      "ffmpeg failed: {}",
      String::from_utf8_lossy(&output.stderr)
    );

    let probed_mkv = probe_media_file(&source_mkv).unwrap();
    assert_eq!(probed_mkv.kind, MediaKind::Video);
    assert_eq!(probed_mkv.width, Some(160));
    assert_eq!(probed_mkv.height, Some(90));
    assert!(
      probed_mkv.duration_sec.is_some_and(|d| d > 0.5),
      "unexpected duration: {:?}",
      probed_mkv.duration_sec
    );
    assert_eq!(probed_mkv.codec_status, MediaCodecStatus::NeedsTranscode);

    let mut progress_values: Vec<u8> = Vec::new();
    let mut on_progress = |percent: u8| {
      progress_values.push(percent);
    };
    transcode_media_to_mp4(
      &source_mkv,
      &output_mp4,
      TranscodeOptions {
        duration_sec: probed_mkv.duration_sec,
        cancel: None,
        on_progress: Some(&mut on_progress),
      },
    )
    .unwrap();

    assert!(fs::metadata(&output_mp4).unwrap().len() > 0);
    assert_eq!(progress_values.last().copied(), Some(100));

    let probed_mp4 = probe_media_file(&output_mp4).unwrap();
    assert_eq!(probed_mp4.codec_status, MediaCodecStatus::Native);
    assert_eq!(probed_mp4.video_codec.as_deref(), Some("h264"));
  }

  #[test]
  fn transcode_cancel_leaves_no_temp() {
    let tmp = tempfile::tempdir().unwrap();
    let source_mkv = tmp.path().join("long.mkv");
    let output_mp4 = tmp.path().join("long.mp4");
    let mut cmd = Command::new(get_ffmpeg_path());
    cmd.args([
      "-y",
      "-f",
      "lavfi",
      "-i",
      "testsrc=duration=20:size=320x180:rate=30",
      "-c:v",
      "mpeg4",
    ]);
    cmd.arg(&source_mkv);
    #[cfg(windows)]
    {
      use std::os::windows::process::CommandExt;
      cmd.creation_flags(0x0800_0000);
    }
    let output = cmd.output().expect("spawn ffmpeg");
    assert!(
      output.status.success(),
      "ffmpeg failed: {}",
      String::from_utf8_lossy(&output.stderr)
    );

    let cancel = AtomicBool::new(false);
    let result = std::thread::scope(|scope| {
      scope.spawn(|| {
        std::thread::sleep(Duration::from_millis(120));
        cancel.store(true, Ordering::Relaxed);
      });
      transcode_media_to_mp4(
        &source_mkv,
        &output_mp4,
        TranscodeOptions {
          duration_sec: Some(20.0),
          cancel: Some(&cancel),
          on_progress: None,
        },
      )
    });

    assert!(result.is_err());

    let entries: Vec<String> = fs::read_dir(tmp.path())
      .unwrap()
      .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
      .collect();
    assert!(!entries.iter().any(|name| name.contains(".tmp")));
    assert!(!entries.iter().any(|name| name == "long.mp4"));
  }

  #[test]
  fn transcode_bad_input_fails() {
    let tmp = tempfile::tempdir().unwrap();
    let bad_mkv = tmp.path().join("bad.mkv");
    let output_mp4 = tmp.path().join("bad.mp4");
    fs::write(&bad_mkv, b"garbage").unwrap();

    let err =
      transcode_media_to_mp4(&bad_mkv, &output_mp4, TranscodeOptions::default()).unwrap_err();
    assert_eq!(err.code, AppErrorCode::MediaFailed);
    assert!(
      err.message.starts_with("FFmpeg exited with code"),
      "unexpected message: {}",
      err.message
    );

    let entries: Vec<String> = fs::read_dir(tmp.path())
      .unwrap()
      .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
      .collect();
    assert!(!entries.iter().any(|name| name.contains(".tmp")));
  }
}
