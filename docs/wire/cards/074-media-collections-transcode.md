# Card 074: media collections, loop flag and transcode-in-library (services::media)
Milestone: M5 (media library)
Tier: small
Size: large
Crate: presenting-services
Filter: media_edit_
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\services\src\media.rs
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\services\tests\media_edit.rs (new)

Needs cards 073 and 049 done.

## Goal
`create_media_collection`, `set_media_item_collections`, `set_media_item_loop` and
`transcode_media_item` match React (reserved names, collection registration, loop persisted,
transcoded MP4 replaces or follows the source record).

## Read (React, read only, only these lines)
- C:\Users\yahuariel\Documents\Code\presenting-app\src\main\services\media.ts lines 34-37, 309-469
- C:\Users\yahuariel\Documents\Code\presenting-app\tests\main\services\media.test.ts lines 96-218
- Rust: `presenting_infra::media_probe::{transcode_media_to_mp4, TranscodeOptions, probe_media_file}`;
  `presenting_core::media::{MediaTranscodeProgress, MediaTranscodeStatus}`

## Rust shape (copy signatures exactly; append to media.rs)
    /// React `TranscodeMediaOptions`; `cancel` replaces `AbortSignal`.
    #[derive(Default)]
    pub struct TranscodeMediaOptions<'a> { pub keep_original: bool, pub cancel: Option<&'a AtomicBool> }
    pub fn create_media_collection(paths: &DataPaths, name: &str, media_folder_setting: Option<&str>) -> AppResult<MediaLibrarySnapshot>
    pub fn set_media_item_collections(paths: &DataPaths, media_id: &str, collections: &[String], media_folder_setting: Option<&str>) -> AppResult<MediaLibrarySnapshot>
    pub fn set_media_item_loop(paths: &DataPaths, media_id: &str, loop_playback: bool, media_folder_setting: Option<&str>) -> AppResult<MediaLibrarySnapshot>
    pub fn transcode_media_item(paths: &DataPaths, media_id: &str, media_folder_setting: Option<&str>,
      options: TranscodeMediaOptions<'_>, on_progress: &mut dyn FnMut(MediaTranscodeProgress)) -> AppResult<MediaLibrarySnapshot>

## Tests
Write first, in `crates\services\tests\media_edit.rs` (`#![allow(clippy::unwrap_used,
clippy::expect_used)]`; tempdirs `lib`, `ext`; `paths = resolve_data_paths(lib, None)`; copy
`TINY_PNG` from `media_import.rs`).
- `media_edit_collections` (React lines 140-156): `create_media_collection("Easter")`; import
  `ext/cross.png`; `set_media_item_collections(id, ["Stills","Easter"])` -> snapshot collections
  contain `Easter`, item collections `["Stills","Easter"]`; names `All Media`, `Outside`, `"  "`
  -> InvalidInput `Media collection name is invalid or reserved.`; creating `easter` again does not
  add a second entry; `[" A ","A","All Media",""]` -> item collections `["A"]` and `A` registered.
- `media_edit_loop` (lines 162-185): `ext/pad.mp3` = `b"ID3"`; import -> loop None; set true ->
  Some(true); set false -> Some(false); `list_media` keeps Some(false); unknown id -> NotFound.
- `media_edit_transcode` (lines 96-138): make `ext/worship-loop.mkv` with ffmpeg
  (`testsrc=duration=1:size=160x90:rate=24`, `-c:v mpeg4`, via `get_ffmpeg_path()`); import with
  collection `Backgrounds` -> NeedsTranscode; transcode with keep_original false, collecting
  percents -> last 100; 1 item named `worship-loop.mp4`, Native, inside the media folder,
  collections contain `Backgrounds`; the source mkv still exists. Copy it to
  `ext/sermon-bumper.mkv`, import, transcode with keep_original true -> items include names
  `sermon-bumper.mkv` and `sermon-bumper.mp4`.
- `media_edit_transcode_errors`: unknown id -> NotFound; pre-set cancel flag -> Err and the last
  progress event has status Cancelled.
Vectors verified: React media.test.ts 5 passed (vitest) 2026-12-20.

## Port notes
- Collections create (React lines 397-414): trimmed; reserved/blank -> InvalidInput; add when no
  case-insensitive match, write only then.
- Set collections: unknown id -> NotFound; cleaned = trimmed, non-empty, not reserved, unique
  (first kept); register missing names; assign; write.
- Loop: unknown id -> NotFound; set `loop_playback = Some(value)`; write.
- Transcode (React lines 313-391): source must exist on disk; output =
  `resolve_unique_destination_path(folder, stem, ".mp4")`; emit `{media_id, Running, 0}`; call
  `transcode_media_to_mp4` with the source `duration_sec`, the cancel flag and an `on_progress`
  mapping p -> `{status: Completed if p >= 100 else Running, percent: p, output_path at 100}`;
  on error emit `{Cancelled if the cancel flag is set else Error, percent 0, message}` and return
  the error. Then probe the output; new record (id = `new_media_id()` when keep_original, else the
  source id; collections copied; loop copied when Some; added_at now); insert after the source or
  replace it; write.

## Edits outside the new code
- None.

## Out of scope
- UI progress display (card 099).
