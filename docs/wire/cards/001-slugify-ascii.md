# Card 001: ASCII slugs with -2, -3 collision suffixes
Milestone: M3 (`services::storage`: ASCII slugify, `-2`/`-3` collisions; pure part only)
Crate: presenting-core
Filter: slug::
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\core\src\slug.rs (new)
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\core\src\lib.rs

## Goal
`slugify_ascii` and `allocate_unique_slug` give the same slugs as React, so song folders on disk match.

## Read (React, read only, only these lines)
- C:\Users\yahuariel\Documents\Code\presenting-app\src\shared\lyrics.ts lines 95-121: `slugifyAscii`, `allocateUniqueSlug`

## Rust shape (copy signatures exactly)
    //! presenting_core::slug -- ASCII folder slugs for songs and presentations.
    //! Layer: core  Rank: 0  (pure; zero fs, db, or ui deps)
    //! Invariant: same output as presenting-app `slugifyAscii` / `allocateUniqueSlug`.

    use std::collections::HashSet;
    use unicode_normalization::UnicodeNormalization;

    /// Slug used when the title has no ASCII letter or digit.
    pub const UNTITLED_SLUG: &str = "untitled-song";

    #[must_use]
    pub fn slugify_ascii(input: &str) -> String

    #[must_use]
    pub fn allocate_unique_slug(base_title: &str, existing_slugs: &HashSet<String>) -> String

## Tests

Write first, in slug.rs, inside `#[cfg(test)] mod tests` with
`#[allow(clippy::unwrap_used, clippy::expect_used)]` on the module.

- `slugify_strips_punctuation`: `slugify_ascii("Amazing Grace!")` == `"amazing-grace"`
- `slugify_folds_accents_and_dashes`: `slugify_ascii("Kásih Bapa — (Live 2026)")` == `"kasih-bapa-live-2026"`
- `slugify_blank_gives_untitled`: `slugify_ascii("   ...   ")` == `"untitled-song"`
- `allocate_appends_next_free_suffix`: existing = {"amazing-grace", "amazing-grace-2"};
  `allocate_unique_slug("Amazing Grace", &existing)` == `"amazing-grace-3"`
- `allocate_keeps_free_slug`: same existing; `allocate_unique_slug("How Great", &existing)` == `"how-great"`
Vectors verified: `node node_modules/vitest/vitest.mjs run tests/renderer/lib/lyrics.test.ts`
in presenting-app, 7/7 passed, 2026-12-18 (test `slugifies_unicode_punctuation_and_allocates_collision_suffixes`).

## Port notes
- `.normalize('NFKD')` -> `input.nfkd()` (iterator of `char`).
- `.replace(/[\u0300-\u036f]/g, '')` -> `.filter(|c| !('\u{300}'..='\u{36f}').contains(c))`, BEFORE lowercasing.
- `.toLowerCase()` -> `flat_map(char::to_lowercase)`.
- `.replace(/[^a-z0-9]+/g, '-')` -> push `c` if `c.is_ascii_lowercase() || c.is_ascii_digit()`,
  else push one `-` only if the last pushed char is not `-`.
- `.replace(/^-+|-+$/g, '')` -> `trim_matches('-')`.
- `${base_slug}-${suffix}` -> `format!("{base_slug}-{suffix}")`; suffix starts at 2 (u32).

## Edits outside the new code
- lib.rs: add `pub mod slug;` after the line `pub mod settings;`

## Out of scope
- Storage, file IO, `assertSafeSlug`, presentations, Cargo.toml (`unicode-normalization` is
  already a dependency of presenting-core, approved 2026-12-18).
