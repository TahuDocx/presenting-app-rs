# Card 076: provision bundled Bibles, list translations and read the book table (services::bible)
Milestone: M4 (Bible lookup)
Tier: small
Size: large
Crate: presenting-services
Filter: bible_db_list_
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\services\src\bible.rs (new)
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\services\src\lib.rs
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\services\tests\bible_list.rs (new)

Needs card 050 done (`open_database_readonly`, `validate_bible_database`).

## Goal
`ensure_bundled_bibles`, `list_bible_translations` and `get_bible_books` match React: copy missing
`*.sqlite` files once (never overwrite), list valid translations (kjv, web first; corrupt skipped),
read books with chapter counts from the database itself.

## Read (React, read only, only these lines)
- C:\Users\yahuariel\Documents\Code\presenting-app\src\main\services\bible.ts lines 23-113, 292-420
- C:\Users\yahuariel\Documents\Code\presenting-app\tests\main\services\bible.test.ts lines 38-54, 133-158, 182
- Rust: crates\infra\src\db.rs (card 050); crates\core\src\bible.rs (`BibleBook`, `BibleTranslationInfo`)

## Rust shape (copy signatures exactly)
    /// Lowercased trimmed id matching `^[a-z0-9][a-z0-9_-]*$`, else InvalidInput `Invalid Bible translation id: "<id>".`
    pub fn assert_safe_translation_id(translation_id: &str) -> AppResult<String>
    pub fn resolve_bible_db_path(paths: &DataPaths, translation_id: &str) -> AppResult<PathBuf>
    /// Names of the files copied this time (missing bundled dir -> empty).
    pub fn ensure_bundled_bibles(paths: &DataPaths, bundled_bibles_dir: &Path) -> AppResult<Vec<String>>
    pub fn list_bible_translations(paths: &DataPaths) -> AppResult<Vec<BibleTranslationInfo>>
    /// Books of an open, validated database (React `readBooksFromOpenDb`).
    pub fn read_books(conn: &rusqlite::Connection) -> AppResult<Vec<BibleBook>>
    pub fn get_bible_books(paths: &DataPaths, translation_id: &str) -> AppResult<Vec<BibleBook>>

## Tests
Write first, in `crates\services\tests\bible_list.rs` (`#![allow(clippy::unwrap_used,
clippy::expect_used)]`, tempdir, `paths = resolve_data_paths(dir, None)`).
`BUNDLED` = `Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../presenting-app/resources/bibles")`
(the React repo's KJV + WEB files; assert it exists first so a missing repo fails loudly).
- `bible_db_list_copies_once` (React lines 38-54): first call -> sorted `["kjv.sqlite","web.sqlite"]`,
  both files > 100_000 bytes; overwrite `web.sqlite` with `sentinel-keep`; second call -> `[]` and
  the file still reads `sentinel-keep`; a missing bundled dir -> `[]`.
- `bible_db_list_translations_and_books` (lines 133-158): after provisioning, write
  `broken.sqlite` = `not-a-sqlite-db` and `Bad Name.sqlite` = anything -> ids `["kjv","web"]`;
  kjv abbreviation `KJV`, book_count 66; web `WEB`, 66; `get_bible_books(kjv)` 66 books, Judges id
  7, Jude id 65, John chapter_count 21, every alias trimmed and non-empty.
- `bible_db_list_guards`: `get_bible_books("../escape")` -> InvalidInput; `get_bible_books("nope")`
  -> NotFound; `assert_safe_translation_id(" KJV ")` == `kjv`.
Vectors verified: React bible.test.ts 3 passed (vitest) 2026-12-20 with the same bundled files.

## Port notes
- Ensure (React lines 52-113): read dir (NotFound -> `[]`, other -> IoError `Failed to read
  bundled Bibles directory: <dir>`); files ending `.sqlite` (case-insensitive); `create_dir_all`;
  skip existing dest; copy to `<dest>.tmp.<pid>.<ms>` then rename; error -> remove temp, IoError
  `Failed to provision bundled Bible "<name>".`
- List: missing folder -> `[]`; per `*.sqlite` file, id = stem lowercased, must match the id
  regex; open read-only, validate, read `meta` rows and `COUNT(*)` of books; any error -> skip;
  0 books -> skip; abbreviation = meta trimmed or id uppercase; name = meta trimmed or
  abbreviation; language = meta trimmed or `en`. Sort: kjv, web, then name.
- Books SQL exactly React lines 375-386; aliases = split `,`, trim, drop empty.

## Edits outside the new code
- crates\services\src\lib.rs: add `pub mod bible;` (alphabetical).

## Out of scope
- Chapter / reference lookups (card 077); shipping Bible files with the Rust app (open question
  for the user: copy React's 16 MB `resources/bibles` or download at first run).
