# Card 047: media kind from path, codec classification, transcode args and progress lines (infra, pure)
Milestone: M5 (media library: import, probe, transcode)
Tier: small
Size: large
Crate: presenting-infra
Filter: media_probe::tests::codec_
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\infra\src\media_probe.rs (new)
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\infra\src\lib.rs

## Goal
The pure half of React's `ffmpeg.ts` (`inferMediaKindFromPath`, `classifyMediaCodec`,
`buildTranscodeToMp4Args`, `parseOutTimeSeconds` + the percent rule) gives the same results in
Rust; cards 048/049 spawn ffprobe/ffmpeg on top.

## Read (React, read only, only these lines)
- C:\Users\yahuariel\Documents\Code\presenting-app\src\main\infra\ffmpeg.ts lines 17-23, 96-177,
  297-346, 416-429
- C:\Users\yahuariel\Documents\Code\presenting-app\tests\main\infra\ffmpeg.test.ts lines 64-102

## Rust shape (copy signatures exactly)
    use presenting_core::media::{MediaCodecStatus, MediaKind};

    /// React `{ codecStatus, codecWarning? }`.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct CodecClassification { pub codec_status: MediaCodecStatus, pub codec_warning: Option<String> }

    #[must_use] pub fn infer_media_kind_from_path(file_path: &Path) -> MediaKind
    #[must_use] pub fn classify_media_codec(kind: MediaKind, ext: &str, video_codec: Option<&str>,
      audio_codec: Option<&str>, container: Option<&str>) -> CodecClassification
    #[must_use] pub fn build_transcode_to_mp4_args(input_path: &str, temp_output_path: &str) -> Vec<String>
    #[must_use] pub fn parse_out_time_seconds(line: &str) -> Option<f64>
    /// One trimmed ffmpeg `-progress` line -> percent to report (React lines 416-429).
    #[must_use] pub fn progress_percent_from_line(line: &str, duration_sec: Option<f64>) -> Option<u8>

## Tests
Write first, at the end of media_probe.rs, `#[cfg(test)] mod tests` with
`#[allow(clippy::unwrap_used, clippy::expect_used)]`. `N` = native (warning `None`),
`T("...")` = NeedsTranscode with that exact warning.
- `codec_classify_cases` (args kind, ext, video, audio, container -> result):
  Image `.png` -> N; Image `.HEIC` -> T(`.HEIC image format is not supported in Chromium`);
  Image `.tif` -> T(`.TIF image format is not supported in Chromium`);
  Audio `.mp3` -,mp3,mp3 -> N; Audio `.wav` -,pcm_s24le,- -> N;
  Audio `.wma` -,wmav2,- -> T(`Audio codec "wmav2" may not play natively`);
  Video `.mp4` h264,aac,`mov,mp4,m4a,3gp,3g2,mj2` -> N; Video `.webm` vp9,opus,`matroska,webm` -> N;
  Video `.mov` prores,pcm_s16le,`mov,mp4,m4a` -> T(`.MOV (prores) container may require transcoding to H.264 MP4`);
  Video `.mov` -,-,- -> T(`.MOV container may require transcoding to H.264 MP4`);
  Video `.mp4` hevc,aac,`mov,mp4,m4a` -> T(`Video codec "hevc" is not universally native; transcode to H.264 MP4`);
  Video `.mkv` h264,aac,`matroska,webm` -> T(`.MKV (h264) container may require transcoding to H.264 MP4`);
  Video `.mp4` `" H264 "`,ac3,- -> T(`Audio codec "ac3" should be transcoded to AAC`);
  Video `.mp4` h264,aac,`Matroska` -> T(`Matroska container should be transcoded to MP4`);
  Video `.webm` vp8,-,`matroska,webm` -> N;
  Video `.mp4` h264,pcm_s24le,- -> T(`Audio codec "pcm_s24le" should be transcoded to AAC`).
- `codec_infer_kind`: `a.PNG` Image, `b.Mp3` Audio, `c.mkv` Video, `d.txt` Video, `noext` Video,
  `dir.png/file` Video, `.png` Video, `x.tar.gz` Video, `C:\\m\\a.JPEG` Image.
- `codec_transcode_args`: `build_transcode_to_mp4_args("/in/clip.mov", "/out/clip.tmp.mp4")` ==
  `["-y","-i","/in/clip.mov","-c:v","libx264","-preset","veryfast","-crf","20","-pix_fmt",
  "yuv420p","-c:a","aac","-b:a","192k","-movflags","+faststart","-progress","pipe:1","-nostats",
  "/out/clip.tmp.mp4"]`.
- `codec_progress_lines`: `parse_out_time_seconds("out_time_us=1500000")` == Some(1.5);
  `"out_time_ms=250000"` -> Some(0.25); `"out_time_us=-5"` -> None; `"out_time_us=abc"` -> None;
  `"frame=1"` -> None. `progress_percent_from_line`: (`out_time_us=500000`, Some(1.0)) -> Some(50);
  (`out_time_ms=1500000`, Some(1.0)) -> Some(99); (`out_time_us=1234`, Some(1.0)) -> Some(0);
  (`out_time_us=500000`, None) -> None; (`out_time_us=500000`, Some(0.0)) -> None;
  (`progress=end`, None) -> Some(99); (`progress=continue`, Some(1.0)) -> None.
Vectors verified: React ffmpeg.test.ts 6 passed (vitest) 2026-12-20; every classify/infer/args value
printed by node 26 (esbuild CJS bundle of ffmpeg.ts) 2026-12-20; progress values from React lines
332-346, 425 by hand (`Math.round`, clamp 0..99).

## Port notes
- `infer_media_kind_from_path`: `Path::extension()` lowercased (`.png` alone has none -> Video);
  image set `png jpg jpeg webp gif svg bmp avif`, audio `mp3 wav ogg aac m4a flac`, else Video.
- `ext` in `classify_media_codec` includes the dot (`.mov`); lowercase it; trim + lowercase the
  codecs. Check order exactly as React lines 127-176 (image, audio, container set
  `.mov .mkv .avi .wmv`, video codec set, audio codec set, matroska).
- Warning ext is `normalized_ext.to_uppercase()` (`.MOV`).
- `parse_out_time_seconds`: both prefixes divide by 1_000_000; value must parse as finite f64 and
  be >= 0 after `trim()`.
- `progress_percent_from_line`: if seconds parse and `duration_sec > 0` -> `round(s / d * 100)`
  clamped to 0..=99; else if line == `progress=end` -> 99; else None.
- React's `resolveUnpackedBinaryPath` (app.asar) has no Rust equivalent: skip it.

## Edits outside the new code
- crates\infra\src\lib.rs: add `pub mod media_probe;` after `pub mod logging;`.

## Out of scope
- Spawning processes, file stats (cards 048, 049).
