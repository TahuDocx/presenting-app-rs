#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;
use std::path::Path;

use presenting_core::library_types::CreateBackupOptions;
use presenting_infra::archive::{ZipTime, extract_zip_entries};
use presenting_infra::paths::{DataPaths, resolve_data_paths};
use presenting_services::backup::{
  BackupClock, create_auto_close_backup, create_library_backup, format_backup_timestamp,
  list_library_backups,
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
  fs::write(&paths.messages_file, r#"{"schemaVersion":1,"messages":[]}"#).unwrap();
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

fn entry_names(path: &Path) -> Vec<String> {
  let buf = fs::read(path).unwrap();
  extract_zip_entries(&buf)
    .unwrap()
    .into_iter()
    .map(|entry| entry.name)
    .collect()
}

fn setup() -> (TempDir, DataPaths) {
  let dir = TempDir::new().unwrap();
  let paths = resolve_data_paths(dir.path(), None).unwrap();
  seed_library(&paths);
  (dir, paths)
}

#[test]
fn backup_create_canonical_only() {
  let (_dir, paths) = setup();
  let options = CreateBackupOptions {
    include_media: Some(false),
    ..CreateBackupOptions::default()
  };
  let info = create_library_backup(&paths, &options, 10, clock(0)).unwrap();
  assert!(!info.include_media);
  assert!(Path::new(&info.file_path).starts_with(&paths.backups_dir));
  assert_eq!(info.file_name, "backup-20261214-120000.zip");

  let names = entry_names(Path::new(&info.file_path));
  for expected in [
    "songs/grace/lyrics.txt",
    "songs/grace/song.json",
    "presentations/sermon/presentation.json",
    "playlists/sunday.json",
    "templates/default.json",
    "stagelayouts/default-stage.json",
    "confidencelayouts/default.json",
    "settings.library.json",
    "sectiontypes.json",
    "shortcuts.json",
    "media.json",
    "messages.json",
  ] {
    assert!(names.iter().any(|n| n == expected), "missing {expected}");
  }
  assert!(!names.iter().any(|n| n.starts_with("media/")));
  assert!(!names.iter().any(|n| n.starts_with("bibles/")));
  for excluded in ["library.sqlite", "library.lock", "settings.machine.json"] {
    assert!(
      !names.iter().any(|n| n == excluded),
      "unexpected {excluded}"
    );
  }
}

#[test]
fn backup_create_media_and_rotation() {
  let (_dir, paths) = setup();
  let options = CreateBackupOptions {
    include_media: Some(true),
    ..CreateBackupOptions::default()
  };
  let with_media = create_library_backup(&paths, &options, 10, clock(0)).unwrap();
  assert_eq!(
    with_media.file_name,
    "manual-backup-with-media-20261214-120000.zip"
  );
  let media_names = entry_names(Path::new(&with_media.file_path));
  assert!(media_names.iter().any(|n| n == "media/loop.mp4"));
  assert!(!media_names.iter().any(|n| n.starts_with("bibles/")));

  for i in 0..5 {
    create_auto_close_backup(&paths, 3, clock(i)).unwrap();
  }
  let listed = list_library_backups(&paths).unwrap();
  let mut auto_names: Vec<String> = listed
    .iter()
    .map(|b| b.file_name.clone())
    .filter(|name| name.starts_with("backup-"))
    .collect();
  auto_names.sort();
  assert_eq!(
    auto_names,
    vec![
      "backup-20261214-120002.zip".to_string(),
      "backup-20261214-120003.zip".to_string(),
      "backup-20261214-120004.zip".to_string(),
    ]
  );
  assert!(
    listed
      .iter()
      .any(|b| b.file_name == "manual-backup-with-media-20261214-120000.zip")
  );
}

#[test]
fn backup_create_info_and_list() {
  let (_dir, paths) = setup();
  fs::create_dir_all(&paths.backups_dir).unwrap();
  fs::write(paths.backups_dir.join("junk.zip"), b"not a zip").unwrap();

  let info = create_library_backup(
    &paths,
    &CreateBackupOptions::default(),
    10,
    BackupClock::utc(1_797_156_000_000),
  )
  .unwrap();
  assert_eq!(info.created_at, "2026-12-13T10:00:00.000Z");
  let file_len = fs::metadata(&info.file_path).unwrap().len();
  assert_eq!(info.size_bytes, file_len);
  let names = entry_names(Path::new(&info.file_path));
  assert_eq!(info.entry_count as usize, names.len());

  create_auto_close_backup(&paths, 10, clock(1)).unwrap();

  let listed = list_library_backups(&paths).unwrap();
  assert_eq!(listed.len(), 2, "junk.zip must be skipped");
  assert!(!listed.iter().any(|b| b.file_name == "junk.zip"));
  for pair in listed.windows(2) {
    let (a, b) = (&pair[0], &pair[1]);
    assert!(
      a.created_at > b.created_at || (a.created_at == b.created_at && a.file_name >= b.file_name),
      "list not sorted: {} before {}",
      a.file_name,
      b.file_name
    );
  }
}

#[test]
fn backup_create_destination_and_timestamp() {
  let (dir, paths) = setup();
  create_auto_close_backup(&paths, 10, clock(1)).unwrap();

  let dest = dir.path().join("out").join("my.zip");
  let options = CreateBackupOptions {
    destination_path: Some(dest.to_string_lossy().into_owned()),
    ..CreateBackupOptions::default()
  };
  let info = create_library_backup(&paths, &options, 1, clock(0)).unwrap();
  assert!(dest.is_file());
  assert_eq!(info.file_name, "my.zip");
  assert!(
    paths
      .backups_dir
      .join("backup-20261214-120001.zip")
      .is_file()
  );

  assert_eq!(
    format_backup_timestamp(ZipTime {
      year: 2026,
      month: 1,
      day: 2,
      hour: 3,
      minute: 4,
      second: 5,
    }),
    "20260102-030405"
  );
  assert_eq!(
    BackupClock::utc(1_797_156_000_000).local,
    ZipTime {
      year: 2026,
      month: 12,
      day: 13,
      hour: 10,
      minute: 0,
      second: 0,
    }
  );
  // The file name shows the clock on the wall; `createdAt` stays UTC.
  let name_at = |offset| format_backup_timestamp(BackupClock::at(1_797_156_000_000, offset).local);
  assert_eq!(name_at(420), "20261213-170000");
  assert_eq!(name_at(-630), "20261212-233000");
  assert_eq!(BackupClock::at(5, 420).now_ms, 5);
}

#[test]
fn backup_create_skips_tmp_names() {
  let (_dir, paths) = setup();
  fs::write(paths.songs_dir.join("grace").join("x.tmp.1"), b"partial").unwrap();
  let info = create_library_backup(&paths, &CreateBackupOptions::default(), 10, clock(0)).unwrap();
  let names = entry_names(Path::new(&info.file_path));
  assert!(!names.iter().any(|n| n == "songs/grace/x.tmp.1"));
  assert!(!names.iter().any(|n| n.contains(".tmp.")));
}
