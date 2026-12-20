# Card 157: discover installed system fonts and cache the catalog (infra)
Milestone: M11 (settings: font pickers list bundled + installed fonts)
Tier: small
Size: base
Crate: presenting-infra
Filter: fonts::tests::font_io_
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\infra\src\fonts.rs (new)
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\infra\src\lib.rs

## Goal
`list_font_catalog` returns `FontCatalog { bundled, system }` like React's `listFontCatalog`:
Windows `reg query` of the two Fonts keys, macOS/Linux font folders, cached after the first call.

## Read (React, read only, only these lines)
- C:\Users\yahuariel\Documents\Code\presenting-app\src\main\infra\fonts.ts lines 88-174
- C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\core\src\fonts.rs (card 046)

## Rust shape (copy signatures exactly)
    /// Families from font file names in `dirs` (React `discoverPosixDirFonts`); missing dirs skipped.
    #[must_use] pub fn discover_dir_fonts(dirs: &[PathBuf]) -> Vec<String>
    /// Bundled + OS fonts; cached in a `static Mutex<Option<FontCatalog>>` unless `force_refresh`.
    #[must_use] pub fn list_font_catalog(force_refresh: bool) -> FontCatalog

## Tests
Write first, at the end of fonts.rs, `#[cfg(test)] mod tests` with
`#[allow(clippy::unwrap_used, clippy::expect_used)]`.
- `font_io_dir_scan`: tempdir with files `JetBrainsMono-Bold.ttf`, `Open_Sans-Regular.otf`,
  `readme.txt`, `x.WOFF2` and a sub-folder `sub.ttf/` (a directory): sorted result ==
  `["JetBrainsMono", "Open Sans", "x"]`; a missing dir in the list adds nothing.
- `font_io_catalog_has_bundled_first`: `list_font_catalog(true).bundled` == the 7
  `BUNDLED_FONT_FAMILIES` in order; `list_font_catalog(false)` == the same value again.
- `font_io_windows_finds_arial` (`#[cfg(windows)]`): `list_font_catalog(true).system` contains
  `"Arial"`.
Vectors verified: stem rule from React lines 118-119 (`[-_]+` -> space, then
`clean_font_family_name`); "Arial" is in HKLM Fonts on this machine (checked by the writer).

## Port notes
- Windows: for both keys (React lines 89-92) run `std::process::Command::new("reg")
  .args(["query", key])` with `CREATE_NO_WINDOW` (`std::os::windows::process::CommandExt
  ::creation_flags(0x0800_0000)`, `#[cfg(windows)]`); on success feed stdout (lossy UTF-8) to
  `presenting_core::fonts::parse_windows_font_registry_output`; any failure: skip the key.
- macOS dirs: `/System/Library/Fonts`, `/Library/Fonts`, `~/Library/Fonts`; Linux: `fc-list :
  family` lines split on `,`, trimmed, non-empty; on failure the three dirs of React lines 143-147.
  Home dir from env `HOME`.
- `discover_dir_fonts`: files only; extension `ttf|otf|ttc|woff|woff2` case-insensitive; stem =
  file name without that extension with runs of `-`/`_` replaced by one space; clean; keep
  non-empty. Then the result is sorted by `merge_font_families` (the test sorts by itself).
- Catalog: `merge_font_families(&BUNDLED_FONT_FAMILIES, &system)`.
- The 4 s timeout of React's `execFile` is left out (reg query returns in < 1 s).

## Edits outside the new code
- crates\infra\src\lib.rs: add `pub mod fonts;` after `pub mod error;`.

## Out of scope
- The settings UI; Cargo.toml.
