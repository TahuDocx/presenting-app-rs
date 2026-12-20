# Card 072: media.json load, media folder rules, media:// URLs and snapshot (services::media)
Milestone: M5 (media library)
Tier: small
Size: large
Crate: presenting-services
Filter: media_list_
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\services\src\media.rs (new)
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\services\src\lib.rs
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\services\tests\media_list.rs (new)

## Goal
`list_media`, `load_media_file`, `build_media_snapshot`, `path_to_media_url`,
`is_path_inside_dir`, `resolve_effective_media_folder`, `get_registered_media_file_paths` and
`get_media_item_file_path` match React's `media.ts` (default collections, migration, inside /
outside flag, missing-on-disk flag, URL encoding).

## Read (React, read only, only these lines)
- C:\Users\yahuariel\Documents\Code\presenting-app\src\main\services\media.ts lines 23-193, 471-481
- C:\Users\yahuariel\Documents\Code\presenting-app\tests\main\services\media.test.ts lines 41-48, 140-160
- Rust: crates\core\src\media.rs (`MediaRecord`, `MediaItem`, `MediaLibraryFile`, `MediaLibrarySnapshot`)

## Rust shape (copy signatures exactly)
    pub const CURRENT_MEDIA_SCHEMA_VERSION: u32 = 1;
    pub const DEFAULT_MEDIA_COLLECTIONS: [&str; 3] = ["Backgrounds", "Foregrounds", "Stills"];
    #[must_use] pub fn resolve_effective_media_folder(paths: &DataPaths, media_folder_setting: Option<&str>) -> PathBuf
    #[must_use] pub fn path_to_media_url(abs_path: &Path) -> String
    #[must_use] pub fn is_path_inside_dir(candidate_path: &Path, folder_path: &Path) -> bool
    /// Missing file -> writes and returns the default library; other errors propagate.
    pub fn load_media_file(paths: &DataPaths) -> AppResult<MediaLibraryFile>
    #[must_use] pub fn build_media_snapshot(library: &MediaLibraryFile, media_folder: &Path) -> MediaLibrarySnapshot
    pub fn list_media(paths: &DataPaths, media_folder_setting: Option<&str>) -> AppResult<MediaLibrarySnapshot>
    /// Never fails: any error -> `[]`.
    #[must_use] pub fn get_registered_media_file_paths(paths: &DataPaths) -> Vec<PathBuf>
    pub fn get_media_item_file_path(paths: &DataPaths, media_id: &str) -> AppResult<PathBuf>

## Tests
Write first, in `crates\services\tests\media_list.rs` (`#![allow(clippy::unwrap_used,
clippy::expect_used)]`, tempdir, `paths = resolve_data_paths(dir, None)`).
- `media_list_defaults` (React lines 41-48): `list_media(None)` -> collections
  `["Backgrounds","Foregrounds","Stills"]`, items `[]`; `media.json` now exists with schema 1;
  `media_folder` == `absolute(paths.media_dir)`.
- `media_list_urls` (`#[cfg(windows)]`): `path_to_media_url` of `C:\Media Files\a b#c.png` ->
  `media://local/C:/Media%20Files/a%20b%23c.png`; `C:\m\ünï(1)!~*'.jpg` ->
  `media://local/C:/m/%C3%BCn%C3%AF(1)!~*'.jpg`; `D:\x\100%;?&=+,$@.mp4` ->
  `media://local/D:/x/100%25%3B%3F%26%3D%2B%2C%24%40.mp4`; `C:\m\中文.png` ->
  `media://local/C:/m/%E4%B8%AD%E6%96%87.png`.
- `media_list_inside_dir` (`#[cfg(windows)]`): (`C:\Lib\Media\a.png`, `c:\lib\media`) true;
  (`C:\Lib\Media`, `C:\Lib\Media`) true; (`C:\Lib\Media2\a.png`, `C:\Lib\Media`) false;
  (`C:\Other\a.png`, `C:\Lib\Media`) false; (`C:\Lib\Media\..\a.png`, `C:\Lib\Media`) false.
- `media_list_snapshot_flags`: `media.json` with two records (ids `m1`, `m2`; `m1` file
  `<media_dir>/in.png` that exists, `m2` file `<dir>/out/gone.png` that does not; other fields
  minimal valid) -> m1 `is_outside_media_folder` false, `missing_on_disk` false, `media_url`
  starts `media://local/`; m2 outside true, missing true; `get_registered_media_file_paths` ==
  both absolute paths; `get_media_item_file_path("m1")` ok, `("zz")` -> NotFound
  `Media item not found: "zz"`.
- `media_list_corrupt_and_migrate` (React lines 157-159): `media.json` = `{corrupt json` ->
  `list_media` Err (CorruptData); `{"schemaVersion":0}` -> default collections, items `[]`, file
  rewritten with schema 1; collections `["A","A"," ",""]` (schema 1) -> `["A"]`; `[]` -> defaults;
  `[" "]` -> `[]`.
Vectors verified: React media.test.ts 5 passed (vitest) 2026-12-20; URL and inside-dir values
printed by node 26 on Windows (esbuild bundle of media.ts) 2026-12-20.

## Port notes
- Folder: trimmed non-empty setting -> `std::path::absolute(setting)`, else
  `absolute(paths.media_dir)`.
- URL: absolute path, `\` -> `/`, drop a leading `/`, split on `/`; keep segment 0 as is when it
  is a drive (`X:`), else percent-encode like JS `encodeURIComponent` (keep ASCII alphanumerics and
  `-_.!~*'()`, encode every other UTF-8 byte as `%XX` uppercase); join `/`; prefix
  `media://local/`.
- Inside: on Windows compare lowercased absolute paths (lexically normalized: resolve `..` with
  `components()`, no disk access); inside when equal or the candidate starts with dir + separator.
- Load: `read_json::<Value>` + `migrate_json(v, 1, &[step0])` (step0 React lines 27-31); then
  collections: if the raw array is non-empty -> its unique non-blank string items (keep first,
  untrimmed spelling as React; `[" "]` gives `[]`), else the defaults; items deserialize as `Vec<MediaRecord>`; write back if migrated.
  NotFound -> write `{1, defaults, []}` and return it.
- Snapshot: per record, absolute path, `media_url`, outside flag, `missing_on_disk` = not an
  existing file.

## Edits outside the new code
- crates\services\src\lib.rs: add `pub mod media;` (alphabetical).

## Out of scope
- Import, copy, remove (card 073); collections, loop, transcode (card 074).
