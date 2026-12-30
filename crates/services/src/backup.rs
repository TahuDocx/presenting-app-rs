//! presenting_services::backup -- Library backup zip create, rotate, and list (React `services/backup.ts`).
//! Layer: services  Rank: 2  (imports presenting_core, presenting_infra; never ui, remote-server, or app)
//! Invariant: Backups hold only canonical text/JSON (plus media when asked); only `backup-*.zip` files are rotated; archives are written atomically.

use std::fs;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use presenting_core::AppResult;
use presenting_core::js_text::js_trim;
use presenting_core::library_types::{BackupArchiveInfo, CreateBackupOptions};
use presenting_infra::archive::{
  ZipEntry, ZipTime, create_zip_buffer, extract_zip_entries, sanitize_zip_entry_name,
};
use presenting_infra::error::from_io;
use presenting_infra::logging::format_iso_timestamp;
use presenting_infra::paths::DataPaths;

/// Library subfolders packed into a backup (React `CANONICAL_SUBDIRS`).
const CANONICAL_SUBDIRS: [&str; 6] = [
  "songs",
  "presentations",
  "playlists",
  "templates",
  "stagelayouts",
  "confidencelayouts",
];

/// Library root files packed into a backup (React `CANONICAL_ROOT_FILES`, and our `messages.json`).
const CANONICAL_ROOT_FILES: [&str; 5] = [
  "settings.library.json",
  "sectiontypes.json",
  "shortcuts.json",
  "media.json",
  "messages.json",
];

/// File-name prefix of automatic (rotating) backups.
const AUTO_BACKUP_PREFIX: &str = "backup-";

/// The time of a backup: `now_ms` for `createdAt`, `local` for the file name and zip entry times
/// (React uses local time; Rust std has no time zone, so the caller supplies it).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BackupClock {
  /// Unix milliseconds used for `createdAt`.
  pub now_ms: i64,
  /// Local date and time used for the file name and the zip entry times.
  pub local: ZipTime,
}

impl BackupClock {
  /// `local` = the UTC fields of `now_ms`.
  #[must_use]
  pub fn utc(now_ms: i64) -> Self {
    Self::at(now_ms, 0)
  }

  /// `local` = the time at a place whose clock is `utc_offset_minutes` ahead of UTC.
  #[must_use]
  pub fn at(now_ms: i64, utc_offset_minutes: i32) -> Self {
    let iso = format_iso_timestamp(now_ms + i64::from(utc_offset_minutes) * 60_000);
    Self {
      now_ms,
      local: ZipTime {
        year: text_field(&iso, 0..4),
        month: text_field(&iso, 5..7),
        day: text_field(&iso, 8..10),
        hour: text_field(&iso, 11..13),
        minute: text_field(&iso, 14..16),
        second: text_field(&iso, 17..19),
      },
    }
  }
}

/// Parse one numeric field of an ISO timestamp; a bad field becomes the default (0).
fn text_field<T: std::str::FromStr + Default>(text: &str, range: Range<usize>) -> T {
  text
    .get(range)
    .and_then(|part| part.parse().ok())
    .unwrap_or_default()
}

/// `YYYYMMDD-HHMMSS` (React `formatBackupTimestamp`).
#[must_use]
pub fn format_backup_timestamp(local: ZipTime) -> String {
  format!(
    "{:04}{:02}{:02}-{:02}{:02}{:02}",
    local.year, local.month, local.day, local.hour, local.minute, local.second
  )
}

/// Collect the canonical library entries (sorted by name), with `media/` when `include_media` is true.
///
/// # Errors
/// Returns `IoError` when a canonical file cannot be read, or `InvalidInput` when an entry name is rejected.
pub fn collect_library_entries(paths: &DataPaths, include_media: bool) -> AppResult<Vec<ZipEntry>> {
  let mut entries = Vec::new();

  for file_name in CANONICAL_ROOT_FILES {
    let abs_path = paths.library_dir.join(file_name);
    if abs_path.is_file() {
      let data =
        fs::read(&abs_path).map_err(|err| from_io(&err, format!("Failed to read {file_name}.")))?;
      entries.push(ZipEntry {
        name: file_name.to_string(),
        data,
      });
    }
  }

  for subdir in CANONICAL_SUBDIRS {
    collect_directory(&paths.library_dir.join(subdir), subdir, &mut entries)?;
  }

  if include_media {
    collect_directory(&paths.media_dir, "media", &mut entries)?;
  }

  entries.sort_by_key(|entry| entry.name.to_lowercase());
  Ok(entries)
}

/// Walk `root` recursively, pushing every file as `<archive_prefix>/<relative path>`.
/// Names containing `.tmp.` are skipped; a missing folder adds nothing.
fn collect_directory(
  root: &Path,
  archive_prefix: &str,
  entries: &mut Vec<ZipEntry>,
) -> AppResult<()> {
  if !root.exists() {
    return Ok(());
  }
  let dirents = fs::read_dir(root)
    .map_err(|err| from_io(&err, format!("Failed to read {}.", root.display())))?;
  for dirent in dirents {
    let dirent = dirent.map_err(|err| from_io(&err, "Failed to read a backup source entry."))?;
    let file_name = dirent.file_name().to_string_lossy().into_owned();
    if file_name.contains(".tmp.") {
      continue;
    }
    let abs_path = dirent.path();
    let rel_name = format!("{archive_prefix}/{file_name}");
    let file_type = dirent
      .file_type()
      .map_err(|err| from_io(&err, "Failed to read a backup source entry."))?;
    if file_type.is_dir() {
      collect_directory(&abs_path, &rel_name, entries)?;
    } else if file_type.is_file() {
      let data =
        fs::read(&abs_path).map_err(|err| from_io(&err, format!("Failed to read {rel_name}.")))?;
      entries.push(ZipEntry {
        name: sanitize_zip_entry_name(&rel_name)?,
        data,
      });
    }
  }
  Ok(())
}

/// Prune oldest automatic `backup-*.zip` files in `paths.backups_dir`, keeping the newest `keep_n`.
/// Deletion errors are ignored.
pub fn prune_old_backups(paths: &DataPaths, keep_n: i64) {
  let safe_keep = usize::try_from(keep_n.clamp(1, 100)).unwrap_or(1);
  let Ok(dirents) = fs::read_dir(&paths.backups_dir) else {
    return;
  };
  let mut auto_files: Vec<(String, PathBuf, std::time::SystemTime)> = Vec::new();
  for dirent in dirents.flatten() {
    let name = dirent.file_name().to_string_lossy().into_owned();
    if !dirent.file_type().is_ok_and(|t| t.is_file())
      || !name.starts_with(AUTO_BACKUP_PREFIX)
      || !name.to_lowercase().ends_with(".zip")
    {
      continue;
    }
    let mtime = dirent
      .metadata()
      .and_then(|meta| meta.modified())
      .unwrap_or(UNIX_EPOCH);
    auto_files.push((name, dirent.path(), mtime));
  }
  auto_files.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.2.cmp(&a.2)));
  for (_, stale_path, _) in auto_files.into_iter().skip(safe_keep) {
    let _ = fs::remove_file(stale_path);
  }
}

/// Write `zip_buf` to `dest_path` through a temp file that is renamed into place.
/// The temp name is `<dest>.tmp.<pid>.<stamp>`; it is removed when a step fails.
///
/// # Errors
/// Returns `IoError` when the folder cannot be created or the file cannot be written or renamed.
fn write_zip_atomic(dest_path: &Path, zip_buf: &[u8], stamp: i64) -> AppResult<()> {
  if let Some(dir) = dest_path.parent() {
    fs::create_dir_all(dir).map_err(|err| from_io(&err, "Failed to create the backup folder."))?;
  }
  let mut temp_name = dest_path.as_os_str().to_owned();
  temp_name.push(format!(".tmp.{}.{}", std::process::id(), stamp));
  let temp_path = PathBuf::from(temp_name);
  if let Err(err) = fs::write(&temp_path, zip_buf) {
    let _ = fs::remove_file(&temp_path);
    return Err(from_io(&err, "Failed to write library backup."));
  }
  if let Err(err) = fs::rename(&temp_path, dest_path) {
    let _ = fs::remove_file(&temp_path);
    return Err(from_io(&err, "Failed to write library backup."));
  }
  Ok(())
}

/// Build the info record for an archive at `dest`.
fn build_info(
  file_name: String,
  dest: &Path,
  size_bytes: u64,
  created_ms: i64,
  include_media: bool,
  entry_count: usize,
) -> BackupArchiveInfo {
  BackupArchiveInfo {
    file_name,
    file_path: dest.to_string_lossy().into_owned(),
    size_bytes,
    created_at: format_iso_timestamp(created_ms),
    include_media,
    entry_count: u32::try_from(entry_count).unwrap_or(u32::MAX),
  }
}

/// Create a rotating canonical text/JSON close-backup inside `paths.backups_dir`, then prune.
///
/// # Errors
/// Returns `IoError` when the archive cannot be built or written.
pub fn create_auto_close_backup(
  paths: &DataPaths,
  keep_n: i64,
  clock: BackupClock,
) -> AppResult<BackupArchiveInfo> {
  let entries = collect_library_entries(paths, false)?;
  let zip_buf = create_zip_buffer(&entries, clock.local)?;
  let file_name = format!(
    "{AUTO_BACKUP_PREFIX}{}.zip",
    format_backup_timestamp(clock.local)
  );
  let dest_path = paths.backups_dir.join(&file_name);

  write_zip_atomic(&dest_path, &zip_buf, clock.now_ms)?;
  prune_old_backups(paths, keep_n);

  Ok(build_info(
    file_name,
    &dest_path,
    u64::try_from(zip_buf.len()).unwrap_or(u64::MAX),
    clock.now_ms,
    false,
    entries.len(),
  ))
}

/// Create a manual library backup `.zip` (optional media and custom destination).
///
/// # Errors
/// Returns `IoError` when the archive cannot be built or written.
pub fn create_library_backup(
  paths: &DataPaths,
  options: &CreateBackupOptions,
  keep_n: i64,
  clock: BackupClock,
) -> AppResult<BackupArchiveInfo> {
  let include_media = options.include_media.unwrap_or(false);
  let entries = collect_library_entries(paths, include_media)?;
  let zip_buf = create_zip_buffer(&entries, clock.local)?;

  let timestamp = format_backup_timestamp(clock.local);
  let default_name = if include_media {
    format!("manual-backup-with-media-{timestamp}.zip")
  } else {
    format!("{AUTO_BACKUP_PREFIX}{timestamp}.zip")
  };
  let custom_destination = options
    .destination_path
    .as_deref()
    .map(js_trim)
    .filter(|path| !path.is_empty());
  let dest_path = match custom_destination {
    Some(path) => std::path::absolute(path)
      .map_err(|err| from_io(&err, "Failed to resolve the backup destination."))?,
    None => paths.backups_dir.join(&default_name),
  };

  write_zip_atomic(&dest_path, &zip_buf, clock.now_ms)?;

  // React prunes only when no destination was given (an empty string counts as none) and no media.
  if options.destination_path.as_deref().unwrap_or("").is_empty() && !include_media {
    prune_old_backups(paths, keep_n);
  }

  let file_name = dest_path
    .file_name()
    .map(|name| name.to_string_lossy().into_owned())
    .unwrap_or_default();
  Ok(build_info(
    file_name,
    &dest_path,
    u64::try_from(zip_buf.len()).unwrap_or(u64::MAX),
    clock.now_ms,
    include_media,
    entries.len(),
  ))
}

/// Read one archive for the list; `None` skips it (unreadable, not a zip, or a missing mtime).
fn read_archive_info(path: &Path, file_name: &str) -> Option<BackupArchiveInfo> {
  let meta = fs::metadata(path).ok()?;
  let buf = fs::read(path).ok()?;
  let entries = extract_zip_entries(&buf).ok()?;
  let include_media = entries.iter().any(|entry| entry.name.starts_with("media/"));
  let mtime_ms = meta
    .modified()
    .ok()?
    .duration_since(UNIX_EPOCH)
    .ok()
    .and_then(|d| i64::try_from(d.as_millis()).ok())?;
  Some(build_info(
    file_name.to_string(),
    path,
    meta.len(),
    mtime_ms,
    include_media,
    entries.len(),
  ))
}

/// List backup `.zip` archives in `paths.backups_dir`, newest first.
///
/// # Errors
/// Returns `IoError` ("Failed to list library backups.") when the folder cannot be listed.
pub fn list_library_backups(paths: &DataPaths) -> AppResult<Vec<BackupArchiveInfo>> {
  fs::create_dir_all(&paths.backups_dir)
    .map_err(|err| from_io(&err, "Failed to list library backups."))?;
  let dirents = fs::read_dir(&paths.backups_dir)
    .map_err(|err| from_io(&err, "Failed to list library backups."))?;

  let mut archives = Vec::new();
  for dirent in dirents {
    let dirent = dirent.map_err(|err| from_io(&err, "Failed to list library backups."))?;
    let file_name = dirent.file_name().to_string_lossy().into_owned();
    if !dirent.file_type().is_ok_and(|t| t.is_file()) || !file_name.to_lowercase().ends_with(".zip")
    {
      continue;
    }
    if let Some(info) = read_archive_info(&dirent.path(), &file_name) {
      archives.push(info);
    }
  }

  archives.sort_by(|a, b| {
    b.created_at
      .cmp(&a.created_at)
      .then_with(|| b.file_name.cmp(&a.file_name))
  });
  Ok(archives)
}

/// Whether a backup entry may be restored (React `isAllowedRestoreEntry`): never `settings.machine.json`,
/// `library.lock`, `library.sqlite`, `session.recovery.json` or `bibles/`; only canonical root files,
/// canonical subfolders and `media/`.
#[must_use]
pub fn is_allowed_restore_entry(entry_name: &str) -> bool {
  const RESTORE_BLOCKED_FILES: [&str; 4] = [
    "settings.machine.json",
    "library.lock",
    "library.sqlite",
    "session.recovery.json",
  ];
  let lower = entry_name.to_lowercase();
  if RESTORE_BLOCKED_FILES.contains(&lower.as_str()) || lower.starts_with("bibles/") {
    return false;
  }
  if CANONICAL_ROOT_FILES.contains(&lower.as_str()) {
    return true;
  }
  let top_dir = lower.split('/').next().unwrap_or("");
  CANONICAL_SUBDIRS.contains(&top_dir) || top_dir == "media"
}

/// Restore the allowed entries of the backup `zip_path` into `paths.library_dir` (React `restoreLibraryBackup`).
///
/// # Errors
/// Returns `NotFound` when the zip cannot be read, `CorruptData` when it is not a zip or holds no allowed
/// entry, and `InvalidInput` when an entry would leave the library folder.
pub fn restore_library_backup(
  paths: &DataPaths,
  zip_path: &Path,
) -> AppResult<presenting_core::library_types::RestoreBackupResult> {
  let resolved_zip = std::path::absolute(zip_path)
    .map_err(|err| from_io(&err, "Failed to resolve the backup path."))?;
  let zip_buf = fs::read(&resolved_zip).map_err(|err| {
    presenting_core::AppError::new(
      presenting_core::AppErrorCode::NotFound,
      format!("Backup file not found: \"{}\"", resolved_zip.display()),
    )
    .with_detail(err.to_string())
  })?;

  let entries = presenting_infra::archive::extract_zip_entries(&zip_buf)?;
  let allowed: Vec<ZipEntry> = entries
    .into_iter()
    .filter(|entry| is_allowed_restore_entry(&entry.name))
    .collect();
  if allowed.is_empty() {
    return Err(presenting_core::AppError::new(
      presenting_core::AppErrorCode::CorruptData,
      "Selected ZIP archive does not contain any recognizable presenting-app library files.",
    ));
  }

  let mut restored_count: u32 = 0;
  let mut restored_media = false;
  for entry in allowed {
    let safe_rel = sanitize_zip_entry_name(&entry.name)?;
    let target = paths.library_dir.join(&safe_rel);
    if !target.starts_with(&paths.library_dir) {
      return Err(presenting_core::AppError::new(
        presenting_core::AppErrorCode::InvalidInput,
        format!(
          "Blocked backup restore path outside library: \"{}\"",
          entry.name
        ),
      ));
    }
    if let Some(parent) = target.parent() {
      fs::create_dir_all(parent)
        .map_err(|err| from_io(&err, "Failed to create the restore folder."))?;
    }
    presenting_infra::json::mark_self_write(&target, std::time::Duration::from_secs(4));

    let stamp = std::time::SystemTime::now()
      .duration_since(UNIX_EPOCH)
      .map(|d| d.as_millis())
      .unwrap_or(0);
    let mut temp_name = target.as_os_str().to_owned();
    temp_name.push(format!(
      ".tmp.{}.{}.{}",
      std::process::id(),
      stamp,
      restored_count
    ));
    let temp_path = PathBuf::from(temp_name);
    if let Err(err) =
      fs::write(&temp_path, &entry.data).and_then(|()| fs::rename(&temp_path, &target))
    {
      let _ = fs::remove_file(&temp_path);
      return Err(from_io(&err, "Failed to restore a library file."));
    }

    restored_count += 1;
    if safe_rel.starts_with("media/") {
      restored_media = true;
    }
  }

  Ok(presenting_core::library_types::RestoreBackupResult {
    restored_files: restored_count,
    source_path: resolved_zip.to_string_lossy().into_owned(),
    include_media: restored_media,
  })
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
  use super::*;
  use presenting_infra::paths::resolve_data_paths;

  const B: &str = "\u{feff}";

  #[test]
  fn trimq_backup_destination() {
    let dir = tempfile::tempdir().unwrap();
    let paths = resolve_data_paths(dir.path(), None).unwrap();
    let out = tempfile::tempdir().unwrap();
    let out_zip = out.path().join("x.zip");
    let parent_of = |destination_path: Option<String>| -> PathBuf {
      let options = CreateBackupOptions {
        include_media: None,
        destination_path,
      };
      let info =
        create_library_backup(&paths, &options, 10, BackupClock::utc(1_797_156_000_000)).unwrap();
      PathBuf::from(info.file_path)
        .parent()
        .unwrap()
        .to_path_buf()
    };
    assert_eq!(parent_of(None), paths.backups_dir);
    assert_eq!(parent_of(Some(String::new())), paths.backups_dir);
    assert_eq!(parent_of(Some(B.to_string())), paths.backups_dir);
    let wrapped = format!("{B}{}{B}", out_zip.to_string_lossy());
    assert_eq!(parent_of(Some(wrapped)), out.path());
  }
}
