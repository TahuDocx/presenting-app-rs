# Card 037: Media tab filter and pick-list scroll helpers
Milestone: M5 (Media tab search and type chips; pick-list scroll and selection runs)
Tier: small
Size: large
Crate: presenting-ui
Filter: tests::pick_
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\ui\src\filters.rs
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\ui\src\list_scroll.rs (new)
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\ui\src\lib.rs

Needs card 036 done (it created `filters.rs`; do not change anything it wrote) and card 151
(`presenting_core::media::{MediaItem, MediaKind}`). Both files go in `crates/ui/src/`, not in a `lib` folder.

## Goal

`filter_media_items`, `media_kind_chips`, `center_scroll_top`, `selection_run_positions` return the same
values as React's `media-filter.ts` and `list-scroll.ts`.

## Read (React, read only, only these lines)

- C:\Users\yahuariel\Documents\Code\presenting-app\src\renderer\lib\media-filter.ts lines 1-45: everything
- C:\Users\yahuariel\Documents\Code\presenting-app\src\renderer\lib\list-scroll.ts lines 1-54: everything
- C:\Users\yahuariel\Documents\Code\presenting-app\tests\renderer\lib\media-filter.test.ts lines 9-43: all tests
- C:\Users\yahuariel\Documents\Code\presenting-app\tests\renderer\lib\list-scroll.test.ts lines 11-45: all tests

## Rust shape (copy exactly; you write only the function bodies)

In `filters.rs`: change the top import to add `use presenting_core::media::{MediaItem, MediaKind};` (below the
`SongSummary` import), then add after `format_last_used` (and its helpers), before `#[cfg(test)]`:

    /// Active type chip of the Media tab: every kind, or one media kind.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum MediaKindFilter {
      /// No kind restriction.
      All,
      /// Only this kind.
      Kind(MediaKind),
    }

    /// One chip of the Media tab type row.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct MediaKindChip {
      /// Filter the chip selects.
      pub value: MediaKindFilter,
      /// Chip text.
      pub label: &'static str,
    }

    /// Anything the Media tab can filter: a file name and a media kind.
    pub trait MediaListEntry {
      /// File name shown in the list.
      fn entry_name(&self) -> &str;
      /// Media kind of the entry.
      fn entry_kind(&self) -> MediaKind;
    }

    impl MediaListEntry for MediaItem {
      fn entry_name(&self) -> &str   // &self.record.name
      fn entry_kind(&self) -> MediaKind   // self.record.kind
    }

    /// Keep the entries whose name contains `query` (trimmed, case-insensitive) and whose kind matches
    /// `kind_filter`; original order.
    #[must_use]
    pub fn filter_media_items<'a, T: MediaListEntry>(
      items: &'a [T],
      query: &str,
      kind_filter: MediaKindFilter,
    ) -> Vec<&'a T>

    /// `All` plus one chip per kind present in `items`, in the fixed order Video, Image, Audio
    /// (labels `"All"`, `"Video"`, `"Image"`, `"Audio"`).
    #[must_use]
    pub fn media_kind_chips<T: MediaListEntry>(items: &[T]) -> Vec<MediaKindChip>

New file `list_scroll.rs`:

    //! ui::list_scroll -- Pure helpers for pick lists: centre-the-selection scroll offset, joined-run positions.
    //! Layer: ui  Rank: 0 (std only; no Slint)
    //! Invariant: the offset is clamped to 0..(content - view); a run position is `None` for an unselected row.

    /// Position of a selected row inside a run of adjacent selected rows.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum SelectionRunPosition {
      /// Selected row with no selected neighbour.
      Single,
      /// First row of a run.
      Start,
      /// Row inside a run.
      Mid,
      /// Last row of a run.
      End,
    }

    /// Scroll offset (px) that centres an item in its scroll view, never below 0 or above
    /// `content_height - view_height` (0 when the content fits).
    #[must_use]
    pub fn center_scroll_top(item_top: f32, item_height: f32, view_height: f32, content_height: f32) -> f32

    /// Classify each row of a selection mask as the start, middle, end or a lone row of its run;
    /// `None` where the row is not selected.
    #[must_use]
    pub fn selection_run_positions(selected: &[bool]) -> Vec<Option<SelectionRunPosition>>

## Tests

Write first. In `filters.rs` add to the existing `mod tests` (do not touch other tests); in `list_scroll.rs` a new
`#[cfg(test)] mod tests` with `#[allow(clippy::unwrap_used, clippy::expect_used)]` and `use super::*;`. Every test name
starts with `pick_`. In `filters.rs` tests add a local `struct Entry { id: &'static str, name: &'static str, kind: MediaKind }`
that implements `MediaListEntry` (returning `self.name`, `self.kind`), `fn entries() -> Vec<Entry>`:
`a` `"Amber Particles Loop.mp4"` Video; `b` `"Mountain Dawn Still.jpg"` Image; `c` `"Church Logo Dark.png"` Image;
`d` `"Piano Pad.wav"` Audio; and `fn kept_ids(query: &str, kind: MediaKindFilter) -> Vec<&'static str>` (ids of `filter_media_items`).

- `pick_media_filter_by_query_and_kind` (query, kind -> ids): (`""`, All) `["a","b","c","d"]`; (`"  dawn "`, All) `["b"]`;
  (`"LOOP"`, All) `["a"]`; (`""`, Kind(Image)) `["b","c"]`; (`""`, Kind(Audio)) `["d"]`; (`"logo"`, Kind(Image)) `["c"]`;
  (`"logo"`, Kind(Video)) `[]`; (`"zzz"`, All) `[]`; (`"   "`, All) `["a","b","c","d"]`
- `pick_media_kind_chips_in_fixed_order`: chip values of `entries()` == `[All, Kind(Video), Kind(Image), Kind(Audio)]`;
  of only entry `b` == `[All, Kind(Image)]`; of an empty list == `[MediaKindChip { value: All, label: "All" }]`;
  labels of `entries()` == `["All","Video","Image","Audio"]`
- `pick_scroll_centres_and_clamps` (`center_scroll_top(item_top, item_height, view_height, content_height)`):
  (100, 26, 132, 1000) -> 47; (10, 26, 132, 1000) -> 0; (980, 26, 132, 1000) -> 868; (20, 26, 132, 100) -> 0 (all `f32`, compare with `==`)
- `pick_scroll_run_positions` (`selection_run_positions`): `[false,true,true,true,false,true]` ->
  `[None, Some(Start), Some(Mid), Some(End), None, Some(Single)]`; `[]` -> `[]`; `[true,true]` -> `[Some(Start), Some(End)]`;
  `[true]` -> `[Some(Single)]`; `[false,false]` -> `[None, None]`

Vectors verified: `& "$env:APPDATA\fnm\node-versions\v26.13.1\installation\node.exe" node_modules/vitest/vitest.mjs run tests/renderer/lib/media-filter.test.ts`
-> `Tests  5 passed (5)`, and `.../tests/renderer/lib/list-scroll.test.ts` -> `Tests  7 passed (7)`; the extra values (`"zzz"`, blank query,
single-row and all-false masks) follow directly from the code (no arithmetic involved), 2026-12-18; reference Rust bodies gave 0 mismatches.
Dry run: shapes + tests compile (cargo test --no-run), 2026-12-18.

## Port notes

- JS `query.trim().toLowerCase()` empty means no name restriction; `kind_filter === 'all'` means no kind restriction.
- `MediaKindFilter` replaces the TS string union `'all' | MediaKind`.
- `filter_media_items` returns references (`Vec<&T>`) in the original order; it never reorders.
- `Math.min(max_top, Math.max(0, wanted))` -> `wanted.max(0.0).min(max_top)` with `max_top = (content - view).max(0.0)`.
- Run position: previous row selected is `idx > 0 && selected[idx - 1]`; next is `idx + 1 < len && selected[idx + 1]`; (prev, next) = (true, true) Mid, (true, false) End, (false, true) Start, (false, false) Single.
- Run-position enum variants are named `Single`, `Start`, `Mid`, `End` (TS strings `'single'`, `'start'`, `'mid'`, `'end'`).

## Edits outside the new code

- `C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\ui\src\lib.rs`: add `pub mod list_scroll;` keeping the `pub mod` lines in alphabetical order (after `filters`, before `mock_data`).

## Out of scope

- Song filters (card 036), Slint wiring, Cargo.toml.
