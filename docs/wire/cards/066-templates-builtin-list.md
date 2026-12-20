# Card 066: built-in templates, v0 migration, validation, seed, list and read (services::templates)
Milestone: M9 (templates library)
Tier: small
Size: large
Crate: presenting-services
Filter: templates::tests::tpl_read_
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\services\src\templates.rs (new)
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\services\src\templates_builtin.json (new)
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\services\src\lib.rs

Needs card 162 done (`TemplateListResult`, `CorruptFileSummary`).

## Goal
`built_in_templates`, `ensure_built_in_templates`, `list_templates` and `read_template` behave like
React's `templates.ts`: 5 built-ins seeded into an empty folder, v0 files migrated and rewritten,
corrupt / too-new files listed as corrupt, `default-song` first then by name.

## Read (React, read only, only these lines)
- C:\Users\yahuariel\Documents\Code\presenting-app\src\main\services\templates.ts lines 21-33,
  193-428 (skip the built-in literal at lines 34-191: it is in the JSON file below)
- C:\Users\yahuariel\Documents\Code\presenting-app\tests\main\services\templates.test.ts lines 29-111
- C:\Users\yahuariel\Documents\Code\presenting-app-rs\docs\wire\cards\066-builtin-templates.json
  (React `BUILT_IN_TEMPLATES`, printed by node): copy it byte for byte to
  `crates\services\src\templates_builtin.json`
- Rust: crates\core\src\types.rs (`Template`, `LayoutElement`, `default_template`)

## Rust shape (copy signatures exactly)
    pub const CURRENT_TEMPLATE_SCHEMA_VERSION: u32 = 1;
    const BUILT_IN_JSON: &str = include_str!("templates_builtin.json");
    /// The 5 React built-ins (`default-song` first); falls back to `[default_template()]` if the JSON breaks.
    #[must_use] pub fn built_in_templates() -> Vec<Template>
    /// Trimmed id if it matches `^[a-z0-9][a-z0-9-]*$`, else InvalidInput `Invalid template id "<id>".`
    pub fn assert_safe_template_id(template_id: &str) -> AppResult<String>
    pub fn resolve_template_path(templates_dir: &Path, template_id: &str) -> AppResult<PathBuf>
    /// React `TEMPLATE_MIGRATORS[0]` (with `normalizeElementForMigration`) on raw JSON.
    pub fn migrate_template_v0(data: serde_json::Value) -> AppResult<serde_json::Value>
    /// React `validateAndNormalizeTemplate` on raw JSON (so bad types give InvalidInput, not a serde error).
    pub fn validate_and_normalize_template(input: &serde_json::Value) -> AppResult<Template>
    pub fn ensure_built_in_templates(templates_dir: &Path) -> AppResult<()>
    pub fn list_templates(templates_dir: &Path) -> AppResult<TemplateListResult>
    pub fn read_template(templates_dir: &Path, template_id: &str) -> AppResult<Template>

## Tests
Write first, at the end of templates.rs, `#[cfg(test)] mod tests` with
`#[allow(clippy::unwrap_used, clippy::expect_used)]`; `dir = tempdir()`, `templates_dir =
dir.join("templates")`.
- `tpl_read_seeds_5_builtins` (React lines 29-58): `list_templates` -> corrupt `[]`, ids
  `["default-song","lower-third","default-scripture","title-card","top-half"]`; `top-half` name
  `Top Half Centered`, element 0 style align `center`, stroke `2px #000000`, `y + h <= 0.5`,
  `|y + h/2 - 0.25| < 1e-4`; folder files sorted == the 5 `<id>.json` names.
- `tpl_read_builtins_equal_react`: `built_in_templates().len()` == 5; `[0] == default_template()`;
  `built_in_templates()` == `serde_json::from_str::<Vec<Template>>(BUILT_IN_JSON)` (typed compare:
  Rust writes `64.0` where React writes `64`, so never compare JSON text or `Value`s).
- `tpl_read_migrates_and_flags` (React lines 60-111): write `legacy-box.json`, `broken.json`,
  `future.json` exactly as React lines 63-91 -> 1 template `legacy-box`, schema 1, transition
  `{fade, 300}`; corrupt file names sorted `["broken.json","future.json"]`; `legacy-box.json` on
  disk now has `schemaVersion` 1.
- `tpl_read_guards_and_messages`: `read_template(dir, "../evil")` -> InvalidInput
  `Invalid template id "../evil".`; validate a template JSON with `"transition":{"type":"slide","durationMs":10}`
  -> `Template transition must be none/fade with 0..5000ms.`; with element `{"type":"bogus",...}`
  -> `Invalid element type at index 0.`; with element `w: 0` -> `Invalid element geometry at index 0.`;
  name `"  "` -> `Template name cannot be empty.`
- `tpl_read_v0_element_defaults`: `migrate_template_v0(json!({"schemaVersion":0,"elements":[{"type":"zzz"},5]}))`
  -> id `template`, name `Untitled Template`, transition `{"type":"fade","durationMs":300}`,
  element 0 `{id "el-1", type "content", x 0.08, y 0.14, w 0.84, h 0.72, z 1, style {}}`,
  element 1 `{id "el-2", ..., z 2}`; `"elements"` missing -> the default template's elements.
Vectors verified: React templates.test.ts 3 passed (vitest) 2026-12-20; built-in JSON printed by
node 26 (esbuild bundle, `JSON.stringify(BUILT_IN_TEMPLATES, null, 2)`), `[0]` equals
`DEFAULT_TEMPLATE` (node) and `default_template()` (Rust dry run, typed compare) 2026-12-20.

## Port notes
- Element migration (React lines 205-231): keep only well-typed fields, defaults as listed;
  undefined optional fields are omitted from the JSON.
- Validation (React lines 279-339): id guard, trimmed name, transition type none|fade and finite
  0..=5000 ms (rounded), elements array, each element type in `content text copyright image
  shape media timer`, finite x/y/w/h/z with w,h > 0; element id trimmed or `el-{i}`; style object
  or `{}`; tags trimmed non-empty (kept only if present); category trimmed or dropped;
  `showVerseNumbers` copied. Then deserialize `Template`.
- `resolve_template_path`: `templates_dir.join(format!("{id}.json"))` after the guard (the guard
  already forbids `/`, `\`, `..`).
- Ensure: `create_dir_all`; if no `*.json` (case-insensitive) -> write every built-in with
  `write_json_atomic`.
- List: ensure first; each `*.json`: read_json Value + `migrate_json(v, 1, &[migrate_template_v0])`,
  set `id` to the file id when empty/missing, validate; write back if migrated; any error ->
  `CorruptFileSummary { id, file_name, message: err.message }`. Sort: `default-song` first, then
  by name (`to_lowercase` key, stable).
- Read: same as one list entry, but errors propagate.

## Edits outside the new code
- crates\services\src\lib.rs: add `pub mod templates;` (alphabetical).

## Out of scope
- Save, duplicate, delete (card 067).
