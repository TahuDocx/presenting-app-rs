# Card 158: search index record fields for songs and presentations (core, pure)
Milestone: M15 (library search)
Tier: small
Size: large
Crate: presenting-core
Filter: search::tests::search_record_
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\core\src\search.rs

Needs card 078 done (search.rs exists with its `mod tests`).

## Goal
`extract_song_search_fields` and `extract_presentation_search_fields` build the same
`IndexedRecord` as React's `extractSongSearchFields` / `extractPresentationSearchFields`
(lyrics parsed so section headers, chords and `@` directives are not indexed).

## Read (React, read only, only these lines)
- C:\Users\yahuariel\Documents\Code\presenting-app\src\main\services\search.ts lines 30-51, 80-138
- Rust: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\core\src\lyrics.rs lines 145-185
  (`ParseLyricsOptions`, `parse_lyrics_text`); crates\core\src\content.rs (`Presentation`, `Section`, `Slide`)

## Rust shape (copy signatures exactly; append to search.rs)
    /// One `library_fts` row plus its change stamp (React `IndexedRecord`).
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct IndexedRecord { pub item_key: String, pub kind: SearchItemKind, pub slug: String,
      pub title: String, pub author: String, pub tags: String, pub body: String, pub stamp: String }
    /// The song fields React's `extractSongSearchFields` reads.
    #[derive(Debug, Clone, Copy)]
    pub struct SongSearchInput<'a> { pub slug: &'a str, pub title: &'a str, pub author: Option<&'a str>,
      pub tags: &'a [String], pub lyrics_raw: &'a str, pub max_lines_per_slide: Option<u32> }
    /// `"<kind>:<slug>"` (React `itemKey`).
    #[must_use] pub fn search_item_key(kind: SearchItemKind, slug: &str) -> String
    #[must_use] pub fn extract_song_search_fields(song: SongSearchInput<'_>, stamp: &str) -> IndexedRecord
    #[must_use] pub fn extract_presentation_search_fields(presentation: &Presentation, stamp: &str) -> IndexedRecord

## Tests
Add to `mod tests` in search.rs.
- `search_record_song_strips_markup`: input slug `clean-lyrics-test`, title `Clean Lyrics Test`,
  author None, tags `["A","B c"]`, max lines Some(2), lyrics = these lines joined by `"\n"`:
  `[Bridge]`, `@note: Whisper softly here`, `@dwell: 4500`, `\[LiteralAtSign]` (Rust
  `"\\[LiteralAtSign]"`), `Through [G]many dangers [D]toils and snares`, `Line three`,
  `Line four`; stamp `st` -> item_key `song:clean-lyrics-test`, kind Song, author `""`, tags
  `A B c`, body `"\\[LiteralAtSign] Through many dangers toils and snares\nLine three Line four"`,
  stamp `st`.
- `search_record_song_one_line_slides`: slug `x`, title `X`, author Some(`Ann`), no tags, max
  lines Some(1), lyrics `"Title: X\n\n[Verse 1]\nOne\nTwo\n\n[Chorus]\nThree"`, stamp `""` ->
  author `Ann`, tags `""`, body `"One\nTwo\nThree"`.
- `search_record_presentation`: slug `sermon-notes`, title `Sermon Notes`, tags `["T1","T2"]`,
  one section with slide `s1` lines `["Perseverance", "  ", ""]` and elements: text `t1` text
  `Perseverance`, content `t2` text `ignored`, text `t3` text `""`; slide `s2` lines `["Second"]`
  no elements; stamp `9:9` -> item_key `presentation:sermon-notes`, kind Presentation, author
  `""`, tags `T1 T2`, body `"Perseverance\nPerseverance\nSecond"`.
Vectors verified: node 26 (esbuild bundle of search.ts calling both functions with these inputs)
2026-12-20. If the first test fails only on the `\[LiteralAtSign]` part, stop and report: it means
`parse_lyrics_text` differs from React (card 008), not this card.

## Port notes
- Song body: `parse_lyrics_text(lyrics_raw, &ParseLyricsOptions { max_lines_per_slide, section_types: None, title_fallback: None })`;
  for every section, every slide: `lines.join(" ")`; all joined with `"\n"`.
- Presentation body: per slide, each line whose `trim()` is non-empty (pushed untrimmed), then
  each element with `element_type == Text` and a non-empty `text`; joined with `"\n"`.
- `tags` = tags joined with one space.

## Edits outside the new code
- None.

## Out of scope
- SQLite (cards 159-161).
