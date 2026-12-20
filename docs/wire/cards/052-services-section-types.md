# Card 052: sectiontypes.json load / save with migration and validation (services)
Milestone: M2 (section types and colours)
Tier: small
Size: large
Crate: presenting-services
Filter: section_types_
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\services\src\section_types.rs (new)
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\services\src\lib.rs
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\services\tests\section_types.rs (new)

## Goal
`load_section_types` and `save_section_types` read, migrate, validate and write
`<library>/sectiontypes.json` exactly like React's `section-types.ts` (same file bytes, same error
codes and messages).

## Read (React, read only, only these lines)
- C:\Users\yahuariel\Documents\Code\presenting-app\src\main\services\section-types.ts lines 12-193
- C:\Users\yahuariel\Documents\Code\presenting-app\tests\main\services\section-types.test.ts lines 21-201
- Rust pattern to copy (read + migrate + write): C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\infra\src\config.rs
  lines 1-125; `presenting_core::migrate::migrate_json`; `presenting_core::group_colors::{SectionTypeDef, default_section_types}`

## Rust shape (copy signatures exactly)
    pub const CURRENT_SECTION_TYPES_VERSION: u32 = 1;
    #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
    #[serde(rename_all = "camelCase")]
    pub struct SectionTypesFile { pub schema_version: u32, pub types: Vec<SectionTypeDef> }
    /// React `normalizeSectionTypes`; `raw_types` is the untyped `types` value.
    pub fn normalize_section_types(raw_types: &serde_json::Value, error_code: AppErrorCode) -> AppResult<Vec<SectionTypeDef>>
    pub fn load_section_types(paths: &DataPaths) -> AppResult<Vec<SectionTypeDef>>
    pub fn save_section_types(paths: &DataPaths, types: &[SectionTypeDef]) -> AppResult<Vec<SectionTypeDef>>

## Tests
Write first, in `crates\services\tests\section_types.rs` (`#![allow(clippy::unwrap_used,
clippy::expect_used)]`, `tempfile::tempdir()`, `paths = resolve_data_paths(dir, None)` unless a
test says a library folder). One Rust test per React `it`, same steps and values:
- `section_types_first_load_writes_8_defaults` (React lines 30-56): result == `default_section_types()`
  (ids verse, chorus, bridge, pre-chorus, tag, intro, outro, other); file JSON has
  `schemaVersion` 1 and the same `types`.
- `section_types_save_and_reload_trimmed` (lines 58-81): library `dir/library`; defaults + `{id:
  " refrain ", label: " Refrain ", color_token: "--section-chorus", custom_color: Some(" #E67E22 ")}`
  -> 9 items, the 9th `{refrain, Refrain, --section-chorus, Some("#E67E22")}`; reload == saved.
- `section_types_rejects_invalid_input` (lines 83-164): after a first load, each of the 6 bad
  lists -> `Err` code `InvalidInput`; then `[{vamp, Vamp, "", Some("#3B82F6")}]` saves and returns
  itself.
- `section_types_migrates_v0` (lines 166-191): file `{"schemaVersion":0,"types":[verse,chorus]}`
  -> loaded the two entries; file now has `schemaVersion` 1 and the same types.
- `section_types_rejects_corrupt_and_future` (lines 193-219): `{"schemaVersion":1,"types":[]}` ->
  `CorruptData`; `schemaVersion` 99 -> `SchemaTooNew`.
- `section_types_messages`: `normalize_section_types(&json!([]), InvalidInput)` message
  `Section types list must be a non-empty array.`; `json!([1])` -> `Section type at index 0 must be an object.`;
  `[{"id":"a","label":"A","colorToken":"--bg"}]` -> `Section type "a" has invalid colorToken: "--bg".`;
  `[{"id":"a","label":"A","colorToken":"","customColor":5}]` -> `Section type "a" has non-string customColor.`;
  `[{"id":"a","label":"A","colorToken":""}]` -> `Section type "a" must specify a valid colorToken or safe hex customColor.`
Vectors verified: React section-types.test.ts 5 passed (vitest) 2026-12-20; messages copied from
React lines 52-124.

## Port notes
- Regexes (`regex` is not a services dependency: write them by hand): token
  `^--section-[a-z0-9-]+$` case-insensitive = starts with `--section-` (ASCII case-insensitive),
  rest non-empty and only ASCII alphanumerics or `-`; hex `#` + 3, 6 or 8 hex digits.
- Validation order per entry exactly as React lines 59-138; ids deduped by `to_lowercase()` of the
  trimmed id; `custom_color` kept only when non-empty after trim.
- Load: `presenting_infra::json::read_json::<serde_json::Value, _>(&paths.section_types_file,
  |v| migrate_json(v, 1, &[migrate_v0]).map(|(v, _)| v))`; v0 step: `types` = the old array if
  it is one, else `default_section_types()` as JSON. Then
  `normalize_section_types(&value["types"], CorruptData)`; if `migrated` write
  `SectionTypesFile { schema_version: 1, types }` with `write_json_atomic(.., SELF_WRITE_TTL)`.
- `NotFound` from `read_json` -> write the defaults file, return the defaults.
- Save: `serde_json::to_value(types)` then normalize with `InvalidInput`, write, return.

## Edits outside the new code
- crates\services\src\lib.rs: add `pub mod section_types;` (keep `pub mod` lines alphabetical).

## Out of scope
- UI colours (core::group_colors is done); Cargo.toml.
