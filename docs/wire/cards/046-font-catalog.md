# Card 046: font catalog type, registry output parsing and bundled+system merge (core, pure)
Milestone: M11 (settings: font pickers list bundled + installed fonts)
Tier: small
Size: large
Crate: presenting-core
Filter: fonts::tests::font_
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\core\src\fonts.rs (new)
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\core\src\lib.rs

## Goal
`parse_windows_font_registry_output`, `clean_font_family_name` and `merge_font_families` return
what React's `parseWindowsFontRegistryOutput`, `cleanFontFamilyName` and `mergeFontFamilies`
return. Card 157 (infra) runs `reg query` / reads font folders on top of this.

## Read (React, read only, only these lines)
- C:\Users\yahuariel\Documents\Code\presenting-app\src\main\infra\fonts.ts lines 16-86
- C:\Users\yahuariel\Documents\Code\presenting-app\src\shared\types.ts lines 100-109, 154-157
- C:\Users\yahuariel\Documents\Code\presenting-app\tests\main\infra\fonts.test.ts lines 14-46

## Rust shape (copy signatures exactly)
    pub const BUNDLED_FONT_FAMILIES: [&str; 7] = ["Inter", "Noto Sans", "Lora",
      "Playfair Display", "Montserrat", "Bebas Neue", "JetBrains Mono"];

    #[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
    pub struct FontCatalog { pub bundled: Vec<String>, pub system: Vec<String> }

    #[must_use] pub fn clean_font_family_name(raw_name: &str) -> String
    #[must_use] pub fn parse_windows_font_registry_output(stdout: &str) -> Vec<String>
    #[must_use] pub fn merge_font_families(bundled: &[&str], system_raw: &[String]) -> FontCatalog

## Tests
Write first, at the end of fonts.rs, `#[cfg(test)] mod tests` with
`#[allow(clippy::unwrap_used, clippy::expect_used)]`.
- `font_parse_react_sample` (React lines 14-31): the 7 lines of React lines 16-22 joined with
  `"\r\n"` (Rust: `"    Arial (TrueType)    REG_SZ    arial.ttf"` and so on, the first line
  `HKEY_LOCAL_MACHINE\\SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\\Fonts`) ->
  `["Arial", "Cascadia Mono", "Georgia", "Segoe UI"]`.
- `font_parse_extra_lines`: these lines joined with `"\n"` (each starts with 4 spaces and has
  4 spaces around `REG_SZ`): `Cambria & Cambria Math (TrueType)` / `cambria.ttc`;
  `Bold (TrueType)` / `x.ttf`; `Segoe UI Black Italic (TrueType)` / `seguibli.ttf`;
  `Courier 10,12,15` / `COURE.FON`; `Modern (Plotter)` / `MODERN.FON`; `arial (TrueType)` /
  `arial2.ttf`; `Noto Sans Display Condensed Light (TrueType)` / `n.ttf`;
  `Zebra-Text (OpenType)` / `z.otf`; `zeta` / `z2.ttf`; plus the line `nope REG_SZ x`
  (no indent: skipped) -> `["arial", "Bold", "Cambria", "Courier 10,12,15", "Modern",
  "Noto Sans", "Segoe UI", "Zebra-Text", "zeta"]`.
- `font_merge_react_sample` (React lines 33-46): `merge_font_families(&BUNDLED_FONT_FAMILIES,
  &["inter","Segoe UI","Georgia","segoe ui","  ","Arial","Lora"])` -> bundled = the 7 names in
  order, system `["Arial", "Georgia", "Segoe UI"]`.
- `font_merge_keeps_bundled_raw`: bundled `["Inter", " Lora "]`, system
  `["b","A","lora","inter ","10x","2x"]` -> bundled `["Inter", " Lora "]`, system
  `["10x", "2x", "A", "b"]`.
Vectors verified: React fonts.test.ts 2 passed (vitest) 2026-12-20; extras from node 26 (esbuild
bundle of fonts.ts) 2026-12-20.

## Port notes
- Regexes (crate `regex`, `LazyLock<Regex>`, no `unwrap` outside tests: build them with
  `Regex::new(..).ok()` inside the `LazyLock` and treat `None` as "no match"):
  suffix `(?i)(?:\s+(?:Regular|Bold|...|Text))+$` (copy React line 17 word list),
  format `(?i)\s*\((?:TrueType|OpenType|All res|VGA res|8514 res|Plotter)\)\s*$`,
  line `(?i)^\s+(.+?)\s+REG_SZ\s+`.
- `clean_font_family_name`: remove format suffix, trim; take the part before the first `&`,
  trim; empty -> `""`; strip weight suffix, trim; empty -> return the part before `&`.
- Parse: normalize `\r\n` and `\r` to `\n`; per line take capture 1, clean, skip empty, dedupe
  by lowercase (first spelling wins), then sort.
- Merge: `seen` = bundled names trimmed + lowercased; system names trimmed, skip empty or seen,
  then sort; bundled returned unchanged (not trimmed).
- Sort (JS `localeCompare` base): `sort_by_key(|s| s.to_lowercase())` (stable). Known
  difference, accepted: ICU puts `_` before digits, orders ` ` < `_` < `-`, and treats `Ä` as
  `A`; the tests avoid those cases.

## Edits outside the new code
- crates\core\src\lib.rs: add `pub mod fonts;` after `pub mod error;`.

## Out of scope
- `reg query`, folder scans, the cache (card 157).
