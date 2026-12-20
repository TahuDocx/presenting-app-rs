# Card 161: ranked library search query and remote song search over the index (services)
Milestone: M15 (library search) / M19 (remote song search)
Tier: small
Size: large
Crate: presenting-services
Filter: search_query_
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\services\src\search.rs
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\services\tests\search_query.rs (new)

Needs card 160 done.

## Goal
`query_search_index` returns the same slugs in the same order as React's `querySearchIndex`
(title-prefix first, then bm25, then folded title), rebuilding a missing or corrupt index;
`search_remote_songs` matches React's `searchRemoteSongs`.

## Read (React, read only, only these lines)
- C:\Users\yahuariel\Documents\Code\presenting-app\src\main\services\search.ts lines 562-703
- C:\Users\yahuariel\Documents\Code\presenting-app\tests\main\services\search.test.ts lines 43-124, 214-249
- Rust: crates\services\src\search.rs (cards 159, 160); `presenting_infra::db::open_database_readonly`
  (card 050); `presenting_core::search::{build_fts_match_query, fold_search_text}`

## Rust shape (copy signatures exactly; append to search.rs)
    pub fn query_search_index(paths: &DataPaths, raw_query: &str, kind: Option<SearchItemKind>) -> AppResult<SearchLibraryResponse>
    pub fn search_remote_songs(paths: &DataPaths, songs: &[SongSummary], text: &str, limit: usize) -> AppResult<Vec<RemoteSongHit>>

## Tests
Write first, in `crates\services\tests\search_query.rs` (`#![allow(clippy::unwrap_used,
clippy::expect_used)]`, tempdir, `paths = resolve_data_paths(dir, None)`). Copy `write_song` /
`write_pres` from `search_rebuild.rs`; call `rebuild_search_index` after writing files.
- `search_query_folds_and_ranks` (React lines 43-77): the two songs of card 159's first test ->
  `query("kasih", Song).song_slugs` == `["kasih-setia","amazing-grace"]`;
  `"ka\u{301}sih"` -> the same; `"sweet the sound"` -> `["amazing-grace"]`; `Newton` ->
  `["amazing-grace"]`; `penyembahan` -> `["kasih-setia"]`; `hits[0].kind` == Song.
- `search_query_ignores_markup` (lines 79-101): song `clean-lyrics-test` title `Clean Lyrics Test`,
  lyrics lines `[Bridge]`, `@note: Whisper softly here`, `@dwell: 4500`, `\[LiteralAtSign]`,
  `Through [G]many dangers [D]toils and snares` -> `Whisper` `[]`, `Bridge` `[]`,
  `"many dangers toils"` -> `["clean-lyrics-test"]`.
- `search_query_presentations` (lines 103-124): card 159's presentation -> `"Youth Camp
  Registration"` with kind Presentation -> `presentation_slugs == ["sunday-announcements"]`;
  `announcements` -> the same.
- `search_query_blank_and_missing_db`: `query("  ", None)` -> empty lists, `query` field `"  "`;
  with no `library.sqlite` file at all, `query("kasih", Some(Song))` rebuilds and finds both.
- `search_query_recovers_from_corrupt_db` (lines 214-227): song `resilient-song` (lyrics
  `Unbreakable hope`), rebuild, overwrite `library.sqlite` with `not-a-valid-sqlite-database` ->
  `query("Unbreakable", Song).song_slugs == ["resilient-song"]`.
- `search_query_remote_songs` (lines 229-249): song `blessed-assurance` (title `Blessed Assurance`,
  author `Fanny Crosby`, key `D`, lyrics `"[Chorus]\nThis is my story this is my song\nPraising my Savior all the day long"`),
  rebuild; summaries = one `SongSummary` with those fields (slide_count 1) ->
  `search_remote_songs(.., "Savior all the day", 30)` == `[RemoteSongHit{blessed-assurance,
  Blessed Assurance, Some(Fanny Crosby), Some(D)}]`; text `"  "` returns it too (alphabetical
  path); a summary with `corrupt: Some(true)` is never returned.
Vectors verified: React search.test.ts 6 passed (vitest) 2026-12-20.

## Port notes
- No match expression -> empty response (React lines 590-593).
- Query on `open_database_readonly(library_db)`; on `NotFound` or `is_corrupt_sqlite_error` ->
  `rebuild_search_index`, open again, query again; other errors propagate.
- SQL exactly React lines 567-575 (bm25 weights 10, 4, 3, 1; `ORDER BY score ASC, title COLLATE
  NOCASE ASC`), `AND kind = ?2` only when `kind` is Some (`"song"` / `"presentation"`).
- Rank: needle = `fold_search_text(raw_query)`; tier 0 if needle non-empty and folded title starts
  with it, else 1; stable sort by (tier, score with `f64::total_cmp`, folded title).
- `hits` rank = score; slugs split by kind.
- Remote: drop corrupt songs (keep first per slug); blank text -> sort by folded title, take
  `limit`; else `query_search_index(paths, trimmed, Some(Song))` and map `song_slugs` through the
  summaries, at most `limit`.

## Edits outside the new code
- None.

## Out of scope
- The remote server handler (card 141).
