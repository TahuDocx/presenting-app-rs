# Card 151: Media types
Milestone: M5 (Media Bin; shared types used by service plan, media filter, and later media services)
Tier: small
Size: large
Crate: presenting-core
Filter: media::tests::types_
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\core\src\media.rs (new)
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\core\src\lib.rs

## Goal

`presenting_core::media` holds `MediaKind`, `MediaCodecStatus`, `MediaRecord`, `MediaItem`,
`MediaLibraryFile`, `MediaLibrarySnapshot`, `MediaTranscodeStatus`, `MediaTranscodeProgress`,
`ImportMediaResult`, and each one serializes to the same JSON as `shared/types.ts`.

## Read (React, read only, only these lines)

- C:\Users\yahuariel\Documents\Code\presenting-app\src\shared\types.ts lines 397-465: the types

## Rust shape (copy exactly; type card, so there are no function bodies to write)

The whole of `media.rs` above `#[cfg(test)]` is this (types only):

    //! core::media -- Media Bin record, item, library file, snapshot, and transcode progress types.
    //! Layer: core  Rank: 0 (serde only)
    //! Invariant: JSON keys are camelCase exactly as `shared/types.ts`; optional fields are omitted when `None`.

    use serde::{Deserialize, Serialize};

    /// Kind of a media file (`MediaKind` in TS).
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
    #[serde(rename_all = "camelCase")]
    pub enum MediaKind {
      /// Still image.
      Image,
      /// Video clip.
      Video,
      /// Audio clip.
      Audio,
    }

    /// Whether playback needs a transcode first (`MediaCodecStatus` in TS).
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
    pub enum MediaCodecStatus {
      /// Plays as is.
      #[serde(rename = "native")]
      Native,
      /// Must be transcoded to MP4 first.
      #[serde(rename = "needs-transcode")]
      NeedsTranscode,
      /// Could not be probed.
      #[serde(rename = "unknown")]
      Unknown,
    }

    /// One entry of `media.json` (`MediaRecord` in TS).
    #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
    #[serde(rename_all = "camelCase")]
    pub struct MediaRecord {
      /// Stable media id.
      pub id: String,
      /// File name shown in the Media Bin.
      pub name: String,
      /// Absolute file path.
      pub file_path: String,
      /// Media kind.
      pub kind: MediaKind,
      /// Collections this item belongs to.
      pub collections: Vec<String>,
      /// File size in bytes.
      pub size_bytes: u64,
      /// Duration in seconds (video and audio).
      #[serde(default, skip_serializing_if = "Option::is_none")]
      pub duration_sec: Option<f64>,
      /// Width in pixels.
      #[serde(default, skip_serializing_if = "Option::is_none")]
      pub width: Option<u32>,
      /// Height in pixels.
      #[serde(default, skip_serializing_if = "Option::is_none")]
      pub height: Option<u32>,
      /// Video codec name.
      #[serde(default, skip_serializing_if = "Option::is_none")]
      pub video_codec: Option<String>,
      /// Audio codec name.
      #[serde(default, skip_serializing_if = "Option::is_none")]
      pub audio_codec: Option<String>,
      /// Container format name.
      #[serde(default, skip_serializing_if = "Option::is_none")]
      pub container: Option<String>,
      /// Codec status.
      pub codec_status: MediaCodecStatus,
      /// Human warning when a transcode is needed.
      #[serde(default, skip_serializing_if = "Option::is_none")]
      pub codec_warning: Option<String>,
      /// Per-media loop preference (video defaults to true, audio to false); JSON key `loop`.
      #[serde(default, rename = "loop", skip_serializing_if = "Option::is_none")]
      pub loop_playback: Option<bool>,
      /// ISO time the item was added.
      pub added_at: String,
    }

    /// A `MediaRecord` plus derived fields (`MediaItem extends MediaRecord` in TS).
    #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
    #[serde(rename_all = "camelCase")]
    pub struct MediaItem {
      /// The stored record; its fields sit at the top level in JSON.
      #[serde(flatten)]
      pub record: MediaRecord,
      /// `media://` URL the output window loads.
      pub media_url: String,
      /// True when the file lives outside the media folder.
      pub is_outside_media_folder: bool,
      /// True when the file is gone from disk.
      pub missing_on_disk: bool,
    }

    /// On-disk `media.json` (`MediaLibraryFile` in TS).
    #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
    #[serde(rename_all = "camelCase")]
    pub struct MediaLibraryFile {
      /// On-disk schema version.
      pub schema_version: u32,
      /// Known collection names.
      pub collections: Vec<String>,
      /// Stored records.
      pub items: Vec<MediaRecord>,
    }

    /// Media library as sent to the UI (`MediaLibrarySnapshot` in TS).
    #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
    #[serde(rename_all = "camelCase")]
    pub struct MediaLibrarySnapshot {
      /// Known collection names.
      pub collections: Vec<String>,
      /// All items with derived fields.
      pub items: Vec<MediaItem>,
      /// Effective media folder path.
      pub media_folder: String,
    }

    /// Status of a transcode job (`MediaTranscodeStatus` in TS).
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
    #[serde(rename_all = "camelCase")]
    pub enum MediaTranscodeStatus {
      /// Waiting to start.
      Queued,
      /// Running.
      Running,
      /// Finished.
      Completed,
      /// Cancelled by the user.
      Cancelled,
      /// Failed.
      Error,
    }

    /// Progress event of a transcode job (`MediaTranscodeProgress` in TS).
    #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
    #[serde(rename_all = "camelCase")]
    pub struct MediaTranscodeProgress {
      /// Media id being transcoded.
      pub media_id: String,
      /// Job status.
      pub status: MediaTranscodeStatus,
      /// Percent done, 0 to 100.
      pub percent: f64,
      /// Output file path once known.
      #[serde(default, skip_serializing_if = "Option::is_none")]
      pub output_path: Option<String>,
      /// Error or info message.
      #[serde(default, skip_serializing_if = "Option::is_none")]
      pub message: Option<String>,
    }

    /// Result of importing files (`ImportMediaResult` in TS).
    #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
    #[serde(rename_all = "camelCase")]
    pub struct ImportMediaResult {
      /// Library after the import.
      pub snapshot: MediaLibrarySnapshot,
      /// Items added by this import.
      pub imported: Vec<MediaItem>,
    }

## Tests

Step 3: create `media.rs` with the banner and only the test module below, add `pub mod media;` to
`lib.rs`; `red` fails to compile (types missing) = expected red. Step 4: add the types above the tests.
Test module (`#[cfg(test)]`, `#[allow(clippy::unwrap_used, clippy::expect_used)]`; `use super::*;`,
`use serde::de::DeserializeOwned;`, `use serde_json::Value;`) with this helper:

    /// Parse `raw` into `T`, serialize it back, and require the same JSON value.
    fn roundtrip<T: DeserializeOwned + Serialize>(raw: &str) {
      let parsed: T = serde_json::from_str(raw).unwrap();
      let expected: Value = serde_json::from_str(raw).unwrap();
      assert_eq!(serde_json::to_value(&parsed).unwrap(), expected);
    }

- `types_record_roundtrip_full_and_minimal`: three `roundtrip::<MediaRecord>(...)` calls:
  `r#"{"id":"m1","name":"Amber Particles Loop.mp4","filePath":"C:/media/Amber Particles Loop.mp4","kind":"video","collections":["Backgrounds"],"sizeBytes":12345678,"durationSec":12.5,"width":1920,"height":1080,"videoCodec":"h264","audioCodec":"aac","container":"mov,mp4,m4a,3gp,3g2,mj2","codecStatus":"native","loop":false,"addedAt":"2026-12-14T00:00:00.000Z"}"#`;
  `r#"{"id":"m2","name":"Mountain Dawn Still.jpg","filePath":"C:/media/Mountain Dawn Still.jpg","kind":"image","collections":[],"sizeBytes":2048,"codecStatus":"native","addedAt":"2026-12-14T00:00:00.000Z"}"#`;
  `r#"{"id":"m3","name":"Intro.mov","filePath":"C:/media/Intro.mov","kind":"video","collections":[],"sizeBytes":99,"codecStatus":"needs-transcode","codecWarning":"ProRes needs transcoding","addedAt":"2026-12-14T00:00:00.000Z"}"#`
- `types_item_flattens_the_record`: `let item_raw = r#"{"id":"m1","name":"Amber Particles Loop.mp4","filePath":"C:/media/Amber Particles Loop.mp4","kind":"video","collections":["Backgrounds"],"sizeBytes":12345678,"durationSec":12.5,"width":1920,"height":1080,"videoCodec":"h264","audioCodec":"aac","container":"mov,mp4,m4a,3gp,3g2,mj2","codecStatus":"native","loop":false,"addedAt":"2026-12-14T00:00:00.000Z","mediaUrl":"media://m1","isOutsideMediaFolder":false,"missingOnDisk":true}"#;`
  `roundtrip::<MediaItem>(item_raw)`; parse it to `item`, then `item.record.id == "m1"`,
  `item.record.kind == MediaKind::Video`, `item.record.loop_playback == Some(false)`, `item.missing_on_disk`
- `types_library_snapshot_and_progress_roundtrip`:
  `roundtrip::<MediaLibraryFile>(r#"{"schemaVersion":1,"collections":[],"items":[]}"#)`;
  `roundtrip::<MediaLibrarySnapshot>(r#"{"collections":[],"items":[],"mediaFolder":"C:/library/media"}"#)`;
  `roundtrip::<ImportMediaResult>(r#"{"snapshot":{"collections":[],"items":[],"mediaFolder":"C:/library/media"},"imported":[]}"#)`;
  `roundtrip::<MediaTranscodeProgress>(r#"{"mediaId":"m3","status":"running","percent":42.5,"outputPath":"C:/media/Intro.mp4"}"#)`;
  `roundtrip::<MediaTranscodeProgress>(r#"{"mediaId":"m3","status":"queued","percent":0.5}"#)`

Vectors verified: samples typed against `shared/types.ts` with `node_modules/typescript/bin/tsc --noEmit
--strict` and printed with `JSON.stringify` (node 26), 2026-12-18.
Dry run: shapes + tests compile (cargo test --no-run), 2026-12-18 (the tests also pass against the given types).

## Port notes

- JSON key `loop` -> field `loop_playback` with `rename = "loop"` (`loop` is a Rust keyword); same as `BackgroundSpec`.
- `MediaItem extends MediaRecord` -> `#[serde(flatten)] record`; a later card reads `item.record.name`.
- Use non-whole percents in tests: `serde_json` treats `0` and `0.0` as different numbers.
- `MediaCodecStatus` keeps explicit `rename` strings because `needs-transcode` has a hyphen.

## Edits outside the new code

- `C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\core\src\lib.rs`: add `pub mod media;` keeping the `pub mod` lines in alphabetical order.

## Out of scope

- `resolveMediaLoop` (card 028), media services, ffmpeg code, Cargo.toml.
