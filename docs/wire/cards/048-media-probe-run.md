# Card 048: find ffmpeg/ffprobe and probe a media file (infra)
Milestone: M5 (media library: import, probe, transcode)
Tier: small
Size: large
Crate: presenting-infra
Filter: media_probe::tests::probe_
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\infra\src\media_probe.rs

## Goal
`probe_media_file` returns the same `MediaProbeMetadata` as React's `probeMediaFile` (kind, size,
duration, size in px, codecs, container, codec status/warning), using ffprobe found by
`get_ffprobe_path`.

## Read (React, read only, only these lines)
- C:\Users\yahuariel\Documents\Code\presenting-app\src\main\infra\ffmpeg.ts lines 25-59, 68-94,
  179-295
- C:\Users\yahuariel\Documents\Code\presenting-app\tests\main\infra\ffmpeg.test.ts lines 57-62,
  104-124
- C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\infra\src\media_probe.rs (card 047)

## Rust shape (copy signatures exactly)
    #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
    #[serde(rename_all = "camelCase")]
    pub struct MediaProbeMetadata {
      pub kind: MediaKind, pub size_bytes: u64,
      #[serde(default, skip_serializing_if = "Option::is_none")] pub duration_sec: Option<f64>,
      // same attribute on each Option field below
      pub width: Option<u32>, pub height: Option<u32>, pub video_codec: Option<String>,
      pub audio_codec: Option<String>, pub container: Option<String>,
      pub codec_status: MediaCodecStatus, pub codec_warning: Option<String>,
    }

    /// `env_value` if non-empty, else `<exe_dir>/<name><EXE_SUFFIX>` if that file exists, else
    /// the bare `<name><EXE_SUFFIX>` (found on PATH at spawn time).
    #[must_use] pub fn resolve_tool_path(name: &str, env_value: Option<&str>, exe_dir: Option<&Path>) -> PathBuf
    /// `resolve_tool_path("ffmpeg", env PRESENTING_FFMPEG, dir of current_exe)`.
    #[must_use] pub fn get_ffmpeg_path() -> PathBuf
    /// Same with `"ffprobe"` and env `PRESENTING_FFPROBE`.
    #[must_use] pub fn get_ffprobe_path() -> PathBuf
    /// Metadata from ffprobe JSON stdout (React lines 256-284); `None` when the JSON does not parse.
    #[must_use] pub fn metadata_from_ffprobe_json(stdout: &str, ext: &str, base_kind: MediaKind,
      size_bytes: u64) -> Option<MediaProbeMetadata>
    pub fn probe_media_file(file_path: &Path) -> AppResult<MediaProbeMetadata>

## Tests
Add to `mod tests` in media_probe.rs.
- `probe_resolve_tool_path`: tempdir `d` with file `ffmpeg` + `EXE_SUFFIX`:
  `resolve_tool_path("ffmpeg", Some("X:/custom/ff.exe"), Some(d))` == `X:/custom/ff.exe`;
  `(.., Some(""), Some(d))` == `d.join("ffmpeg" + EXE_SUFFIX)`; `(.., None, Some(empty dir))` ==
  `PathBuf::from("ffmpeg" + EXE_SUFFIX)`; `(.., None, None)` == the same bare name.
- `probe_json_video`: stdout
  `{"format":{"format_name":"matroska,webm","duration":"1.000000","size":"9"},"streams":[{"codec_type":"video","codec_name":"mpeg4","width":160,"height":90},{"codec_type":"audio","codec_name":"aac","duration":"0.9"}]}`,
  ext `.mkv`, base Video, size 9 -> kind Video, size 9, duration Some(1.0), width 160, height 90,
  video `mpeg4`, audio `aac`, container `matroska,webm`, NeedsTranscode,
  warning `.MKV (mpeg4) container may require transcoding to H.264 MP4`.
- `probe_json_audio_only_and_fallback_duration`: `{"format":{},"streams":[{"codec_type":"audio","codec_name":"mp3","duration":" 2.5 "}]}`,
  ext `.mp4`, base Video, size 1 -> kind Audio, duration Some(2.5), width None, video None,
  audio `mp3`, container None, Native, warning None. `"not json"` -> None.
- `probe_missing_file_is_not_found`: `probe_media_file(tmp.join("nope.mp4"))` -> Err code `NotFound`,
  message starts with `Media file not found: `.
- `probe_real_mkv` (React lines 104-124): run `get_ffmpeg_path()` with args `-y -f lavfi -i
  testsrc=duration=1:size=160x90:rate=24 -c:v mpeg4 <tmp>/sample.mkv`; probe it: kind Video,
  width Some(160), height Some(90), duration > 0.5, NeedsTranscode.
- `probe_unprobeable_mkv_falls_back`: write `<tmp>/bad.mkv` = `b"garbage"`; probe -> kind Video,
  size 7, NeedsTranscode, warning `.MKV file requires MP4 transcode`, duration None.
Vectors verified: React ffmpeg.test.ts 6 passed (vitest) 2026-12-20; JSON cases follow React lines
256-284 and `parseFiniteNumber` (string trimmed, finite); fallback text from React line 291.

## Port notes
- `probe_media_file`: `std::path::absolute`; `fs::metadata` error -> `NotFound`
  "Media file not found: <path>" (detail = error text). `ext` = `.` + lowercased extension, or
  `""`. `base_kind` = `infer_media_kind_from_path`.
- Image branch (React lines 214-243): run ffprobe `-v quiet -print_format json -show_streams
  <path>`; first stream width/height; status from `classify_media_codec(Image, ext, ..)`; any
  failure -> the same without width/height.
- Other kinds: ffprobe `-v quiet -print_format json -show_format -show_streams <path>`; a spawn
  error, non-zero exit or `None` from `metadata_from_ffprobe_json` -> fallback (React lines
  286-293): status NeedsTranscode + warning `<EXT> file requires MP4 transcode` when ext is in
  `.mov .mkv .avi .wmv`, else Unknown + no warning.
- Spawn with `std::process::Command`, `.output()`; on Windows add `creation_flags(0x0800_0000)`
  (`#[cfg(windows)]`, `std::os::windows::process::CommandExt`) so no console flashes.
- JSON: `serde_json::Value`; numbers via `as_f64()` or a trimmed non-empty string that parses to a
  finite f64; width/height as `u32` (drop if negative or > u32::MAX).
- kind = video stream ? Video : audio stream ? Audio : base_kind; duration = format, then video
  stream, then audio stream.

## Edits outside the new code
- None.

## Out of scope
- Transcoding (card 049); Cargo.toml.
