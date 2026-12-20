# Card 073: import media by reference, copy into the media folder, remove reference (services::media)
Milestone: M5 (media library)
Tier: small
Size: large
Crate: presenting-services
Filter: media_import_
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\services\src\media.rs
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\services\tests\media_import.rs (new)

Needs cards 072 and 048 done.

## Goal
`import_media_files`, `copy_media_into_folder` and `remove_media_item` match React: probe and
register files without moving them, copy an outside file in with `-1`, `-2` name suffixes, and
remove only the reference.

## Read (React, read only, only these lines)
- C:\Users\yahuariel\Documents\Code\presenting-app\src\main\services\media.ts lines 148-168, 195-307, 483-501
- C:\Users\yahuariel\Documents\Code\presenting-app\tests\main\services\media.test.ts lines 23-26, 41-94, 143-156
- Rust: `presenting_infra::media_probe::probe_media_file` (card 048); crates\services\src\media.rs (card 072);
  `presenting_core::media::ImportMediaResult`

## Rust shape (copy signatures exactly; append to media.rs)
    /// `media-` + 8 random lowercase hex chars (React `crypto.randomUUID().slice(0, 8)`).
    #[must_use] pub fn new_media_id() -> String
    /// First free `<base><ext>`, then `<base>-1<ext>`, `-2`, ...; creates `target_dir`.
    pub fn resolve_unique_destination_path(target_dir: &Path, base_name: &str, ext_name: &str) -> AppResult<PathBuf>
    pub fn import_media_files(paths: &DataPaths, file_paths: &[String], media_folder_setting: Option<&str>, collection: Option<&str>) -> AppResult<ImportMediaResult>
    pub fn copy_media_into_folder(paths: &DataPaths, media_id: &str, media_folder_setting: Option<&str>) -> AppResult<MediaLibrarySnapshot>
    pub fn remove_media_item(paths: &DataPaths, media_id: &str, media_folder_setting: Option<&str>) -> AppResult<MediaLibrarySnapshot>

## Tests
Write first, in `crates\services\tests\media_import.rs` (`#![allow(clippy::unwrap_used,
clippy::expect_used)]`; two tempdirs `lib` and `ext`; `paths = resolve_data_paths(lib, None)`).
`TINY_PNG` = the 68 bytes of hex
`89504e470d0a1a0a0000000d4948445200000001000000010804000000b51c0c020000000b4944415478da63fcff1f0003030200efa2a75b0000000049454e44ae426082`.
- `media_import_inside_outside` (React lines 41-72): `inside.png` in `media_dir`, `outside.png`
  in `ext`; import both with collection `Stills` -> 2 imported, 2 items; inside: outside flag
  false, collections contain `Stills`; outside: flag true, url starts `media://local/`; ids start
  `media-` and have 14 chars.
- `media_import_copy_with_collision` (lines 74-94): `media_dir/backdrop.png` exists; import
  `ext/backdrop.png` (no collection) -> outside true; `copy_media_into_folder` -> same id, outside
  false, parent == `absolute(media_dir)`, file name `backdrop-1.png`, the file exists, the
  original still exists.
- `media_import_dedup_and_defaults`: importing the same path twice keeps 1 item and adds a new
  collection to it on the second call (`Easter`); an image imported with no collection gets
  `["Stills"]`; collection `All Media` is not added to `collections`; blank paths are skipped.
- `media_import_remove_keeps_file` (lines 143-156 part): import `ext/cross.png`, remove it ->
  items `[]`, the file still exists; removing again -> NotFound `Media item not found: "<id>"`.
- `media_import_copy_errors`: copy of unknown id -> NotFound; an outside item whose file was
  deleted -> NotFound starting `Source media file is missing on disk: `; an inside item -> the
  snapshot unchanged (no copy).
Vectors verified: React media.test.ts 5 passed (vitest) 2026-12-20; `TINY_PNG` hex from node
`Buffer.from(<React base64>, 'base64')` 2026-12-20.

## Port notes
- Import (React lines 199-270): collection trimmed; if non-empty and not `All Media`/`Outside`,
  add it to `collections` when missing. Each trimmed non-empty path -> absolute; an existing
  record with the same path (Windows: case-insensitive compare) gets the collection appended
  (when valid and missing) and its id recorded; else `probe_media_file` and a new record (default
  collection = the valid collection, else `["Stills"]` for images, else `[]`; `added_at` = now
  ISO; name = file name). Write `media.json`, build the snapshot, `imported` = snapshot items whose
  id was recorded (snapshot order).
- Copy (React lines 276-307): unknown id -> NotFound; inside -> snapshot; missing source ->
  NotFound; dest = `resolve_unique_destination_path(folder, stem, ".ext")`; `fs::copy`; update the
  record's path and name; write.
- Remove: filter by id; nothing removed -> NotFound; write.
- `new_media_id`: `format!("media-{:08x}", rand::random::<u32>())`.

## Edits outside the new code
- None.

## Out of scope
- Collections, loop, transcode (card 074).
