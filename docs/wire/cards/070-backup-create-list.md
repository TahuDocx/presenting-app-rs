# Card 070: library backup zip create, rotate and list (services::backup)
Milestone: M33 (backup / restore)
Tier: small
Size: large
Crate: presenting-services
Filter: backup_create_
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\services\src\backup.rs (new)
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\services\src\lib.rs
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\services\tests\backup_create.rs (new)

Needs cards 044, 045 and 162 done.

## Goal
`create_library_backup`, `create_auto_close_backup`, `prune_old_backups` and
`list_library_backups` pack the canonical library text/JSON (optionally media) into zips in
`<appData>/backups` like React's `backup.ts`, keeping only the newest N `backup-*.zip`.

## Read (React, read only, only these lines)
- C:\Users\yahuariel\Documents\Code\presenting-app\src\main\services\backup.ts lines 19-261
- C:\Users\yahuariel\Documents\Code\presenting-app\tests\main\services\backup.test.ts lines 14-112
- Rust: crates\infra\src\archive.rs (cards 044-045: `ZipEntry`, `ZipTime`, `create_zip_buffer`,
  `extract_zip_entries`, `sanitize_zip_entry_name`); `presenting_core::library_types::{BackupArchiveInfo, CreateBackupOptions}`

## Rust shape (copy signatures exactly)
    /// The time of a backup: `now_ms` for `createdAt`, `local` for the file name and zip entry times
    /// (React uses local time; Rust std has no time zone, so the caller supplies it).
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct BackupClock { pub now_ms: i64, pub local: ZipTime }
    impl BackupClock {
      /// `local` = the UTC fields of `now_ms` (read them from `format_iso_timestamp(now_ms)`).
      #[must_use] pub fn utc(now_ms: i64) -> Self
    }
    /// `YYYYMMDD-HHMMSS` (React `formatBackupTimestamp`).
    #[must_use] pub fn format_backup_timestamp(local: ZipTime) -> String
    pub fn collect_library_entries(paths: &DataPaths, include_media: bool) -> AppResult<Vec<ZipEntry>>
    pub fn prune_old_backups(paths: &DataPaths, keep_n: i64)
    pub fn create_auto_close_backup(paths: &DataPaths, keep_n: i64, clock: BackupClock) -> AppResult<BackupArchiveInfo>
    pub fn create_library_backup(paths: &DataPaths, options: &CreateBackupOptions, keep_n: i64, clock: BackupClock) -> AppResult<BackupArchiveInfo>
    pub fn list_library_backups(paths: &DataPaths) -> AppResult<Vec<BackupArchiveInfo>>

## Tests
Write first, in `crates\services\tests\backup_create.rs` (`#![allow(clippy::unwrap_used,
clippy::expect_used)]`, tempdir, `paths = resolve_data_paths(dir, None)`). `seed_library(paths)`
writes every file of React lines 14-45 with the same text/bytes. `clock(s)` =
`BackupClock { now_ms: 1_797_156_000_000, local: ZipTime { year: 2026, month: 12, day: 14, hour: 12, minute: 0, second: s } }`.
- `backup_create_canonical_only` (React lines 64-89): `create_library_backup({include_media:
  false}, 10, clock(0))` -> include_media false, file under `backups_dir`, file name
  `backup-20261214-120000.zip`; its entry names contain the 11 names of React lines 73-83 and no
  `media/`, `bibles/`, `library.sqlite`, `library.lock`, `settings.machine.json`.
- `backup_create_media_and_rotation` (lines 91-104): with media -> name
  `manual-backup-with-media-20261214-120000.zip`, entries contain `media/loop.mp4`, no `bibles/`;
  5 × `create_auto_close_backup(3, clock(i))` for i in 0..5 -> `list_library_backups` has exactly
  3 names starting `backup-`, the newest three (`...120002`, `...120003`, `...120004`); plus the
  media backup.
- `backup_create_info_and_list`: info `created_at` == `2026-12-13T10:00:00.000Z`, size_bytes ==
  file size, entry_count == number of entries read back; a non-zip file `junk.zip` in
  `backups_dir` is skipped by the list; list is sorted by created_at desc then file name desc.
- `backup_create_destination_and_timestamp`: `destination_path` = `dir/out/my.zip` -> the file is
  there, name `my.zip`, no pruning; `format_backup_timestamp(ZipTime{2026,1,2,3,4,5})` ==
  `20260102-030405`; `BackupClock::utc(1_797_156_000_000).local` == `{2026,12,13,10,0,0}`.
- `backup_create_skips_tmp_names`: a file `songs/grace/x.tmp.1` is not in the entries.
Vectors verified: React backup.test.ts 3 passed (vitest) 2026-12-20; file names from React lines
44-52, 164, 193-195.

## Port notes
- Canonical lists and rules: React lines 19-33; `collect` walks a folder recursively, skipping
  names that contain `.tmp.`; entry name `<prefix>/<name>` through `sanitize_zip_entry_name`;
  root files only when they are files. Sort entries by name (`to_lowercase` key; ICU punctuation
  order differences are accepted, they only change entry order).
- Write zip atomically: `create_dir_all(parent)`, write `<dest>.tmp.<pid>.<ms>`, rename; delete the
  temp on error.
- Prune: keep = `keep_n` rounded and clamped 1..=100; files starting `backup-` and ending `.zip`
  (case-insensitive); sort by name desc then mtime desc; delete the rest, ignoring errors.
- Manual: name `manual-backup-with-media-<ts>.zip` with media, else `backup-<ts>.zip`; a trimmed
  non-empty `destination_path` -> `std::path::absolute`; prune only when no destination and no
  media.
- List: `create_dir_all(backups_dir)`; each `*.zip` file: read, `extract_zip_entries`, skip on
  error; include_media = any entry starting `media/`; `created_at` = file mtime as ISO
  (`format_iso_timestamp`); errors listing the folder -> IoError `Failed to list library backups.`

## Edits outside the new code
- crates\services\src\lib.rs: add `pub mod backup;` (alphabetical).

## Out of scope
- Restore (card 071); local time zone lookup (the app supplies `BackupClock`).
