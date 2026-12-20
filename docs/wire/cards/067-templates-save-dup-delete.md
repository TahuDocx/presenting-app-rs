# Card 067: save, duplicate and delete templates (services::templates)
Milestone: M9 (templates library)
Tier: small
Size: base
Crate: presenting-services
Filter: templates::tests::tpl_write_
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\services\src\templates.rs

Needs card 066 done.

## Goal
`save_template`, `duplicate_template` and `delete_template` behave like React (slug from name when
the id is empty, `<id>-copy` + ` (Copy)`, never delete the last template).

## Read (React, read only, only these lines)
- C:\Users\yahuariel\Documents\Code\presenting-app\src\main\services\templates.ts lines 430-497
- C:\Users\yahuariel\Documents\Code\presenting-app\tests\main\services\templates.test.ts lines 113-165

## Rust shape (copy signatures exactly; append to templates.rs)
    pub fn save_template(templates_dir: &Path, template: &Template) -> AppResult<Template>
    pub fn duplicate_template(templates_dir: &Path, source_id: &str) -> AppResult<Template>
    pub fn delete_template(templates_dir: &Path, template_id: &str) -> AppResult<()>

## Tests
Add to `mod tests` in templates.rs.
- `tpl_write_save_dup_delete_guards` (React lines 113-164): after `list_templates`, save the
  `sermon-notes` template of React lines 116-133 -> id `sermon-notes`; read -> name
  `Sermon Notes`; duplicate -> id `sermon-notes-copy`, name `Sermon Notes (Copy)`; delete the
  copy; reading it is Err; `read_template("../evil")` and `delete_template("../evil")` are Err;
  delete every template except the first listed, then deleting the first -> InvalidInput
  `Cannot delete the last remaining template.`
- `tpl_write_slug_from_name`: save a template with id `""` and name `My Lower Third!` -> id
  `my-lower-third`; again -> `my-lower-third-2`.
- `tpl_write_delete_missing`: after seeding, `delete_template("nope")` -> NotFound
  `Template "nope" was not found.`
Vectors verified: React templates.test.ts 3 passed (vitest) 2026-12-20; slug values from
`slugify_ascii` + `allocate_unique_slug` (cards 001; same rule as React `slugifyAscii`).

## Port notes
- Save: `create_dir_all`; id trimmed; empty -> existing ids from `*.json` names,
  `allocate_unique_slug(slugify_ascii(name or "template") or "template", &ids)`; validate through
  `validate_and_normalize_template(&serde_json::to_value(template)? with id set)`; write.
- Duplicate: read source, ids from the folder, `allocate_unique_slug(format!("{id}-copy"), &ids)`,
  name `"{name} (Copy)"`, then `save_template`.
- Delete: guard, `list_templates`; id not listed -> NotFound; `<= 1` templates -> InvalidInput;
  `fs::remove_file`.

## Edits outside the new code
- None.

## Out of scope
- Template editor UI (card 110).
