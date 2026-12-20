# Card 071: restore a library backup zip (services::backup)
Milestone: M33 (backup / restore)
Tier: small
Size: base
Crate: presenting-services
Filter: backup_restore_
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\services\src\backup.rs
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\services\tests\backup_restore.rs (new)

Needs card 070 done.

## Goal
`restore_library_backup` writes the allowed entries of a backup zip into the library folder like
React (never `settings.machine.json`, `library.lock`, `library.sqlite`, `session.recovery.json`
or `bibles/`), atomically per file, marking each as a self-write.

## Read (React, read only, only these lines)
- C:\Users\yahuariel\Documents\Code\presenting-app\src\main\services\backup.ts lines 35-40, 263-347
- C:\Users\yahuariel\Documents\Code\presenting-app\tests\main\services\backup.test.ts lines 106-123

## Rust shape (copy signatures exactly; append to backup.rs)
    #[must_use] pub fn is_allowed_restore_entry(entry_name: &str) -> bool
    pub fn restore_library_backup(paths: &DataPaths, zip_path: &Path) -> AppResult<RestoreBackupResult>

## Tests
Write first, in `crates\services\tests\backup_restore.rs` (`#![allow(clippy::unwrap_used,
clippy::expect_used)]`, tempdir, `paths = resolve_data_paths(dir, None)`). Copy `seed_library`
and `clock` from `backup_create.rs`.
- `backup_restore_keeps_machine_settings` (React lines 106-123): backup without media; overwrite
  `songs/grace/lyrics.txt` with `CORRUPTED OVERWRITE` and `settings.machine.json` with
  `{"schemaVersion":1,"outputMonitor":"display-new-pc"}`; restore -> restored_files >= 10,
  source_path == the zip path (absolute), include_media false; lyrics contain
  `Title: Amazing Grace`; machine settings still contain `display-new-pc`.
- `backup_restore_entry_filter`: `is_allowed_restore_entry`: `songs/a/lyrics.txt` true,
  `media.json` true, `Media/x.png` true, `SETTINGS.LIBRARY.JSON` true, `settings.machine.json`
  false, `library.lock` false, `bibles/kjv.sqlite` false, `other/x` false, `session.recovery.json` false.
- `backup_restore_errors`: missing zip -> NotFound starting `Backup file not found: `; a zip
  (made with `create_zip_buffer`) holding only `other/x.txt` -> CorruptData
  `Selected ZIP archive does not contain any recognizable presenting-app library files.`; a
  non-zip file -> CorruptData.
- `backup_restore_media_flag`: backup with media, delete `media/loop.mp4`, restore ->
  include_media true and the file is back with bytes `FAKE_VIDEO_DATA`.
Vectors verified: React backup.test.ts 3 passed (vitest) 2026-12-20; filter rules from React
lines 263-276.

## Port notes
- Filter (React lines 263-276) on the lowercased name: blocked set, `bibles/` prefix, canonical
  root file, else top folder in the canonical subdirs or `media`.
- Read the zip (`absolute` path); read error -> NotFound `Backup file not found: "<path>"`;
  `extract_zip_entries`; none allowed -> CorruptData message above.
- Each entry: `sanitize_zip_entry_name`, target = library_dir joined with it; if the target does
  not start with library_dir -> InvalidInput `Blocked backup restore path outside library: "<name>"`;
  `create_dir_all(parent)`; `presenting_infra::json::mark_self_write(&target, Duration::from_secs(4))`;
  write `<target>.tmp.<pid>.<ms>.<count>` then rename; delete temp on error.
- include_media = any restored name starting `media/`.

## Edits outside the new code
- None.

## Out of scope
- UI confirm flow (card 115).
