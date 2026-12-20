# Card 078: search types, text fold, FTS5 match query and remote song hits (core, pure)
Milestone: M15 (library search) / M19 (remote song search)
Tier: small
Size: large
Crate: presenting-core
Filter: search::tests::search_pure_
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\core\src\search.rs (new)
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\core\src\lib.rs

## Goal
The search types serialize like React's, and `fold_search_text`, `build_fts_match_query` and
`search_song_hits` return what React's `foldForPrefixCheck`/`foldSearchText`,
`buildFtsMatchQuery` and `searchSongHits` return. Cards 158-161 build the index on top.

## Read (React, read only, only these lines)
- C:\Users\yahuariel\Documents\Code\presenting-app\src\main\server\library-query.ts lines 8-56
- C:\Users\yahuariel\Documents\Code\presenting-app\src\main\services\search.ts lines 53-78
- C:\Users\yahuariel\Documents\Code\presenting-app\src\shared\types.ts lines 1205-1235
- C:\Users\yahuariel\Documents\Code\presenting-app\tests\main\server\library-query.test.ts lines 8-47

## Rust shape (copy signatures exactly)
    pub const REMOTE_SONG_SEARCH_LIMIT: usize = 30;
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
    #[serde(rename_all = "lowercase")]
    pub enum SearchItemKind { Song, Presentation }
    // structs below: derive Debug, Clone, PartialEq, Serialize, Deserialize; #[serde(rename_all = "camelCase")]
    pub struct RemoteSongHit { pub slug: String, pub title: String,
      #[serde(default, skip_serializing_if = "Option::is_none")] pub author: Option<String>,
      #[serde(default, skip_serializing_if = "Option::is_none")] pub key: Option<String> }
    pub struct SearchLibraryHit { pub kind: SearchItemKind, pub slug: String, pub rank: f64 }
    pub struct SearchLibraryResponse { pub query: String, pub song_slugs: Vec<String>,
      pub presentation_slugs: Vec<String>, pub hits: Vec<SearchLibraryHit> }
    pub struct RebuildSearchIndexResult { pub songs_indexed: u32, pub presentations_indexed: u32, pub duration_ms: u64 }

    /// NFD, drop U+0300..=U+036F, lowercase, trim.
    #[must_use] pub fn fold_search_text(raw: &str) -> String
    #[must_use] pub fn build_fts_match_query(raw_query: &str) -> Option<String>
    #[must_use] pub fn search_song_hits(songs: &[SongSummary], text: &str, limit: usize) -> Vec<RemoteSongHit>

## Tests
Write first, at the end of search.rs, `#[cfg(test)] mod tests` with
`#[allow(clippy::unwrap_used, clippy::expect_used)]`. `LIBRARY` = React lines 12-18 (5
`SongSummary`, tags/collections empty, `slide_count` 4, corrupt `Some(true)` only for `broken`).
- `search_pure_matches_title_or_author` (React lines 21-24): `kasih` -> `["kasih-setia"]`;
  `NEWTON` -> `["amazing-grace"]` (slugs).
- `search_pure_title_prefix_first` (lines 26-31): `grace` -> `["grace-alone", "amazing-grace"]`.
- `search_pure_skips_corrupt_and_fields` (lines 33-38): `broken` -> `[]`; `way` ->
  `[RemoteSongHit{way-maker, Way Maker, Some(Sinach), Some(E)}]`.
- `search_pure_blank_is_alphabetical_with_limit` (lines 40-45): `("  ", 2)` ->
  `["amazing-grace", "grace-alone"]`.
- `search_pure_fts_query`: `kasih` -> `Some("\"kasih\"*")`; `"  sweet the sound "` ->
  `"\"sweet\"* \"the\"* \"sound\"*"`; `"ka\u{301}sih"` -> `"\"k\u{e1}sih\"*"` (NFC);
  `"\"quoted\" (paren) a*b ^c:d"` -> `"\"quoted\"* \"paren\"* \"a\"* \"b\"* \"c\"* \"d\"*"`;
  `foo-bar` -> `"\"foo-bar\"*"`; `"a\"b"` -> `"\"a\"* \"b\"*"`; `Tuhan:baik` ->
  `"\"Tuhan\"* \"baik\"*"`; `***`, `""`, `"   "`, `"\""` -> `None`.
- `search_pure_fold`: `"  Kásih Setia "` -> `kasih setia`; `ÉCOLE` -> `ecole`; `Straße` -> `straße`.
- `search_pure_types_json`: `serde_json::to_string(&SearchItemKind::Presentation)` ==
  `"\"presentation\""`; a `RebuildSearchIndexResult{1,2,3}` -> keys `songsIndexed`,
  `presentationsIndexed`, `durationMs`.
Vectors verified: React library-query.test.ts 4 passed (vitest) 2026-12-20; FTS and fold values
printed by node 26 (esbuild bundle of search.ts) 2026-12-20.

## Port notes
- Fold: `unicode_normalization::UnicodeNormalization::nfd`, filter out chars in
  `'\u{300}'..='\u{36f}'`, `to_lowercase()`, `trim()`.
- FTS query: `nfc()` + trim; empty -> None; split on chars that are whitespace or one of
  `"()*^:`; from each token remove `"`, `*`, `^`, `:`, trim; drop empty; none -> None; else each
  as `"<token>"*` joined by one space.
- `search_song_hits`: needle = fold(text); skip `corrupt == Some(true)`; empty needle -> rank 0;
  title-key starts with needle -> 0; title-key or fold(author) contains needle -> 1; else skip.
  Stable sort by (rank, title_key); take `limit`; copy slug/title/author/key.
- JS `localeCompare` on folded ASCII titles = plain `cmp` for these tests (accepted difference
  for punctuation, as in card 046).

## Edits outside the new code
- crates\core\src\lib.rs: add `pub mod search;` after `pub mod scripture;`.

## Out of scope
- SQLite (cards 159-161); extracting record fields (card 158).
