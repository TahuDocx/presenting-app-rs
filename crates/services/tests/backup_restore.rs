#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;
use std::path::Path;

use presenting_core::AppErrorCode;
use presenting_core::library_types::CreateBackupOptions;
use presenting_infra::archive::{ZipEntry, ZipTime, create_zip_buffer};
use presenting_infra::paths::{DataPaths, resolve_data_paths};
use presenting_services::backup::{
  BackupClock, create_library_backup, is_allowed_restore_entry, restore_library_backup,
};
use tempfile::TempDir;

fn seed_library(paths: &DataPaths) {
  fs::create_dir_all(paths.songs_dir.join("grace")).unwrap();
  fs::create_dir_all(paths.presentations_dir.join("sermon")).unwrap();
  fs::create_dir_all(&paths.playlists_dir).unwrap();
  fs::create_dir_all(&paths.templates_dir).unwrap();
  fs::create_dir_all(&paths.stage_layouts_dir).unwrap();
  fs::create_dir_all(&paths.confidence_layouts_dir).unwrap();
  fs::create_dir_all(&paths.media_dir).unwrap();
  fs::create_dir_all(&paths.bibles_dir).unwrap();

  fs::write(
    paths.songs_dir.join("grace").join("lyrics.txt"),
    "Title: Amazing Grace\n[Verse 1]\nLine 1\n",
  )
  .unwrap();
  fs::write(
    paths.songs_dir.join("grace").join("song.json"),
    r#"{"schemaVersion":1,"slug":"grace","title":"Amazing Grace"}"#,
  )
  .unwrap();
  fs::write(
    paths
      .presentations_dir
      .join("sermon")
      .join("presentation.json"),
    r#"{"schemaVersion":1,"slug":"sermon","title":"Sermon"}"#,
  )
  .unwrap();
  fs::write(
    paths.playlists_dir.join("sunday.json"),
    r#"{"schemaVersion":1,"id":"sunday","name":"Sunday","items":[]}"#,
  )
  .unwrap();
  fs::write(
    paths.templates_dir.join("default.json"),
    r#"{"schemaVersion":1,"id":"default","name":"Default","elements":[]}"#,
  )
  .unwrap();
  fs::write(
    paths.stage_layouts_dir.join("default-stage.json"),
    r#"{"schemaVersion":1,"id":"default-stage","name":"Default Stage","items":[]}"#,
  )
  .unwrap();
  fs::write(
    paths.confidence_layouts_dir.join("default.json"),
    r#"{"schemaVersion":1,"id":"default","name":"Default"}"#,
  )
  .unwrap();
  fs::write(
    &paths.settings_library,
    r#"{"schemaVersion":1,"theme":"dark","backupKeepN":3}"#,
  )
  .unwrap();
  fs::write(
    &paths.settings_machine,
    r#"{"schemaVersion":1,"outputMonitor":"display-99"}"#,
  )
  .unwrap();
  fs::write(
    &paths.section_types_file,
    r#"{"schemaVersion":1,"types":[]}"#,
  )
  .unwrap();
  fs::write(
    &paths.shortcuts_file,
    r#"{"schemaVersion":1,"bindings":{}}"#,
  )
  .unwrap();
  fs::write(
    &paths.media_file,
    r#"{"schemaVersion":1,"collections":[],"items":[]}"#,
  )
  .unwrap();

  // Excluded by default (must NOT appear in canonical text/JSON backups).
  fs::write(paths.media_dir.join("loop.mp4"), b"FAKE_VIDEO_DATA").unwrap();
  fs::write(paths.bibles_dir.join("kjv.sqlite"), b"FAKE_BIBLE_DB").unwrap();
  fs::write(&paths.library_db, b"FAKE_FTS_DB").unwrap();
  fs::write(&paths.library_lock, r#"{"pid":1234}"#).unwrap();
}

fn clock(second: u8) -> BackupClock {
  BackupClock {
    now_ms: 1_797_156_000_000,
    local: ZipTime {
      year: 2026,
      month: 12,
      day: 14,
      hour: 12,
      minute: 0,
      second,
    },
  }
}

fn setup() -> (TempDir, DataPaths) {
  let dir = TempDir::new().unwrap();
  let paths = resolve_data_paths(dir.path(), None).unwrap();
  seed_library(&paths);
  (dir, paths)
}

#[test]
fn backup_restore_keeps_machine_settings() {
  let (_dir, paths) = setup();
  let archive =
    create_library_backup(&paths, &CreateBackupOptions::default(), 10, clock(0)).unwrap();

  // Mutate a song, and set a distinct machine monitor setting.
  fs::write(
    paths.songs_dir.join("grace").join("lyrics.txt"),
    "CORRUPTED OVERWRITE",
  )
  .unwrap();
  fs::write(
    &paths.settings_machine,
    r#"{"schemaVersion":1,"outputMonitor":"display-new-pc"}"#,
  )
  .unwrap();

  let restored = restore_library_backup(&paths, Path::new(&archive.file_path)).unwrap();
  assert!(restored.restored_files >= 10);
  assert_eq!(restored.source_path, archive.file_path);
  assert!(!restored.include_media);

  let lyrics_after = fs::read_to_string(paths.songs_dir.join("grace").join("lyrics.txt")).unwrap();
  assert!(lyrics_after.contains("Title: Amazing Grace"));

  let machine_after = fs::read_to_string(&paths.settings_machine).unwrap();
  assert!(machine_after.contains("display-new-pc"));
}

#[test]
fn backup_restore_entry_filter() {
  assert!(is_allowed_restore_entry("songs/a/lyrics.txt"));
  assert!(is_allowed_restore_entry("media.json"));
  assert!(is_allowed_restore_entry("Media/x.png"));
  assert!(is_allowed_restore_entry("SETTINGS.LIBRARY.JSON"));
  assert!(!is_allowed_restore_entry("settings.machine.json"));
  assert!(!is_allowed_restore_entry("library.lock"));
  assert!(!is_allowed_restore_entry("bibles/kjv.sqlite"));
  assert!(!is_allowed_restore_entry("other/x"));
  assert!(!is_allowed_restore_entry("session.recovery.json"));
}

#[test]
fn backup_restore_errors() {
  let (dir, paths) = setup();

  let missing = dir.path().join("missing.zip");
  let err = restore_library_backup(&paths, &missing).unwrap_err();
  assert_eq!(err.code, AppErrorCode::NotFound);
  assert!(err.message.starts_with("Backup file not found: "));

  let other_entries = vec![ZipEntry {
    name: "other/x.txt".to_string(),
    data: b"x".to_vec(),
  }];
  let zip_buf = create_zip_buffer(&other_entries, clock(0).local).unwrap();
  let no_library = dir.path().join("no-library.zip");
  fs::write(&no_library, zip_buf).unwrap();
  let err = restore_library_backup(&paths, &no_library).unwrap_err();
  assert_eq!(err.code, AppErrorCode::CorruptData);
  assert_eq!(
    err.message,
    "Selected ZIP archive does not contain any recognizable presenting-app library files."
  );

  let not_zip = dir.path().join("not-a-zip.zip");
  fs::write(&not_zip, b"this is not a zip file").unwrap();
  let err = restore_library_backup(&paths, &not_zip).unwrap_err();
  assert_eq!(err.code, AppErrorCode::CorruptData);
}

#[test]
fn backup_restore_media_flag() {
  let (_dir, paths) = setup();
  let options = CreateBackupOptions {
    include_media: Some(true),
    ..CreateBackupOptions::default()
  };
  let archive = create_library_backup(&paths, &options, 10, clock(0)).unwrap();

  let loop_path = paths.media_dir.join("loop.mp4");
  fs::remove_file(&loop_path).unwrap();
  assert!(!loop_path.exists());

  let restored = restore_library_backup(&paths, Path::new(&archive.file_path)).unwrap();
  assert!(restored.include_media);
  assert_eq!(fs::read(&loop_path).unwrap(), b"FAKE_VIDEO_DATA");
}
