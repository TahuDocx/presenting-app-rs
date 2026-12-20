# Card 036: Songs library filters and last-used label
Milestone: M6.1 (Songs library: smart filters, collections, search, LAST USED column)
Tier: small
Size: large
Crate: presenting-ui
Filter: filters::tests::songs_
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\ui\src\filters.rs (new)
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\ui\src\lib.rs

Needs card 145 done (`presenting_core::content::SongSummary`; read `content.rs` for its field names and
types: the bodies need `slug`, `title`, `author`, `key`, `ccli`, `tags`, `collections`, `last_presented_at`,
`corrupt`) and `serde_json` in `crates/ui/Cargo.toml` `[dev-dependencies]` (`serde_json.workspace = true`;
the reviewer adds it before queuing). The module is plain Rust (no Slint). The file goes in `crates/ui/src/`,
not in a `lib` folder.

## Goal

`collect_song_tags`, `collect_song_collections`, `filter_songs`, `format_last_used` return the same lists
and labels as React's `library-filters.ts`.

## Read (React, read only, only these lines)

- C:\Users\yahuariel\Documents\Code\presenting-app\src\renderer\model\data\library-filters.ts lines 8-137: everything
- C:\Users\yahuariel\Documents\Code\presenting-app\tests\renderer\lib\library-filters.test.ts lines 16-106: all five tests

## Rust shape (copy exactly; you write only the function bodies)

    //! ui::filters -- Pure Library filters: song smart filters, tag and collection lists, last-used label.
    //! Layer: ui  Rank: 0 (imports presenting_core::content only; no Slint)
    //! Invariant: pure and non-mutating; tag and collection matching is case-insensitive.

    use presenting_core::content::SongSummary;

    /// Most songs the `Recent` smart filter returns.
    pub const RECENT_SONG_LIMIT: usize = 20;

    /// Smart filter chosen in the Songs library.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum LibrarySmartFilter {
      /// Every song.
      All,
      /// Songs that were presented, newest first.
      Recent,
      /// Songs whose file is corrupt.
      Flagged,
      /// Songs carrying this tag (case-insensitive).
      Tag(String),
    }

    /// Smart filter, collection, and search text applied together.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct SongFilterOptions {
      /// Smart filter.
      pub smart: LibrarySmartFilter,
      /// Collection name; `None` means all collections.
      pub collection: Option<String>,
      /// Free-text query (trimmed, case-insensitive).
      pub query: String,
      /// Full-text search hits in rank order (`matchedSlugs`); with a non-blank query they replace the
      /// substring match and order the result (Recent keeps its own order).
      pub matched_slugs: Option<Vec<String>>,
    }

    /// Collection name with its song count.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct CollectionCount {
      /// First-seen spelling, trimmed.
      pub name: String,
      /// Number of songs in the collection.
      pub count: usize,
    }

    /// Every tag used by `songs`, deduplicated ignoring case (first spelling wins), sorted by name.
    #[must_use]
    pub fn collect_song_tags(songs: &[SongSummary]) -> Vec<String>

    /// Every collection used by `songs` with its song count, sorted by name.
    #[must_use]
    pub fn collect_song_collections(songs: &[SongSummary]) -> Vec<CollectionCount>

    /// Apply the smart filter, optional collection, and query to `songs`.
    /// `Recent` keeps only songs with a non-empty `last_presented_at`, newest first (stable), at most
    /// `RECENT_SONG_LIMIT`; every other filter keeps the input order.
    #[must_use]
    pub fn filter_songs(songs: &[SongSummary], options: &SongFilterOptions) -> Vec<SongSummary>

    /// LAST USED column text for a song's last-presented time (epoch milliseconds), by local calendar day
    /// (`utc_offset_minutes` east of UTC, one fixed offset for both times): `Today`, `Yesterday`,
    /// `N days ago` (2 to 6), `Dec 5` (same year as `now`), `Dec 8, 2025`; `\u{2014}` when `None`.
    #[must_use]
    pub fn format_last_used(
      last_presented_epoch_ms: Option<i64>,
      now_epoch_ms: i64,
      utc_offset_minutes: i32,
    ) -> String

Private helpers you add (not `pub`): `fn has_value(values: &[String], wanted: &str) -> bool`,
`fn matches_query(song: &SongSummary, query: &str) -> bool`,
`fn civil_from_days(days: i64) -> (i64, i64, i64)` (year, month 1..=12, day for a day count since 1970-01-01;
Howard Hinnant's `civil_from_days`), `const SHORT_MONTHS: [&str; 12]`, `const DAY_MS: i64 = 86_400_000`.

## Tests

Write first, in `filters.rs`, inside `#[cfg(test)] mod tests` with `#[allow(clippy::unwrap_used, clippy::expect_used)]`,
`use super::*;`, `use serde_json::json;`. Every test name starts with `songs_`. Helpers:
`fn song(slug: &str, extra: serde_json::Value) -> SongSummary` (JSON `{"slug":slug,"title":slug,"tags":[],"collections":[],"slideCount":1}`
with every key of `extra` overwritten in, then `serde_json::from_value`); `fn songs() -> Vec<SongSummary>`:
`amazing-grace` {tags `["Hymn","Sunday"]`, collections `["Sunday Worship"]`, lastPresentedAt `"2026-12-10T09:00:00.000Z"`};
`broken` {corrupt true}; `goodness-of-god` {author `"Bethel"`, tags `["sunday"]`, collections `["sunday worship","Youth"]`,
lastPresentedAt `"2026-12-11T09:00:00.000Z"`}; `living-hope` {tags `["Easter"]`};
`fn options(smart, collection: Option<&str>, query: &str) -> SongFilterOptions` (`matched_slugs: None`);
`fn fts(smart, collection: Option<&str>, query: &str, matched: &[&str]) -> SongFilterOptions` (same, `matched_slugs: Some(..)`);
`fn slugs(list: &[SongSummary]) -> Vec<&str>`.
Constants: `NOW_UTC: i64 = 1_797_071_400_000` (2026-12-12 10:30 UTC), `NOW_PLUS_7: i64 = 1_797_046_200_000` (2026-12-12 10:30 at UTC+7).

- `songs_collect_tags_and_collections`: tags `["Easter","Hymn","Sunday"]`; collections as (name, count) `[("Sunday Worship",2),("Youth",1)]`
- `songs_filter_all_tag_flagged_and_recent` (slugs): All -> `["amazing-grace","broken","goodness-of-god","living-hope"]`;
  Tag(`"SUNDAY"`) -> `["amazing-grace","goodness-of-god"]`; Flagged -> `["broken"]`; Recent -> `["goodness-of-god","amazing-grace"]`
- `songs_combine_collection_and_query` (slugs, smart All): collection `"youth"` -> `["goodness-of-god"]`;
  collection `"Sunday Worship"` + query `"bethel"` -> `["goodness-of-god"]`; query `"easter"` -> `["living-hope"]`;
  collection `Some("")` -> `[]` (empty); query `"  GOD  "` -> `["goodness-of-god"]`; query `"bethel  hymn"` -> `[]`;
  query `"goodness-of-god bethel"` -> `["goodness-of-god"]`
- `songs_matched_slugs_replace_query_and_order_result` (slugs): All, query `"zzz"`, matched `["living-hope","amazing-grace"]`
  -> `["living-hope","amazing-grace"]`; All, query `""`, matched `["living-hope"]` -> all 4 in input order; All, `"x"`, `[]` -> `[]`;
  All, `"x"`, `["broken","living-hope","broken"]` -> `["living-hope","broken"]`; Tag(`"sunday"`), `"x"`,
  `["goodness-of-god","living-hope","amazing-grace"]` -> `["goodness-of-god","amazing-grace"]`; Recent, `"x"`,
  `["amazing-grace","goodness-of-god"]` -> `["goodness-of-god","amazing-grace"]`; All, collection `"Youth"`, `"x"`,
  `["amazing-grace","goodness-of-god"]` -> `["goodness-of-god"]`; `options(All, None, "easter")` -> `["living-hope"]`
- `songs_recent_is_capped_and_input_is_unchanged`: `RECENT_SONG_LIMIT + 5` songs `s-0`..`s-24`, `s-i` with lastPresentedAt
  `"2026-01-{i+1:02}T00:00:00.000Z"`; Recent returns `RECENT_SONG_LIMIT` songs, the first is `s-24`; the input slugs are unchanged
- `songs_last_used_in_utc` (`format_last_used(Some(ms), NOW_UTC, 0)`): 1_797_033_600_000 `Today`; 1_797_116_400_000 `Today`;
  1_797_030_000_000 `Yesterday`; 1_796_893_200_000 `2 days ago`; 1_796_547_600_000 `6 days ago`; 1_796_461_200_000 `Dec 5`;
  1_765_184_400_000 `Dec 8, 2025`; 1_797_152_400_000 `Dec 13`; 1_798_880_400_000 `Jan 2, 2027`; 1_796_947_200_000 `Yesterday`;
  1_796_515_200_000 `6 days ago`; 1_767_268_800_000 `Jan 1`
- `songs_last_used_in_utc_plus_7` (`format_last_used(Some(ms), NOW_PLUS_7, 420)`): 1_797_008_400_000 `Today`; 1_797_091_200_000 `Today`;
  1_797_004_800_000 `Yesterday`; 1_796_868_000_000 `2 days ago`; 1_796_522_400_000 `6 days ago`; 1_796_436_000_000 `Dec 5`;
  1_765_159_200_000 `Dec 8, 2025`; 1_797_127_200_000 `Dec 13`; 1_798_855_200_000 `Jan 2, 2027`; 1_796_922_000_000 `Yesterday`;
  1_796_490_000_000 `6 days ago`; 1_767_243_600_000 `Jan 1`
- `songs_last_used_missing`: `format_last_used(None, NOW_UTC, 0)` == `"\u{2014}"`

Vectors verified: `& "$env:APPDATA\fnm\node-versions\v26.13.1\installation\node.exe" node_modules/vitest/vitest.mjs run tests/renderer/lib/library-filters.test.ts`
-> `Tests  6 passed (6)`. The `formatLastUsed` values were printed from `library-filters.ts` bundled with esbuild
(`node.exe node_modules/esbuild/bin/esbuild src/renderer/model/data/library-filters.ts --bundle --platform=node --format=cjs --outfile=<scratch>.js`)
run with the machine's zone (UTC+7, no daylight saving) and with `TZ=UTC`, `now = new Date(2026, 11, 12, 10, 30)`; the ms values are
`Date.parse` of the ISO strings; the three extra query cases came from `filterSongs`, 2026-12-18; reference Rust bodies gave 0 mismatches.
Dry run: shapes + tests compile (cargo test --no-run), 2026-12-18 (stand-in `content.rs` written from the naming rule).

## Port notes

- `localeCompare(b, undefined, { sensitivity: 'base' })`: compare `to_lowercase()` of the names (`sort_by_key`); ASCII values only here.
- `uniqueCaseInsensitive`: trimmed value, skip blank, key is the lowercase; the first spelling wins.
- Collection counts re-scan all songs: a song counts when any of its collections, trimmed and lowercased, equals the key.
- The query haystack is exactly `"<title> <author> <key> <ccli> <tags joined by one space> <slug>"` (absent author, key, ccli are empty strings), lowercased; it can match across fields.
- `collection !== null` -> `Some(c)`: `Some("")` is NOT "no filter"; it matches nothing (no song has an empty collection).
- Clippy (`collapsible_if`, edition 2024) rejects `if let Some(x) = a { if cond { .. } }`; write `if let Some(x) = a && cond { .. }`.
- `Boolean(item.lastPresentedAt)` -> `Some` and not empty; `corrupt === true` -> `corrupt == Some(true)` (`SongSummary.corrupt` is `Option<bool>`).
- Recent sort is descending on the `last_presented_at` strings (`b.cmp(a)`, stable `sort_by`), then `truncate(RECENT_SONG_LIMIT)`.
- Local calendar day = `(epoch_ms + offset_minutes * 60_000).div_euclid(DAY_MS)`; `day_diff = now_day - when_day`; negative (future) and 7 or more fall to the date label.
- `matched_slugs` (React lines 82-85, 93-99, 117-121): rank map only when `query` (trimmed) is non-empty and
  `matched_slugs` is `Some`; a repeated slug keeps its LAST index (JS `new Map`). With the map: keep a song only if its slug
  is in the map (skip `matchesQuery`); smart filter and collection still apply. After filtering: Recent sorts as usual and
  ignores ranks; otherwise stable `sort_by_key(rank)`. matchedSlugs vectors: real `filterSongs` (esbuild bundle) on node 26, 2026-12-19.
- `Math.round` on the day difference is not needed: both days are whole integers.
- ISO parsing (`new Date(string)`, invalid -> dash) is NOT ported here: the caller passes epoch ms or `None`.

## Edits outside the new code

- `C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\ui\src\lib.rs`: add `pub mod filters;` keeping the `pub mod` lines in alphabetical order (after `control`, before `mock_data`).

## Out of scope

- ISO timestamp parsing, the Media tab filter (card 037), Slint wiring, Cargo.toml.
