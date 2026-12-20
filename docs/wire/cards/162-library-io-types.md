# Card 162: song / presentation / template / layout / backup request and result types (core)
Milestone: M3 (songs), M23.2 (presentations), M9 (templates), M10 (stage layouts), M33 (backup)
Tier: small
Size: large
Crate: presenting-core
Filter: library_types::tests::io_types_
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\core\src\library_types.rs (new)
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\core\src\lib.rs

## Goal
The shared request/result types the library services take and return exist in core with
React's JSON names, so services (cards 056-071) and later `core::ports` use one definition.

## Read (React, read only, only these lines)
- C:\Users\yahuariel\Documents\Code\presenting-app\src\shared\types.ts lines 340-349,
  596-634, 661-687, 724-733, 1086-1104

## Rust shape (copy exactly; each struct and field gets a one-line `///` naming the TS field)
Every struct: `#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]` and
`#[serde(rename_all = "camelCase")]` (`Vec<Template>` is `Default` even though `Template` is
not). Every `Option` field:
`#[serde(default, skip_serializing_if = "Option::is_none")]`. Every `Vec` field of an input type
(`tags`, `collections`, `slides`): `#[serde(default)]`.

    use std::collections::BTreeMap;
    use crate::content::{PresentationSummary, Section, SongMeta, SongSummary};
    use crate::types::{StageLayout, Template};

    pub struct SongListResult { pub songs: Vec<SongSummary>, pub corrupt_count: u32 }
    pub struct ImportSongInput { pub lyrics_text: String, pub title_fallback: Option<String>,
      pub max_lines_per_slide: Option<u32>, pub section_types: Option<BTreeMap<String, String>> }
    /// `meta` is `Omit<SongMeta, 'slug' | 'schemaVersion'>`: send any slug / schemaVersion, they are ignored.
    pub struct SaveSongInput { pub slug: String, pub meta: SongMeta, pub lyrics_raw: String }
    pub struct CreateSongInput { pub title: Option<String>, pub max_lines_per_slide: Option<u32>,
      pub lyrics_text: Option<String>, pub author: Option<String>, pub ccli: Option<String>,
      pub key: Option<String>, pub copyright: Option<String>, pub tags: Option<Vec<String>> }
    pub struct UpdateSongPropertiesInput { pub slug: String, pub title: String, pub author: Option<String>,
      pub ccli: Option<String>, pub key: Option<String>, pub copyright: Option<String>,
      pub tags: Vec<String>, pub max_lines_per_slide: Option<u32> }
    pub struct PresentationListResult { pub presentations: Vec<PresentationSummary>, pub corrupt_count: u32 }
    pub struct CreatePresentationSlideInput { pub section_label: Option<String>, pub title: Option<String>, pub body: Option<String> }
    pub struct CreatePresentationInput { pub title: String, pub tags: Option<Vec<String>>,
      pub collections: Option<Vec<String>>, pub default_template: Option<String>,
      pub slides: Option<Vec<CreatePresentationSlideInput>> }
    pub struct SavePresentationInput { pub slug: String, pub title: String, pub tags: Vec<String>,
      pub collections: Vec<String>, pub default_template: Option<String>, pub sections: Vec<Section> }
    pub struct CorruptFileSummary { pub id: String, pub file_name: String, pub message: String }
    /// React `TemplateCorruptSummary` and `StageLayoutCorruptSummary` (same fields).
    pub type TemplateCorruptSummary = CorruptFileSummary;
    pub type StageLayoutCorruptSummary = CorruptFileSummary;
    pub struct TemplateListResult { pub templates: Vec<Template>, pub corrupt: Vec<CorruptFileSummary> }
    pub struct StageLayoutListResult { pub layouts: Vec<StageLayout>, pub corrupt: Vec<CorruptFileSummary> }
    pub struct BackupArchiveInfo { pub file_name: String, pub file_path: String, pub size_bytes: u64,
      pub created_at: String, pub include_media: bool, pub entry_count: u32 }
    pub struct CreateBackupOptions { pub include_media: Option<bool>, pub destination_path: Option<String> }
    pub struct RestoreBackupResult { pub restored_files: u32, pub source_path: String, pub include_media: bool }

Banner: `//! presenting_core::library_types -- request / result types of the library services (TS shared/types.ts).`
plus Layer core / Rank 1 / Invariant "JSON names equal the TS fields" lines.

## Tests
Write first, at the end of library_types.rs, `#[cfg(test)] mod tests` with
`#[allow(clippy::unwrap_used, clippy::expect_used)]`.
- `io_types_song_inputs_from_json`: `serde_json::from_str::<CreateSongInput>(r#"{"title":"T","maxLinesPerSlide":3}"#)`
  -> title Some("T"), max lines Some(3), tags None; `ImportSongInput` from `{"lyricsText":"x"}` ->
  lyrics `x`, rest None; `UpdateSongPropertiesInput` from `{"slug":"a","title":"B"}` -> tags `[]`.
- `io_types_results_to_json`: `SongListResult{songs: vec![], corrupt_count: 2}` ->
  `{"songs":[],"corruptCount":2}`; `RestoreBackupResult{3, "C:/b.zip", true}` ->
  `{"restoredFiles":3,"sourcePath":"C:/b.zip","includeMedia":true}`;
  `BackupArchiveInfo{"b.zip","C:/b.zip",10,"2026-12-13T10:00:00.000Z",false,4}` ->
  `{"fileName":"b.zip","filePath":"C:/b.zip","sizeBytes":10,"createdAt":"2026-12-13T10:00:00.000Z","includeMedia":false,"entryCount":4}`.
- `io_types_presentation_inputs`: `CreatePresentationInput` from
  `{"title":"S","slides":[{"body":"Faithfulness"}]}` -> one slide, body Some, label None;
  serialize `CreateBackupOptions::default()` -> `{}`.
- `io_types_corrupt_summary`: `CorruptFileSummary{"x","x.json","bad"}` ->
  `{"id":"x","fileName":"x.json","message":"bad"}`.
Vectors verified: JSON names copied from React types.ts lines listed under Read (2026-12-20);
serde output shapes follow `rename_all = "camelCase"` + `skip_serializing_if`.

## Port notes
- `SaveSongInput.meta` reuses `SongMeta` unchanged (its `slug`/`schema_version` are ignored by
  `save_song`); Rust callers build the struct directly, so no JSON test for `SaveSongInput`.
- No functions in this card.

## Edits outside the new code
- crates\core\src\lib.rs: add `pub mod library_types;` after `pub mod library_change;` if that
  line exists, else after `pub mod group_colors;` (alphabetical).

## Out of scope
- Using the types (cards 056-071); `core::ports` (card 079).
