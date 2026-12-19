# Card 020: flatten a deck into slides with their output content
Milestone: M2 (group-colors: deck flattening)
Tier: small
Size: large
Crate: presenting-core
Filter: group_colors::tests::flat_
Deps: 019 (helpers `sample_deck`, `resolve_ordered_sections`), 144 (`crate::content::{DeckItem, Slide}`), 006 (`lyrics::format_deck_copyright`, done)
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\core\src\group_colors.rs

## Goal

`build_flat_deck_slides(Some(&deck))` returns the same flat list and the same `SlideContent` per
slide as React `buildFlatDeckSlides`.

## Read (React, read only, only these lines)

- C:\Users\yahuariel\Documents\Code\presenting-app\src\renderer\render\group-colors.ts lines 31-40,
  176-226: `FlatDeckSlide`, `buildFlatDeckSlides`
- C:\Users\yahuariel\Documents\Code\presenting-app\tests\renderer\render\group-colors.test.ts lines
  17-48 (`makeSampleDeck`), 93-160 (the `buildFlatDeckSlides` tests)

## Rust shape (copy exactly; you write only the function body)

Change the import lines at the top of group_colors.rs to (keeping the rest):

    use crate::content::{DeckItem, Section, Slide, Song};
    use crate::lyrics::{DeckMeta, format_deck_copyright};
    use crate::types::{OutputArrangementSection, OutputDeckArrangement, OutputDeckSection, SlideContent};

Add above `#[cfg(test)]`:

    /// One slide of a flattened deck with its section position (`FlatDeckSlide` in React; in memory only).
    #[derive(Debug, Clone, PartialEq)]
    pub struct FlatDeckSlide {
      /// 0-based position in the flattened deck.
      pub flat_index: usize,
      /// Id of the section the slide belongs to.
      pub section_id: String,
      /// Label of that section.
      pub section_label: String,
      /// Type id of that section.
      pub section_type: String,
      /// 0-based position inside the section.
      pub slide_index_in_section: usize,
      /// True for the first slide of a section.
      pub is_section_start: bool,
      /// The source slide.
      pub slide: Slide,
      /// Content sent to the output for this slide.
      pub content: SlideContent,
    }

    /// Flatten the deck (sections in `resolve_ordered_sections` order) into `FlatDeckSlide`s.
    /// `None` deck gives an empty list. `content` per slide: `id` = slide id, `title` = deck title,
    /// `song_key` = deck key only when not empty, `section_label`/`section_type` of the section,
    /// `slide_number` = flat index + 1, `total_slides` = slides in the ordered deck, `lines`,
    /// `notes` and `reference` only when not empty, `copyright` = `format_deck_copyright` of the
    /// deck's copyright/author/ccli, `elements`, `background`, `verse_spans` copied as they are
    /// (`Some(vec![])` stays `Some(vec![])`); every other field `None` (`..SlideContent::default()`).
    #[must_use]
    pub fn build_flat_deck_slides(deck: Option<&DeckItem>) -> Vec<FlatDeckSlide>

## Tests

Write first, inside the existing `mod tests` of group_colors.rs. Reuse `sample_deck()` from card 019
and add:

    fn bible_deck() -> DeckItem {
      serde_json::from_value(serde_json::json!({
        "id": "d", "kind": "bible", "title": "John", "key": "G", "author": "Anon",
        "sections": [{ "id": "a", "label": "A", "type": "verse", "slides": [
          { "id": "x1", "lines": ["l1"], "notes": "N", "reference": "John 3:16", "verseSpans": [] },
          { "id": "x2", "lines": ["l2"], "notes": "", "reference": "" } ] }]
      }))
      .unwrap()
    }

- `flat_empty_for_missing_deck`: `None` -> empty vec
- `flat_flattens_sections_in_order`: `sample_deck()` -> 4 items. Item 0: `flat_index` 0, section
  `sec-v1` / `Verse 1` / `verse`, `slide_index_in_section` 0, `is_section_start` true, content id `s1`,
  title `Some("Sample Song")`, section_label `Some("Verse 1")`, lines `["Line 1","Line 2"]`, copyright
  `Some("Public Domain")`, slide_number `Some(1)`, total_slides `Some(4)`. Item 1: `flat_index` 1,
  `sec-v1`, `slide_index_in_section` 1, start false. Item 2: `sec-c`, start true. Item 3: `sec-b`, start true
- `flat_respects_arrangement_by_id_or_label`: arrangement `["sec-c","Verse 1","sec-c"]` -> slide ids
  `["s3","s1","s2","s3"]`, flat indexes `[0,1,2,3]`, starts `[true,true,false,true]`, item 3
  slide_number `Some(4)`
- `flat_propagates_slide_background_across_repeated_sections`: `deck.ccli = Some("22025")`, arrangement
  `["Chorus","Verse 1","Chorus"]`, background (from JSON `{"kind":"image","src":"media://chorus-bg.png",
  "fit":"cover"}`) set on `deck.sections[1].slides[0]`. Items 0 and 3 have `content.background ==
  Some(bg)`, item 1 has `None`; item 0 copyright `Some("Public Domain \u{b7} CCLI #22025")`
- `flat_optional_fields_only_when_not_empty`: `bible_deck()`; `serde_json::to_value(&item.content)`
  of the two items equals (as one JSON array)
  `[{"id":"x1","title":"John","songKey":"G","sectionLabel":"A","sectionType":"verse","slideNumber":1,
  "totalSlides":2,"lines":["l1"],"notes":"N","copyright":"Anon","verseSpans":[],"reference":"John 3:16"},
  {"id":"x2","title":"John","songKey":"G","sectionLabel":"A","sectionType":"verse","slideNumber":2,
  "totalSlides":2,"lines":["l2"],"copyright":"Anon"}]`
- `flat_blank_key_and_ccli_only_copyright`: `bible_deck()` with `key = Some("")`, `author = None`,
  `ccli = Some("123")` -> item 0 `song_key` `None`, copyright `Some("CCLI #123")`; then `ccli = None`
  -> copyright `None`

Vectors verified: React test file green (`Tests  16 passed (16)`); the optional-field values computed by
bundling group-colors.ts with esbuild and running it on node 26 (script
`...\scratchpad\writerB\flat_vec.ts`), 2026-12-18.
Dry run: shapes + tests compile (cargo test --no-run), 2026-12-18; reference body passed 6/6.

## Port notes

- JS truthiness: `deck.key ?`, `slide.notes ?`, `slide.reference ?` skip `""` (use `.filter(|t| !t.is_empty())`);
  `slide.verseSpans ?` and `slide.background ?` only skip a missing value, so an empty list is kept.
- `format_deck_copyright(&DeckMeta { copyright: deck.copyright.as_deref(), author: ..., ccli: ... })`
  already trims; do not re-implement it.
- Counters are `usize`; `slide_number` / `total_slides` are `u32`: `u32::try_from(n).ok()`.
- Compute `total` once from the ordered sections, before the loop.

## Edits outside the new code

- None.

## Out of scope

- `compute_next_slide_action` (card 021), `section_color` changes, `content.rs`, `lib.rs`.
