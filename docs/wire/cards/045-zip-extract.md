# Card 045: zip reader with name guard and integrity check (infra::archive)
Milestone: M33 (library backup / restore)
Tier: small
Size: base
Crate: presenting-infra
Filter: archive::tests::zip_extract_
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\infra\src\archive.rs

## Goal
`extract_zip_entries` returns every file entry (name sanitized, directories skipped) of a zip made
by React's `createZipBuffer` or by card 044, and fails with `CorruptData` on damaged archives.

## Read (React, read only, only these lines)
- C:\Users\yahuariel\Documents\Code\presenting-app\src\main\infra\zip.ts lines 171-262
- C:\Users\yahuariel\Documents\Code\presenting-app\tests\main\infra\zip.test.ts lines 10-53
- C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\infra\src\archive.rs (card 044)

## Rust shape (copy signatures exactly)
    pub fn extract_zip_entries(zip_buf: &[u8]) -> AppResult<Vec<ZipEntry>>

## Tests
Add to the existing `mod tests` in archive.rs.
`REACT_ZIP_HEX` (313 bytes, made by React `createZipBuffer` for `songs/a.txt` =
`"hello hello hello hello"`, `empty.txt` = empty, `b.bin` = `[0, 1, 255]`), one line:

    const REACT_ZIP_HEX: &str = "504b030414000008080000508d5de3513d8d0a000000170000000b000000736f6e67732f612e747874cb48cdc9c957c8402701504b030414000008000000508d5d00000000000000000000000009000000656d7074792e747874504b030414000008000000508d5dde0758cb030000000300000005000000622e62696e0001ff504b0102140014000008080000508d5de3513d8d0a000000170000000b0000000000000000000000000000000000736f6e67732f612e747874504b0102140014000008000000508d5d000000000000000000000000090000000000000000000000000033000000656d7074792e747874504b0102140014000008000000508d5dde0758cb030000000300000005000000000000000000000000005a000000622e62696e504b05060000000003000300a3000000800000000000";

Decode it with a small test helper (`u8::from_str_radix` per 2 hex chars).
- `zip_extract_reads_react_archive`: 3 entries, names `songs/a.txt`, `empty.txt`, `b.bin`, data
  `b"hello hello hello hello"`, empty, `[0, 1, 255]`.
- `zip_extract_round_trips_card_044`: the 4 entries of card 044's round-trip test, through
  `create_zip_buffer` then `extract_zip_entries`: same names in order, same bytes.
- `zip_extract_rejects_corrupt`: (React lines 41-52) zip of one entry
  `settings.library.json` = `{"theme":"dark","backupKeepN":10}`; flip byte at offset
  `30 + "settings.library.json".len() + 2` with `^ 0xff` -> `Err` code `CorruptData`;
  `b"not a zip file at all"` -> `Err` code `CorruptData`; `b"short"` -> `Err` code `CorruptData`.
- `zip_extract_rejects_traversal_name`: copy of `REACT_ZIP_HEX` bytes with the 5 bytes of
  `b.bin` in both places replaced by `../bb` -> `Err` code `InvalidInput` (from the sanitizer).
Vectors verified: React zip.test.ts 2 passed (vitest) 2026-12-20; `REACT_ZIP_HEX` printed by node 26
(esbuild bundle of zip.ts, `createZipBuffer(..., new Date(2026, 11, 13, 10, 0, 0))`) 2026-12-20.
Dry run (zip 9.10, scratch crate, 2026-12-20): the React fixture reads back as listed; the `../bb`
copy reads with name `../bb` (so the sanitizer is what rejects it); flipped byte -> read error
"Invalid checksum"; junk and `short` -> open error "Could not find EOCD"; a zip written with the
card 044 options is read by React's `extractZipEntries` (node).

## Port notes
- `::zip::ZipArchive::new(Cursor::new(zip_buf))`; open error -> `CorruptData`
  "Backup file is not a valid ZIP archive (missing EOCD)." (detail = error text).
- For `i in 0..archive.len()`: `by_index(i)` error -> `CorruptData`; in zip 9 `file.name()`
  returns `Result<Cow<str>, ZipError>` (error -> `CorruptData`); skip names ending in `/`;
  `sanitize_zip_entry_name(name)?` (keeps `InvalidInput`); `read_to_end`; a read error (CRC
  mismatch, bad deflate) -> `CorruptData` "ZIP CRC32 integrity check failed for \"<name>\"."
- Return entries in archive order.

## Edits outside the new code
- None.

## Out of scope
- Writing files to disk (card 071); Cargo.toml.
