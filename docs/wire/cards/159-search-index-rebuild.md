# Card 159: library.sqlite search schema, record writes and full rebuild (services)
Milestone: M15 (library search)
Tier: small
Size: large
Crate: presenting-services
Filter: search_rebuild_
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\services\src\search.rs (new)
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\services\src\lib.rs
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\services\tests\search_rebuild.rs (new)

Needs cards 078 and 158 done (`presenting_core::search`).

## Goal
`rebuild_search_index` deletes `library.sqlite` and indexes every song folder and presentation
on disk into the same `library_fts` / `library_hashes` / `library_meta` tables as React's
`search.ts`, so both apps can share the file.

## Read (React, read only, only these lines)
- C:\Users\yahuariel\Documents\Code\presenting-app\src\main\services\search.ts lines 140-359
- Rust: crates\infra\src\db.rs lines 1-60 (`open_database`), crates\infra\src\error.rs lines 20-40
  (`from_sqlite`), crates\core\src\search.rs (`IndexedRecord`, extract fns, `search_item_key`)

## Rust shape (copy signatures exactly)
    pub const SEARCH_DB_SCHEMA_VERSION: i64 = 1;
    /// React `isCorruptSqliteError`: code CorruptData, or message/detail contains (ASCII case-insensitive)
    /// one of SQLITE_CORRUPT, SQLITE_NOTADB, "database disk image is malformed", "file is not a database", "no such table".
    #[must_use] pub fn is_corrupt_sqlite_error(err: &AppError) -> bool
    pub fn open_writable_search_db(paths: &DataPaths) -> AppResult<rusqlite::Connection>
    pub fn upsert_record(conn: &rusqlite::Connection, record: &IndexedRecord) -> AppResult<()>
    pub fn delete_record(conn: &rusqlite::Connection, item_key: &str) -> AppResult<()>
    /// `"<mtimeMs>:<size>|<mtimeMs>:<size>"` of song.json and lyrics.txt; None if either is missing.
    #[must_use] pub fn file_stamp_for_song(paths: &DataPaths, slug: &str) -> Option<String>
    /// `"<mtimeMs>:<size>"` of presentation.json; None if missing.
    #[must_use] pub fn file_stamp_for_presentation(paths: &DataPaths, slug: &str) -> Option<String>
    #[must_use] pub fn read_song_record_from_disk(paths: &DataPaths, slug: &str) -> Option<IndexedRecord>
    #[must_use] pub fn read_presentation_record_from_disk(paths: &DataPaths, slug: &str) -> Option<IndexedRecord>
    /// Sorted subfolder names matching `^[a-z0-9][a-z0-9-]*$`; a missing folder gives `[]`.
    #[must_use] pub fn list_subdir_slugs(dir: &Path) -> Vec<String>
    pub fn rebuild_search_index(paths: &DataPaths) -> AppResult<RebuildSearchIndexResult>

## Tests
Write first, in `crates\services\tests\search_rebuild.rs` (`#![allow(clippy::unwrap_used,
clippy::expect_used)]`, tempdir, `paths = resolve_data_paths(dir, None)`). Helpers in the test
file: `write_song(paths, slug, meta_json, lyrics)` writes `songs/<slug>/song.json` and
`lyrics.txt`; `write_pres(paths, slug, json)` writes `presentations/<slug>/presentation.json`;
`fts_slugs(paths, match_expr)` opens `paths.library_db` and returns `SELECT slug FROM library_fts
WHERE library_fts MATCH ?1 ORDER BY slug`.
- `search_rebuild_indexes_songs_and_presentations` (React search.test.ts lines 43-63, 103-114):
  songs `kasih-setia` (`{"schemaVersion":1,"title":"Kásih Setia","author":"Wira Negara","tags":["Penyembahan"],"collections":[]}`,
  lyrics `"[Verse 1]\nTuhan sungguh baik\nDalam hidupku"`) and `amazing-grace`
  (`{"schemaVersion":1,"title":"Amazing Grace","author":"John Newton","tags":["Hymn"],"collections":[]}`,
  lyrics `"[Verse 1]\nAmazing grace how sweet the sound\n[Chorus]\nKasih Tuhan kekal selamanya"`),
  presentation `sunday-announcements` (`{"schemaVersion":1,"slug":"sunday-announcements","title":"Sunday Announcements","tags":["Announcements","Youth"],"collections":[],"sections":[{"id":"sec-1","label":"Slide 1","type":"other","slides":[{"id":"s1","lines":["Youth Camp Registration closes Friday"]}]}],"createdAt":"","updatedAt":""}`)
  -> result songs 2, presentations 1; `fts_slugs("\"kasih\"*")` == `["amazing-grace","kasih-setia"]`;
  `"\"newton\"*"` -> `["amazing-grace"]`; `"\"penyembahan\"*"` -> `["kasih-setia"]`;
  `"\"youth\"* \"camp\"*"` -> `["sunday-announcements"]`.
- `search_rebuild_skips_bad_entries`: also a folder `Bad_Name` (not a safe slug), a song with
  `schemaVersion` 0, a song with no `lyrics.txt`, a presentation without `sections` -> counts
  count only the valid ones (2 songs, 1 presentation from the test above).
- `search_rebuild_replaces_corrupt_db`: write `not-a-valid-sqlite-database` to
  `paths.library_db`, then rebuild -> Ok, songs 2; `PRAGMA user_version` == 1;
  `SELECT value FROM library_meta WHERE key = 'schemaVersion'` == `"1"`.
- `search_rebuild_stamps`: `file_stamp_for_song` of `kasih-setia` is Some, contains one `|`,
  and equals the `stamp` column of `library_hashes` for `song:kasih-setia`;
  `file_stamp_for_song` of a missing slug == None.
- `search_rebuild_corrupt_error_check`: `AppError::new(IoError, "x").with_detail("SQLITE_NOTADB: file is not a database")`
  -> true; `AppError::new(IoError, "no such table: library_fts")` -> true;
  `AppError::new(CorruptData, "y")` -> true; `AppError::new(IoError, "disk full")` -> false.
Vectors verified: React search.test.ts 6 passed (vitest) 2026-12-20 (same songs, queries and
expected slugs; React builds the files with storage, this card writes them directly).

## Port notes
- Schema: copy React lines 141-166 into one `execute_batch` (with `'1'` / `= 1` filled in).
- `open_writable_search_db`: `create_dir_all(library_dir)`, `presenting_infra::db::open_database`;
  `user_version != 1` -> init schema; else if no `library_fts` table in `sqlite_master` -> init.
- `upsert_record` / `delete_record`: the three SQL statements of React lines 205-226 with `?1..`
  params; map errors with `presenting_infra::error::from_sqlite`.
- Read from disk: unsafe slug -> None; song: `read_json::<SongMeta-like Value>` with
  `migrate_json(v, 1, &[])`, title must be a string; tags = string items of `tags`;
  `max_lines_per_slide` from meta, default 2; any error -> None. Presentation: title string and
  `sections` array required; deserialize to `Presentation` with `slug` set; error -> None.
- Stamp mtime: `metadata.modified()` -> ms since UNIX epoch as `f64` (`as_secs_f64() * 1000.0`),
  printed with `{}`; size with `{}`.
- Rebuild: remove `library.sqlite`, `-wal`, `-shm` (ignore errors), collect records (songs first,
  then presentations, each in sorted slug order), open, write all in one transaction
  (`conn.unchecked_transaction()`), return counts and elapsed ms.

## Edits outside the new code
- crates\services\src\lib.rs: add `pub mod search;` (alphabetical).
- Cargo.toml: done by the card writer (`rusqlite.workspace = true` in presenting-services).

## Out of scope
- Sync, single upserts, removal (card 160); queries (card 161).
