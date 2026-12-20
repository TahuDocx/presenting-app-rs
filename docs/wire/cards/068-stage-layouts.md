# Card 068: stage display layouts list / save / duplicate / delete (services::stage_layouts)
Milestone: M10 (stage display layouts)
Tier: small
Size: large
Crate: presenting-services
Filter: stage_layout_
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\services\src\stage_layouts.rs (new)
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\services\src\lib.rs
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\services\tests\stage_layouts.rs (new)

Needs card 162 done (`StageLayoutListResult`, `CorruptFileSummary`).

## Goal
`list_stage_layouts`, `save_stage_layout`, `duplicate_stage_layout` and `delete_stage_layout`
handle `<library>/stagelayouts/<id>.json` like React (seed `default-stage.json` unless read-only,
normalize items, corrupt files listed, guards).

## Read (React, read only, only these lines)
- C:\Users\yahuariel\Documents\Code\presenting-app\src\main\services\stage-layouts.ts lines 21-252
- C:\Users\yahuariel\Documents\Code\presenting-app\tests\main\services\stage-layouts.test.ts lines 32-95
- Rust: crates\core\src\types.rs (`StageLayout`, `StageItem`, `default_stage_layout`)

## Rust shape (copy signatures exactly)
    pub const CURRENT_STAGE_LAYOUT_SCHEMA_VERSION: u32 = 1;
    /// Message `Invalid stage layout id: "<id>".`
    pub fn assert_safe_layout_id(id: &str) -> AppResult<String>
    /// React `normalizeStageLayout` on raw JSON.
    pub fn normalize_stage_layout(raw: &serde_json::Value, fallback_id: &str) -> AppResult<StageLayout>
    pub fn list_stage_layouts(paths: &DataPaths, read_only: bool) -> AppResult<StageLayoutListResult>
    pub fn save_stage_layout(paths: &DataPaths, layout: &StageLayout) -> AppResult<StageLayout>
    pub fn duplicate_stage_layout(paths: &DataPaths, source_id: &str) -> AppResult<StageLayout>
    pub fn delete_stage_layout(paths: &DataPaths, id: &str) -> AppResult<()>

## Tests
Write first, in `crates\services\tests\stage_layouts.rs` (`#![allow(clippy::unwrap_used,
clippy::expect_used)]`, tempdir, `paths = resolve_data_paths(dir, None)`).
- `stage_layout_seed_and_read_only` (React lines 32-44): `list(read_only=true)` -> 1 layout, id
  `default_stage_layout().id`, no file `default-stage.json`; `list(false)` -> 1 layout, corrupt 0,
  the file exists.
- `stage_layout_migrate_and_corrupt` (lines 46-62): `legacy.json` = `{"schemaVersion":0,"id":"legacy","name":"Legacy Stage","items":<default items JSON>}`,
  `broken.json` = `{not valid json` -> a layout `legacy` with schema 1; 1 corrupt, file `broken.json`.
- `stage_layout_save_dup_delete_guards` (lines 64-94): after list, save `pastor-stage` (name
  `Pastor Stage`, first 3 default items) -> id `pastor-stage`; duplicate -> id
  `pastor-stage-copy`, name contains `Copy`; delete the copy, delete `pastor-stage`; deleting the
  default -> InvalidInput `Cannot delete the last remaining stage layout.`; save with id
  `../escape` -> InvalidInput.
- `stage_layout_normalize_items`: `normalize_stage_layout(json!({"id":"x","name":"  ","items":[{"kind":"bogus","x":0.99,"y":-1,"w":0.01,"h":2,"radius":99,"fill":"  ","label":"L"}]}), "x")`
  -> name `x`, item 0: id `stage-item-1`, kind text, w 0.04, h 1, x 0.96, y 0, radius 64, no
  fill, label `L`; `"items":[]` -> the default layout's items (normalized).
Vectors verified: React stage-layouts.test.ts 3 passed (vitest) 2026-12-20; normalize case by hand
from React lines 56-87 (`clamp01` rounds to 4 decimals; `x = min(max(0, 1 - w), clamp01(x))`).

## Port notes
- Items on raw JSON (React lines 63-87): kind in `current next clock countdown timer message text`
  else `text`; `clamp01(v, fb)` = fb unless finite number, then `round(v*10000)/10000` clamped
  0..=1; `w = max(0.04, clamp01(w, 0.3))`, `h = max(0.04, clamp01(h, 0.2))`, x and y as React;
  label/text kept when strings; fill/borderColor trimmed non-empty; radius clamped 0..=64; style
  copied when truthy. Deserialize each into `StageItem`.
- Layout: id = guard(`raw.id` or fallback); name trimmed or the id; items non-empty array ->
  normalized, else default items normalized; schema 1.
- List: read `*.json` names (missing folder -> none); none -> seeded default (write unless
  read_only), corrupt `[]`. Skip stems failing `^[a-z0-9][a-z0-9-]*$`; read + `migrate_json(v, 1,
  &[step0])` (step0 returns the object); id forced to the stem; errors -> corrupt summary. No
  valid layout -> push the default. Sort: default id first, then name (`to_lowercase`, stable).
- Duplicate: guard; list(false); missing -> NotFound `Stage layout "<id>" not found.`; base
  `<id>-copy` (ids are already ASCII: React's NFKD fold changes nothing), then `-2`, `-3`, ...;
  name `"<name> (Copy)"`; save.
- Delete: guard; list(false) `<= 1` -> InvalidInput; remove file; NotFound -> NotFound message
  above; other -> IoError `Failed to delete stage layout "<id>".`

## Edits outside the new code
- crates\services\src\lib.rs: add `pub mod stage_layouts;` (alphabetical).

## Out of scope
- Confidence layouts (card 069); stage UI (card 108).
