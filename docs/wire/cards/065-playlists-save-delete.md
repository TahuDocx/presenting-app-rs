# Card 065: save and delete service playlists (services::playlists)
Milestone: M5 (service plan persistence)
Tier: small
Size: base
Crate: presenting-services
Filter: playlist_write_
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\services\src\playlists.rs
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\services\tests\playlists_write.rs (new)

Needs card 064 done.

## Goal
`save_playlist` and `delete_playlist` behave like React (`updatedAt` bumped, name defaulted,
missing file -> NotFound).

## Read (React, read only, only these lines)
- C:\Users\yahuariel\Documents\Code\presenting-app\src\main\services\playlists.ts lines 172-214
- C:\Users\yahuariel\Documents\Code\presenting-app\tests\main\services\playlists.test.ts lines 81-98

## Rust shape (copy signatures exactly; append to playlists.rs)
    pub fn save_playlist(paths: &DataPaths, playlist: &ServicePlaylist) -> AppResult<ServicePlaylist>
    pub fn delete_playlist(paths: &DataPaths, playlist_id: &str) -> AppResult<()>

## Tests
Write first, in `crates\services\tests\playlists_write.rs` (`#![allow(clippy::unwrap_used,
clippy::expect_used)]`, tempdir, `paths = resolve_data_paths(dir, None)`). Copy `mixed_items()`
from `playlists_read.rs`.
- `playlist_write_reorder_and_delete` (React lines 81-98): create with the 4 items, read,
  save with items order `[1,0,2,3]` -> ids `["item-2","item-1","item-3","item-4"]`; read again
  gives the same order; delete; list is empty.
- `playlist_write_defaults`: save a playlist with name `"   "` and `created_at` `""` -> name
  `Untitled Service`, created_at non-empty, updated_at non-empty and >= the old updated_at text.
- `playlist_write_delete_errors`: `delete_playlist("nope")` -> NotFound `Playlist not found: "nope"`;
  `delete_playlist("../x")` -> InvalidInput; `save_playlist` with id `bad id` -> InvalidInput.
Vectors verified: React playlists.test.ts 2 passed (vitest) 2026-12-20.

## Port notes
- Save: path via `playlist_file_path` (validates id); write `{schema 1, id, name trimmed or
  Untitled Service, created_at or now, updated_at now, items cloned}` with `write_json_atomic`.
- Delete: `fs::remove_file`; NotFound -> NotFound message above; other -> IoError
  `Failed to delete playlist "<id>".` with detail.

## Edits outside the new code
- None.

## Out of scope
- Service plan list operations (core::service_plan is done).
