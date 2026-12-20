# Card 049: transcode to H.264/AAC MP4 with progress and cancel (infra)
Milestone: M5 (media library: import, probe, transcode)
Tier: mid
Size: large
Crate: presenting-infra
Filter: media_probe::tests::transcode_
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\infra\src\media_probe.rs

## Goal
`transcode_media_to_mp4` runs ffmpeg like React's `transcodeMediaToMp4`: progress 0-99 from
`-progress pipe:1`, 100 after the atomic rename, cancel kills ffmpeg and leaves no temp file.

## Read (React, read only, only these lines)
- C:\Users\yahuariel\Documents\Code\presenting-app\src\main\infra\ffmpeg.ts lines 38-42, 326-330,
  348-492
- C:\Users\yahuariel\Documents\Code\presenting-app\tests\main\infra\ffmpeg.test.ts lines 104-170
- C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\infra\src\media_probe.rs (cards 047,
  048: `build_transcode_to_mp4_args`, `progress_percent_from_line`, `get_ffmpeg_path`)

## Rust shape (copy signatures exactly)
    /// React `TranscodeToMp4Options`; `cancel` replaces `AbortSignal`.
    #[derive(Default)]
    pub struct TranscodeOptions<'a> {
      pub duration_sec: Option<f64>,
      pub cancel: Option<&'a AtomicBool>,
      pub on_progress: Option<&'a mut dyn FnMut(u8)>,
    }
    /// `<dir>/<stem>.tmp.<pid>.<now_ms>.mp4` (React `createTempTranscodePath`).
    #[must_use] pub fn create_temp_transcode_path(output_path: &Path, pid: u32, now_ms: u128) -> PathBuf
    /// Blocks until ffmpeg ends, fails, or `cancel` turns true.
    pub fn transcode_media_to_mp4(input_path: &Path, output_path: &Path, options: TranscodeOptions<'_>) -> AppResult<()>

## Tests
Add to `mod tests` in media_probe.rs.
- `transcode_temp_path`: `create_temp_transcode_path(Path::new("/o/clip.mp4"), 42, 1000)` ==
  `Path::new("/o").join("clip.tmp.42.1000.mp4")`.
- `transcode_pre_cancelled`: `cancel` already true -> `Err`, code `MediaFailed`, message
  `Transcode was cancelled.`; output not created.
- `transcode_real_mkv_reports_progress` (React lines 104-140): make `sample.mkv` as in card 048
  (`testsrc=duration=1:size=160x90:rate=24`, `-c:v mpeg4`), probe it, transcode to
  `sample.mp4` with its `duration_sec` and an `on_progress` that pushes into a `Vec<u8>`:
  `Ok`; output size > 0; last progress == 100; `probe_media_file(output)` -> Native,
  video `h264`.
- `transcode_cancel_leaves_no_temp` (React lines 142-170): `long.mkv` with
  `testsrc=duration=20:size=320x180:rate=30`, `-c:v mpeg4`; a thread sets the `AtomicBool` after
  120 ms (`std::thread::scope`); transcode with `duration_sec: Some(20.0)` -> `Err`; no dir entry
  name contains `.tmp`; no `long.mp4`.
- `transcode_bad_input_fails`: input `<tmp>/bad.mkv` = `b"garbage"` -> `Err` code `MediaFailed`,
  message starts with `FFmpeg exited with code`; no `.tmp` entry left.
Vectors verified: React ffmpeg.test.ts 6 passed (vitest) 2026-12-20 (both real-binary tests).

## Port notes
- Already cancelled -> `MediaFailed` "Transcode was cancelled." before any work.
- `absolute()` both paths; `create_dir_all(output.parent())`; temp from
  `std::process::id()` and `SystemTime::now()` millis.
- Spawn `get_ffmpeg_path()` with `build_transcode_to_mp4_args`, stdin null, stdout + stderr
  piped, `creation_flags(0x0800_0000)` on Windows. Spawn error -> `MediaFailed`
  "Failed to launch bundled FFmpeg process." (detail = error text).
- One thread reads stdout lines (`BufRead::lines`) and sends them over `mpsc`; one thread reads
  stderr into a `String`, keeping only the last 4096 chars.
- Main loop: `rx.recv_timeout(50 ms)`: each line `trim()` -> `progress_percent_from_line(line,
  duration_sec)` -> `on_progress(p)`; every turn check `cancel` (true -> `child.kill()`, wait,
  delete temp, `MediaFailed` "Transcode was cancelled.") and `child.try_wait()`.
- Exit code != 0 -> delete temp, `MediaFailed` "FFmpeg exited with code <n>" (code `unknown`
  when none), detail = trimmed stderr if non-empty.
- Exit 0 -> `fs::rename(temp, output)`; error -> delete temp, `IoError`
  "Failed to finalize transcoded MP4 file."; ok -> `on_progress(100)`.
- Drain the stdout channel before reading the exit status so no progress line is lost.
- Error code for every ffmpeg failure: `AppErrorCode::MediaFailed` (JSON `FFMPEG_FAILED`).

## Edits outside the new code
- None.

## Out of scope
- Media library records (card 074); a worker thread for the UI (card 099); Cargo.toml.
