# Card 054: session.recovery.json read / write / clear (services)
Milestone: M33 (crash recovery)
Tier: small
Size: large
Crate: presenting-services
Filter: recovery_file_
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\services\src\recovery.rs (new)
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\services\src\lib.rs
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\services\tests\recovery.rs (new)

Needs card 154 done (`presenting_core::recovery::RecoverySessionSnapshot`).

## Goal
`read_recovery_session`, `write_recovery_session` and `clear_recovery_session` behave like React's
`services/recovery.ts`: a missing or corrupt file reads as `None`, writes are atomic.

## Read (React, read only, only these lines)
- C:\Users\yahuariel\Documents\Code\presenting-app\src\main\services\recovery.ts lines 13-90
- C:\Users\yahuariel\Documents\Code\presenting-app\tests\main\services\recovery.test.ts lines 15-68
- Rust: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\core\src\recovery.rs (card 154);
  crates\infra\src\json.rs lines 125-200 (`write_json_atomic`, `read_json`)

## Rust shape (copy signatures exactly)
    pub const CURRENT_RECOVERY_SCHEMA_VERSION: u32 = 1;
    /// `None` when the file is missing, corrupt, too new, or not a valid snapshot (never fails).
    #[must_use] pub fn read_recovery_session(paths: &DataPaths) -> Option<RecoverySessionSnapshot>
    /// Writes with `schemaVersion` 1; an empty `saved_at` becomes `format_iso_timestamp(now_ms)`.
    pub fn write_recovery_session(paths: &DataPaths, snapshot: &RecoverySessionSnapshot, now_ms: i64) -> AppResult<()>
    /// Delete the file; a missing file is fine (React `clearRecoverySession` and `...Sync`).
    pub fn clear_recovery_session(paths: &DataPaths)

## Tests
Write first, in `crates\services\tests\recovery.rs` (`#![allow(clippy::unwrap_used,
clippy::expect_used)]`, tempdir, `paths = resolve_data_paths(dir, None)`).
`snap()` = React lines 33-45: schema 1, saved_at `2026-12-14T13:00:00.000Z`, playlist
`sunday-morning`, item `item-2`, kind `RecoveryDeckKind::Song`, slug `amazing-grace`, slide 2,
output = `create_initial_output_state(BackgroundPriority::Slide, None, None,
Some(InitialOutputMode::Black), 0.0)` with `content` id `s2`, lines
`["I once was lost, but now am found"]` and `rev: 7`.
- `recovery_file_write_read_clear` (React lines 31-60): read -> None; write `snap()`; read ->
  Some with playlist `sunday-morning`, slug `amazing-grace`, content lines as above; clear; read
  -> None; write again, clear, clear again (no panic), read -> None.
- `recovery_file_corrupt_is_none` (lines 62-65): file text `{corrupt json!!!` -> None.
- `recovery_file_fills_saved_at_and_version`: `snap()` with `saved_at: ""` and `schema_version: 0`,
  `now_ms = 1_797_156_000_000` -> file JSON `savedAt` == `2026-12-13T10:00:00.000Z`,
  `schemaVersion` == 1.
- `recovery_file_invalid_shape_is_none`: file `{"schemaVersion":1,"savedAt":5,"outputState":{}}`
  -> None; file `{"schemaVersion":2,...snap JSON}` (schema too new) -> None.
Vectors verified: React recovery.test.ts 2 passed (vitest) 2026-12-20; ms for
`2026-12-13T10:00:00.000Z` from card 040 (node `Date.parse`).

## Port notes
- Read: `read_json::<RecoverySessionSnapshot, _>(&paths.recovery_file, |v| migrate_json(v, 1,
  &[step0]).map(|(v, _)| v))` (step0 returns the object unchanged; `migrate_json` sets the
  version); any `Err` -> `None`. Typed deserialize replaces React's `isValidRecoverySnapshot`.
- Write: clone, set `schema_version = 1`, fill an empty `saved_at`, then
  `write_json_atomic(&paths.recovery_file, &payload, SELF_WRITE_TTL)`.
- Clear: `let _ = fs::remove_file(..)`.

## Edits outside the new code
- crates\services\src\lib.rs: add `pub mod recovery;` (alphabetical).

## Out of scope
- When to save (ui card 116); Cargo.toml.
