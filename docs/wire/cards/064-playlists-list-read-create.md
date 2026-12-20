# Card 064: list, read and create service playlists (services::playlists)
Milestone: M5 (service plan persistence)
Tier: small
Size: large
Crate: presenting-services
Filter: playlist_read_
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\services\src\playlists.rs (new)
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\services\src\lib.rs
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\services\tests\playlists_read.rs (new)

## Goal
`list_playlists`, `read_playlist` and `create_playlist` handle `<library>/playlists/<id>.json`
like React's `playlists.ts` (migration, normalization, corrupt files listed not fatal, sort).

## Read (React, read only, only these lines)
- C:\Users\yahuariel\Documents\Code\presenting-app\src\main\services\playlists.ts lines 20-170
- C:\Users\yahuariel\Documents\Code\presenting-app\tests\main\services\playlists.test.ts lines 26-90 (create/list/read part), 101-111
- Rust: crates\core\src\service.rs (`ServiceItem`, `ServicePlaylist`, `ServicePlaylistSummary`, `PlaylistListResult`)

## Rust shape (copy signatures exactly)
    pub const CURRENT_PLAYLIST_SCHEMA_VERSION: u32 = 1;
    /// `<playlists_dir>/<id>.json` if `id` matches `^[a-z0-9][a-z0-9_-]*$` (ASCII case-insensitive),
    /// else InvalidInput `Invalid playlist id: "<id>"`.
    pub fn playlist_file_path(paths: &DataPaths, playlist_id: &str) -> AppResult<PathBuf>
    /// React `sanitizePlaylistSlug` with the 6-char suffix passed in (tests pass a fixed one).
    #[must_use] pub fn sanitize_playlist_slug(raw_name: &str, short_id: &str) -> String
    /// 6 random lowercase hex chars (React `crypto.randomUUID().slice(0, 6)`).
    #[must_use] pub fn random_short_id() -> String
    pub fn list_playlists(paths: &DataPaths) -> AppResult<PlaylistListResult>
    pub fn read_playlist(paths: &DataPaths, playlist_id: &str) -> AppResult<ServicePlaylist>
    pub fn create_playlist(paths: &DataPaths, name: &str, items: &[ServiceItem]) -> AppResult<ServicePlaylist>

## Tests
Write first, in `crates\services\tests\playlists_read.rs` (`#![allow(clippy::unwrap_used,
clippy::expect_used)]`, tempdir, `paths = resolve_data_paths(dir, None)`). `mixed_items()` =
the 4 items of React lines 33-75, built from `serde_json::from_value(json!([...]))`.
- `playlist_read_create_list_read` (React lines 26-90 up to the read): empty list ->
  `{playlists: [], corrupt_count: 0}`; `create_playlist("Sunday Morning Service", mixed)` -> name,
  schema 1, 4 items; list -> 1 playlist, item_count 4, corrupt 0; `read_playlist(id)` -> item ids
  `["item-1","item-2","item-3","item-4"]`, item 4 note `Pastor steps up — dim house lights`.
- `playlist_read_corrupt_listed` (lines 101-111): create `Valid Service`; write `broken.json` =
  `{not valid json` -> corrupt_count 1; a summary named `Valid Service` with corrupt not true;
  a summary id `broken` with corrupt Some(true), name `broken`, updated_at `""`.
- `playlist_read_slug_and_ids`: `sanitize_playlist_slug("Sunday Morning Service!", "abc123")` ==
  `sunday-morning-service-abc123`; `("  ", "abc123")` == `service-abc123`; a 50-char name `a`×50 ->
  40 `a` + `-abc123`; `random_short_id()` is 6 chars of `0-9a-f`; `playlist_file_path("../x")`
  InvalidInput; created id starts with `sunday-morning-service-` and has 6 more chars.
- `playlist_read_migrates_v0`: file `old.json` = `{"schemaVersion":0,"name":"  Old  ","items":"x"}`
  -> `read_playlist("old")`: id `playlist` (set by the v0 migrator), name `Old`, items `[]`; the
  file is rewritten with schemaVersion 1.
- `playlist_read_sorted`: write `a.json` (`updatedAt` `2026-12-01T00:00:00.000Z`, name `A`) and
  `b.json` (`2026-12-02T00:00:00.000Z`, name `B`), both valid schema 1 -> ids `["b","a"]`.
Vectors verified: React playlists.test.ts 2 passed (vitest) 2026-12-20; migrator output from React
lines 23-32 then `normalizePlaylist` (lines 63-72).

## Port notes
- Read: `read_json::<Value, _>` + `migrate_json(v, 1, &[step0])`; step0 as React lines 24-31
  (now ISO via `format_iso_timestamp`). Normalize as React lines 63-72 on the JSON (id safe else
  the file id; name trimmed else `Untitled Service`; times string else now; items array else
  `[]`), then deserialize `ServicePlaylist`. Write back if migrated.
- List: `create_dir_all(playlists_dir)`; files ending `.json` (case-insensitive); id = file name
  without `.json`; corrupt -> summary `{id, name: id, item_count 0, updated_at "", corrupt
  Some(true), error_message}`; sort: non-corrupt first, `updated_at` descending, then name.
- Create: name trimmed or `Sunday Service`; id = `sanitize_playlist_slug(name, &random_short_id())`;
  slug rule: lowercase, runs of non `[a-z0-9]` -> `-`, trim `-`, first 40 chars; empty ->
  `service-<id6>`.
- `random_short_id`: `rand` crate, `format!("{:06x}", rand::random::<u32>() & 0x00ff_ffff)`.

## Edits outside the new code
- crates\services\src\lib.rs: add `pub mod playlists;` (alphabetical).
- Cargo.toml: done by the card writer (`rand` in the workspace and presenting-services).

## Out of scope
- Save and delete (card 065).
