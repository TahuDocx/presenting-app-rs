# Card 044: zip entry name guard and zip writer (infra::archive)
Milestone: M33 (library backup / restore)
Tier: small
Size: large
Crate: presenting-infra
Filter: archive::tests::zip_write_
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\infra\src\archive.rs (new)
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\infra\src\lib.rs

## Goal
`sanitize_zip_entry_name` returns or rejects exactly what React's `sanitizeZipEntryName` does, and
`create_zip_buffer` packs entries into a standard zip (via the `zip` crate) that React's
`extractZipEntries` can read (stored or deflate, no zip64, UTF-8 names).

## Read (React, read only, only these lines)
- C:\Users\yahuariel\Documents\Code\presenting-app\src\main\infra\zip.ts lines 9-17, 54-104
- C:\Users\yahuariel\Documents\Code\presenting-app\tests\main\infra\zip.test.ts lines 10-39

## Rust shape (copy signatures exactly)
Module name `archive` (the crate `zip` keeps its name); inside, refer to the crate as `::zip::`.

    /// One file of an archive (React `ZipEntryInput` / `ZipEntry`).
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct ZipEntry { pub name: String, pub data: Vec<u8> }

    /// Local date/time written into each entry (DOS format, 2 s steps). Default = 1980-01-01 00:00:00.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct ZipTime { pub year: u16, pub month: u8, pub day: u8, pub hour: u8, pub minute: u8, pub second: u8 }
    impl Default for ZipTime { fn default() -> Self }

    pub fn sanitize_zip_entry_name(raw_name: &str) -> AppResult<String>
    pub fn create_zip_buffer(entries: &[ZipEntry], time: ZipTime) -> AppResult<Vec<u8>>

## Tests
Write first, at the end of archive.rs, `#[cfg(test)] mod tests` with
`#[allow(clippy::unwrap_used, clippy::expect_used)]`.
- `zip_write_sanitize_accepts`: `songs\\grace\\lyrics.txt` -> `songs/grace/lyrics.txt`;
  `" songs//./a.txt "` -> `songs/a.txt`; `a\\b` -> `a/b`; `./x` -> `x`; `a/./b/` -> `a/b`;
  `a/..b` -> `a/..b` (Rust literals as written).
- `zip_write_sanitize_rejects`: each gives `Err` with code `InvalidInput`: `../outside.txt`,
  `songs/../../evil.json`, `/etc/passwd`, `C:\\Windows\\system.ini`, `..`, `.`, `c:x`, `/a`,
  `"\0a"`, `""`, `"  "`. Messages: `""` -> `ZIP entry name cannot be empty.`; `"\0a"` ->
  `ZIP entry name is invalid.`; `/a` -> `ZIP entry path must be relative: "/a"`; `..` ->
  `ZIP entry path traversal blocked: ".."`.
- `zip_write_round_trip_with_zip_crate`: `create_zip_buffer` of 4 entries
  (`songs/amazing-grace/lyrics.txt` = `"Title: Amazing Grace\n[Verse 1]\nKasih setia — éàü\n"`,
  `songs/amazing-grace/song.json` = `{"schemaVersion":1,"title":"Amazing Grace"}`,
  `media/sample.bin` = `[0x00, 0x01, 0xff, 0x42, 0x89, 0x50, 0x4e, 0x47]`, `empty.txt` = empty),
  `ZipTime::default()`; bytes 0..4 == `b"PK\x03\x04"`; read back with
  `::zip::ZipArchive::new(Cursor::new(buf))`: 4 files, names in that order, each data equal.
- `zip_write_rejects_bad_name`: `create_zip_buffer(&[ZipEntry{name: "../x".into(), data:
  vec![]}], ZipTime::default())` is `Err` with code `InvalidInput`.
Vectors verified: React zip.test.ts 2 passed (vitest) 2026-12-20; sanitize extras from node 26
(esbuild bundle of zip.ts) 2026-12-20.

## Port notes
- Sanitize order (React lines 57-77): contains `\0` -> invalid; replace `\` with `/`, trim; empty
  -> empty; starts with `/` or matches `^[A-Za-z]:` -> must be relative; segments = split `/`,
  drop empty and `.`; none left or any `..` -> traversal blocked; join with `/`.
  All errors `AppError::new(AppErrorCode::InvalidInput, msg)`; `raw_name` (not trimmed) goes in
  the quotes.
- Writer: `::zip::ZipWriter::new(Cursor::new(Vec::new()))`; per entry options
  `SimpleFileOptions::default()` with `.compression_method(Deflated)` for non-empty data and
  `Stored` for empty data, `.last_modified_time(DateTime::from_date_and_time(..))` and
  `.large_file(false)`; `start_file(safe_name, opts)`, `write_all(data)`; `finish()`, then
  `into_inner()`. Map every `ZipError` / io error to `AppErrorCode::IoError` "Failed to write ZIP
  archive." with the error text as detail.
- Rust `trim` and JS `trim` differ only on `\u{FEFF}`; accepted.

## Edits outside the new code
- crates\infra\src\lib.rs: add `pub mod archive;` before `pub mod config;`.
- Cargo.toml: already done by the card writer (`zip` in the workspace and presenting-infra).

## Out of scope
- Reading archives (card 045); backup files (card 070); Cargo.toml.
