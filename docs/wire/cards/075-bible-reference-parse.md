# Card 075: Bible book token fold and scripture reference parser (core::bible, pure)
Milestone: M4 (Bible lookup)
Tier: small
Size: large
Crate: presenting-core
Filter: bible::tests::bible_parse_
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\core\src\bible.rs

## Goal
`normalize_bible_lookup_token` and `parse_reference` return what React's
`normalizeBibleLookupToken` / `parseReference` return (accent-insensitive books from each
translation's own book table, Judges vs Jude, single-chapter books, whole chapters).
Pure, so it lives in core next to the Bible types (React keeps it in `main/services/bible.ts`).

## Read (React, read only, only these lines)
- C:\Users\yahuariel\Documents\Code\presenting-app\src\main\services\bible.ts lines 24-25, 115-290
- C:\Users\yahuariel\Documents\Code\presenting-app\tests\main\services\bible.test.ts lines 18-26, 56-131
- Rust: crates\core\src\bible.rs (`BibleBook`, `ParsedBibleReference`; has a `mod tests` already
  if card 152 added one, else add it)

## Rust shape (copy signatures exactly; append to bible.rs above `mod tests`)
    #[must_use] pub fn normalize_bible_lookup_token(raw: &str) -> String
    /// The single book whose name/short name/aliases match exactly, else the single prefix match
    /// (query of at least 2 compact chars); `None` when none or ambiguous.
    #[must_use] pub fn resolve_book_by_token<'a>(raw_book_query: &str, books: &'a [BibleBook]) -> Option<&'a BibleBook>
    #[must_use] pub fn parse_reference(raw_query: &str, books: &[BibleBook]) -> Option<ParsedBibleReference>

## Tests
Write first, in `mod tests` of bible.rs (`#[allow(clippy::unwrap_used, clippy::expect_used)]`).
`sample_books()` = the 7 books of React lines 18-26.
- `bible_parse_react_cases` (React lines 56-131): every call and expected value of that test:
  `Judges 6:12` -> `{7, Judges, 6, 12, None, false, "Judges 6:12"}`; `Jude 1:24` ->
  `{65, Jude, 1, 24, None, false, "Jude 1:24"}`; `Jude 24-25` -> `{65, Jude, 1, 24, Some(25),
  false, "Jude 1:24-25"}`; `Jude 1` -> `{65, Jude, 1, 1, None, true, "Jude 1"}`;
  `1 John 3:16-18` -> `{62, "1 John", 3, 16, Some(18), false, "1 John 3:16-18"}`;
  `1Jn 3:16–18` (en dash) -> book 62; `I John 3:16` -> 62; `Psalm 23` ->
  `{19, Psalms, 23, 1, None, true, "Psalms 23"}`; `Kejadian 1:1-3` -> 101; `Mázmur 23:1` -> 19;
  `Génesis 1:1` -> 1; `J 1:1`, `John 99:1`, `John 3:18-16` -> None.
- `bible_parse_extra_cases`: `Ju 1:1` None; `Jud 3` -> `{65, Jude, 1, 3, None, false, "Jude 1:3"}`;
  `jo 3:16` -> `{43, John, 3, 16, None, false, "John 3:16"}`; `Psa 151` None; `Jude 2-1` None;
  `John 3:0` None; `Gen 1 : 1 - 3` -> `{1, Genesis, 1, 1, Some(3), false, "Genesis 1:1-3"}`;
  `Genesis` None; `Psalms 23-24` None; `1 yohanes 2:1` -> `{62, "1 John", 2, 1, None, false,
  "1 John 2:1"}`; `hakim-hakim 1:1` -> 7 `"Judges 1:1"`; `Yudas 1:3` -> 65 `"Jude 1:3"`;
  `Joh 3:16—17` (em dash) -> `{43, John, 3, 16, Some(17), false, "John 3:16-17"}`; any query with
  an empty book list -> None.
- `bible_parse_token_fold`: `"  Gén.  esis "` -> `gen esis`; `1st John` -> `1 john`; `Second Kings`
  -> `2 kings`; `III John` -> `3 john`; `iii john` -> `3 john`; `1John` -> `1 john`; `2Sam.` ->
  `2 sam`; `I` -> `i`; `First` -> `first`; `""` -> `""`; `"  ..  "` -> `""`; `Mázmur` -> `mazmur`.
Vectors verified: React bible.test.ts 3 passed (vitest) 2026-12-20; extra and fold values printed
by node 26 (esbuild bundle of bible.ts) 2026-12-20.

## Port notes
- Fold: NFD, drop U+0300..=U+036F, lowercase, `.` -> space, collapse whitespace, trim; then the
  4 prefix rewrites of React lines 131-135 in that order (each needs the following whitespace;
  the last turns `1john` into `1 john`). Use `regex` (`LazyLock`, `Regex::new(..).ok()`, no unwrap).
- Query: en/em dash -> `-`, collapse whitespace, trim. Colon form `^(.*?)\s+(\d+)\s*:\s*(\d+)(?:\s*-\s*(\d+))?$`
  first, then `^(.*?)\s+(\d+)(?:\s*-\s*(\d+))?$`; checks exactly as React lines 222-289
  (chapter 1..=chapter_count, verse >= 1, end >= start; single-chapter book rule; whole chapter).
- Book tokens = fold of name, short name and each alias (deduped); exact = token equal or equal
  with spaces removed; prefix likewise with `starts_with`.
- Parse numbers with `str::parse::<u32>()`; an overflow counts as no match (None).

## Edits outside the new code
- None.

## Out of scope
- Database queries (cards 076, 077).
