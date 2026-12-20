# Card 069: confidence monitor layout load / seed / save (services::confidence_layouts)
Milestone: M8.1 (confidence monitor)
Tier: small
Size: base
Crate: presenting-services
Filter: confidence_layout_
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\services\src\confidence_layouts.rs (new)
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\services\src\lib.rs
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\services\tests\confidence_layouts.rs (new)

## Goal
`get_default_confidence_layout` and `save_confidence_layout` handle
`<library>/confidencelayouts/default.json` like React (seed unless read-only, v0 migration,
corrupt file -> in-memory default, clamped font sizes, id guard).

## Read (React, read only, only these lines)
- C:\Users\yahuariel\Documents\Code\presenting-app\src\main\services\confidence-layouts.ts lines 14-114
- C:\Users\yahuariel\Documents\Code\presenting-app\tests\main\services\confidence-layouts.test.ts lines 29-81
- Rust: crates\core\src\types.rs (`ConfidenceLayout`, `default_confidence_layout`)

## Rust shape (copy signatures exactly)
    pub const CURRENT_CONFIDENCE_LAYOUT_VERSION: u32 = 1;
    /// `^[a-z0-9][a-z0-9-_]{0,63}$` (ASCII case-insensitive), else InvalidInput `Invalid confidence layout id "<id>".`
    pub fn resolve_confidence_layout_path(paths: &DataPaths, id: &str) -> AppResult<PathBuf>
    /// React `normalizeConfidenceLayout` on raw JSON (every field falls back to the default).
    #[must_use] pub fn normalize_confidence_layout(raw: &serde_json::Value, fallback_id: &str) -> ConfidenceLayout
    pub fn get_default_confidence_layout(paths: &DataPaths, read_only: bool) -> AppResult<ConfidenceLayout>
    pub fn save_confidence_layout(paths: &DataPaths, layout: &ConfidenceLayout) -> AppResult<ConfidenceLayout>

## Tests
Write first, in `crates\services\tests\confidence_layouts.rs` (`#![allow(clippy::unwrap_used,
clippy::expect_used)]`, tempdir, `paths = resolve_data_paths(dir, None)`); `D =
default_confidence_layout()`.
- `confidence_layout_seed_read_only` (React lines 29-42): `get(read_only=true)` == D and no
  `default.json`; `get(false)` == D; file JSON `id` `default`, `schemaVersion` 1.
- `confidence_layout_migrate_and_corrupt` (lines 44-62): file `{"schemaVersion":0,"id":"default","name":"Stage Musicians","currentFontSize":108}`
  -> schema 1, name `Stage Musicians`, current_font_size 108, show_next true; file `{not-valid-json`
  -> == D.
- `confidence_layout_save_and_guard` (lines 64-80): save D with name `Band Monitor`, current font
  112 -> name returned; reload -> `Band Monitor`, 112; save with id `../evil` -> InvalidInput.
- `confidence_layout_clamps`: `normalize_confidence_layout(json!({"currentFontSize":500,"nextFontSize":1,"name":"  ","backgroundColor":" #111 ","showChords":"yes"}), "default")`
  -> current 180, next 18, name = D.name, background `#111`, show_chords = D.show_chords.
Vectors verified: React confidence-layouts.test.ts 3 passed (vitest) 2026-12-20; clamps from React
lines 43-50 (current 24..=180, next 18..=120).

## Port notes
- Migration v0: `D` as JSON, overlaid with the file's keys, `schemaVersion` 1.
- Get: read + migrate + normalize(fallback `default`); write back if migrated and not read-only;
  NotFound -> D (written unless read-only); any other error -> D (no error returned).
- Save: path guard first, normalize with the layout's id, write.
- Field order and names come from `ConfidenceLayout`; build it field by field like React
  lines 26-53.

## Edits outside the new code
- crates\services\src\lib.rs: add `pub mod confidence_layouts;` (alphabetical).

## Out of scope
- Confidence window UI.
