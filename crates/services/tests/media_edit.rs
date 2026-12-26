#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;
use std::path::Path;
use std::process::Command;
use std::sync::atomic::AtomicBool;

use presenting_core::AppErrorCode;
use presenting_core::media::{MediaCodecStatus, MediaTranscodeStatus};
use presenting_infra::media_probe::get_ffmpeg_path;
use presenting_infra::paths::resolve_data_paths;
use presenting_services::media::{
  TranscodeMediaOptions, create_media_collection, import_media_files, list_media,
  set_media_item_collections, set_media_item_loop, transcode_media_item,
};
use tempfile::TempDir;

const TINY_PNG_HEX: &str = "89504e470d0a1a0a0000000d4948445200000001000000010804000000b51c0c020000000b4944415478da63fcff1f0003030200efa2a75b0000000049454e44ae426082";

fn tiny_png() -> Vec<u8> {
  (0..TINY_PNG_HEX.len())
    .step_by(2)
    .map(|index| u8::from_str_radix(&TINY_PNG_HEX[index..index + 2], 16).unwrap())
    .collect()
}

fn make_mkv(path: &Path) {
  let status = Command::new(get_ffmpeg_path())
    .args([
      "-y",
      "-f",
      "lavfi",
      "-i",
      "testsrc=duration=1:size=160x90:rate=24",
      "-c:v",
      "mpeg4",
    ])
    .arg(path)
    .status()
    .unwrap();
  assert!(status.success());
}

#[test]
fn media_edit_collections() {
  let lib = TempDir::new().unwrap();
  let ext = TempDir::new().unwrap();
  let paths = resolve_data_paths(lib.path(), None).unwrap();
  let cross = ext.path().join("cross.png");
  fs::write(&cross, tiny_png()).unwrap();

  let created = create_media_collection(&paths, "Easter", None).unwrap();
  assert!(created.collections.contains(&"Easter".to_string()));

  let imported = import_media_files(&paths, &[cross.to_string_lossy().into_owned()], None, None)
    .unwrap()
    .imported;
  let id = imported[0].record.id.clone();
  let updated = set_media_item_collections(
    &paths,
    &id,
    &["Stills".to_string(), "Easter".to_string()],
    None,
  )
  .unwrap();
  assert!(updated.collections.contains(&"Easter".to_string()));
  assert_eq!(
    updated.items[0].record.collections,
    vec!["Stills".to_string(), "Easter".to_string()]
  );

  for reserved in ["All Media", "Outside", "  "] {
    let err = create_media_collection(&paths, reserved, None).unwrap_err();
    assert_eq!(err.code, AppErrorCode::InvalidInput);
    assert_eq!(err.message, "Media collection name is invalid or reserved.");
  }

  let again = create_media_collection(&paths, "easter", None).unwrap();
  let easter_count = again
    .collections
    .iter()
    .filter(|name| name.to_lowercase() == "easter")
    .count();
  assert_eq!(easter_count, 1);

  let cleaned = set_media_item_collections(
    &paths,
    &id,
    &[
      " A ".to_string(),
      "A".to_string(),
      "All Media".to_string(),
      String::new(),
    ],
    None,
  )
  .unwrap();
  assert_eq!(cleaned.items[0].record.collections, vec!["A".to_string()]);
  assert!(cleaned.collections.contains(&"A".to_string()));
}

#[test]
fn media_edit_loop() {
  let lib = TempDir::new().unwrap();
  let ext = TempDir::new().unwrap();
  let paths = resolve_data_paths(lib.path(), None).unwrap();
  let pad = ext.path().join("pad.mp3");
  fs::write(&pad, b"ID3").unwrap();

  let imported = import_media_files(&paths, &[pad.to_string_lossy().into_owned()], None, None)
    .unwrap()
    .imported;
  let id = imported[0].record.id.clone();
  assert_eq!(imported[0].record.loop_playback, None);

  let looped = set_media_item_loop(&paths, &id, true, None).unwrap();
  assert_eq!(looped.items[0].record.loop_playback, Some(true));

  let unlooped = set_media_item_loop(&paths, &id, false, None).unwrap();
  assert_eq!(unlooped.items[0].record.loop_playback, Some(false));

  let reloaded = list_media(&paths, None).unwrap();
  let item = reloaded
    .items
    .iter()
    .find(|item| item.record.id == id)
    .unwrap();
  assert_eq!(item.record.loop_playback, Some(false));

  let unknown = set_media_item_loop(&paths, "missing-id", true, None).unwrap_err();
  assert_eq!(unknown.code, AppErrorCode::NotFound);
}

#[test]
fn media_edit_transcode() {
  let lib = TempDir::new().unwrap();
  let ext = TempDir::new().unwrap();
  let paths = resolve_data_paths(lib.path(), None).unwrap();
  let source_mkv = ext.path().join("worship-loop.mkv");
  make_mkv(&source_mkv);

  let imported = import_media_files(
    &paths,
    &[source_mkv.to_string_lossy().into_owned()],
    None,
    Some("Backgrounds"),
  )
  .unwrap()
  .imported;
  let source_id = imported[0].record.id.clone();
  assert_eq!(
    imported[0].record.codec_status,
    MediaCodecStatus::NeedsTranscode
  );

  let mut percents: Vec<f64> = Vec::new();
  let replaced = transcode_media_item(
    &paths,
    &source_id,
    None,
    TranscodeMediaOptions {
      keep_original: false,
      ..Default::default()
    },
    &mut |progress| percents.push(progress.percent),
  )
  .unwrap();
  assert_eq!(percents.last().copied(), Some(100.0));
  assert_eq!(replaced.items.len(), 1);
  let transcoded = &replaced.items[0];
  assert_eq!(transcoded.record.name, "worship-loop.mp4");
  assert_eq!(transcoded.record.codec_status, MediaCodecStatus::Native);
  assert!(!transcoded.is_outside_media_folder);
  assert!(
    transcoded
      .record
      .collections
      .contains(&"Backgrounds".to_string())
  );
  assert!(source_mkv.is_file());

  let second_mkv = ext.path().join("sermon-bumper.mkv");
  fs::copy(&source_mkv, &second_mkv).unwrap();
  let second_id = import_media_files(
    &paths,
    &[second_mkv.to_string_lossy().into_owned()],
    None,
    None,
  )
  .unwrap()
  .imported[0]
    .record
    .id
    .clone();
  let kept = transcode_media_item(
    &paths,
    &second_id,
    None,
    TranscodeMediaOptions {
      keep_original: true,
      ..Default::default()
    },
    &mut |_| {},
  )
  .unwrap();
  assert!(
    kept
      .items
      .iter()
      .any(|item| item.record.name == "sermon-bumper.mkv")
  );
  assert!(
    kept
      .items
      .iter()
      .any(|item| item.record.name == "sermon-bumper.mp4")
  );
}

#[test]
fn media_edit_transcode_errors() {
  let lib = TempDir::new().unwrap();
  let ext = TempDir::new().unwrap();
  let paths = resolve_data_paths(lib.path(), None).unwrap();
  let cross = ext.path().join("cross.png");
  fs::write(&cross, tiny_png()).unwrap();
  let id = import_media_files(&paths, &[cross.to_string_lossy().into_owned()], None, None)
    .unwrap()
    .imported[0]
    .record
    .id
    .clone();

  let unknown = transcode_media_item(
    &paths,
    "missing-id",
    None,
    TranscodeMediaOptions::default(),
    &mut |_| {},
  )
  .unwrap_err();
  assert_eq!(unknown.code, AppErrorCode::NotFound);

  let cancel = AtomicBool::new(true);
  let mut last_status: Option<MediaTranscodeStatus> = None;
  let result = transcode_media_item(
    &paths,
    &id,
    None,
    TranscodeMediaOptions {
      keep_original: false,
      cancel: Some(&cancel),
    },
    &mut |progress| last_status = Some(progress.status),
  );
  assert!(result.is_err());
  assert_eq!(last_status, Some(MediaTranscodeStatus::Cancelled));
}
