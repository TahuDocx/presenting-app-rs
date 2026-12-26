//! presenting_core::library_types -- request / result types of the library services (TS shared/types.ts).
//! Layer: core  Rank: 1
//! Invariant: JSON names equal the TS fields.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::content::{PresentationSummary, Section, SongMeta, SongSummary};
use crate::types::{StageLayout, Template};

/// Result of listing songs (TS `SongListResult`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SongListResult {
  /// Listed song summaries (TS `songs`).
  pub songs: Vec<SongSummary>,
  /// Count of corrupt song files skipped (TS `corruptCount`).
  pub corrupt_count: u32,
}

/// Input for importing a song from raw lyrics text (TS `ImportSongInput`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportSongInput {
  /// Raw lyrics text to import (TS `lyricsText`).
  pub lyrics_text: String,
  /// Fallback title when none is parsed (TS `titleFallback`).
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub title_fallback: Option<String>,
  /// Maximum lines per slide override (TS `maxLinesPerSlide`).
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub max_lines_per_slide: Option<u32>,
  /// Map from section header to section type (TS `sectionTypes`).
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub section_types: Option<BTreeMap<String, String>>,
}

/// Input for saving an existing song (TS `SaveSongInput`).
///
/// `meta` is `Omit<SongMeta, 'slug' | 'schemaVersion'>`: send any slug / schemaVersion, they are ignored.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveSongInput {
  /// Song slug identifier (TS `slug`).
  pub slug: String,
  /// Song metadata (TS `meta`).
  pub meta: SongMeta,
  /// Raw lyrics file text (TS `lyricsRaw`).
  pub lyrics_raw: String,
}

/// Input for creating a new song (TS `CreateSongInput`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateSongInput {
  /// Optional song title (TS `title`).
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub title: Option<String>,
  /// Maximum lines per slide override (TS `maxLinesPerSlide`).
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub max_lines_per_slide: Option<u32>,
  /// Initial raw lyrics text (TS `lyricsText`).
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub lyrics_text: Option<String>,
  /// Song author (TS `author`).
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub author: Option<String>,
  /// CCLI song number (TS `ccli`).
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub ccli: Option<String>,
  /// Musical key (TS `key`).
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub key: Option<String>,
  /// Copyright notice (TS `copyright`).
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub copyright: Option<String>,
  /// Optional tags list (TS `tags`).
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub tags: Option<Vec<String>>,
}

/// Input for updating song properties without editing lyrics (TS `UpdateSongPropertiesInput`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateSongPropertiesInput {
  /// Song slug identifier (TS `slug`).
  pub slug: String,
  /// Song title (TS `title`).
  pub title: String,
  /// Song author (TS `author`).
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub author: Option<String>,
  /// CCLI song number (TS `ccli`).
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub ccli: Option<String>,
  /// Musical key (TS `key`).
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub key: Option<String>,
  /// Copyright notice (TS `copyright`).
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub copyright: Option<String>,
  /// Tags assigned to the song (TS `tags`).
  #[serde(default)]
  pub tags: Vec<String>,
  /// Maximum lines per slide override (TS `maxLinesPerSlide`).
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub max_lines_per_slide: Option<u32>,
}

/// Result of listing presentations (TS `PresentationListResult`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PresentationListResult {
  /// Listed presentation summaries (TS `presentations`).
  pub presentations: Vec<PresentationSummary>,
  /// Count of corrupt presentation files skipped (TS `corruptCount`).
  pub corrupt_count: u32,
}

/// Slide definition used when creating a presentation (TS `CreatePresentationSlideInput`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreatePresentationSlideInput {
  /// Optional section label (TS `sectionLabel`).
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub section_label: Option<String>,
  /// Optional slide title (TS `title`).
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub title: Option<String>,
  /// Optional slide body text (TS `body`).
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub body: Option<String>,
}

/// Input for creating a new presentation (TS `CreatePresentationInput`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreatePresentationInput {
  /// Presentation title (TS `title`).
  pub title: String,
  /// Optional tags list (TS `tags`).
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub tags: Option<Vec<String>>,
  /// Optional collections list (TS `collections`).
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub collections: Option<Vec<String>>,
  /// Optional default template identifier (TS `defaultTemplate`).
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub default_template: Option<String>,
  /// Optional initial slides (TS `slides`).
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub slides: Option<Vec<CreatePresentationSlideInput>>,
}

/// Input for saving an existing presentation (TS `SavePresentationInput`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavePresentationInput {
  /// Presentation slug identifier (TS `slug`).
  pub slug: String,
  /// Presentation title (TS `title`).
  pub title: String,
  /// Tags assigned to the presentation (TS `tags`).
  #[serde(default)]
  pub tags: Vec<String>,
  /// Collections containing the presentation (TS `collections`).
  #[serde(default)]
  pub collections: Vec<String>,
  /// Optional default template identifier (TS `defaultTemplate`).
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub default_template: Option<String>,
  /// Presentation sections and slides (TS `sections`).
  pub sections: Vec<Section>,
}

/// Summary of a corrupt library JSON file (TS `TemplateCorruptSummary` / `StageLayoutCorruptSummary`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CorruptFileSummary {
  /// Entry identifier derived from the filename (TS `id`).
  pub id: String,
  /// Original file name on disk (TS `fileName`).
  pub file_name: String,
  /// Human-readable parse or validation error message (TS `message`).
  pub message: String,
}

/// React `TemplateCorruptSummary` and `StageLayoutCorruptSummary` (same fields).
pub type TemplateCorruptSummary = CorruptFileSummary;
/// React `StageLayoutCorruptSummary` (same fields as `CorruptFileSummary`).
pub type StageLayoutCorruptSummary = CorruptFileSummary;

/// Result of listing templates (TS `TemplateListResult`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TemplateListResult {
  /// Valid loaded templates (TS `templates`).
  pub templates: Vec<Template>,
  /// Corrupt template files encountered (TS `corrupt`).
  pub corrupt: Vec<CorruptFileSummary>,
}

/// Result of listing stage layouts (TS `StageLayoutListResult`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StageLayoutListResult {
  /// Valid loaded stage layouts (TS `layouts`).
  pub layouts: Vec<StageLayout>,
  /// Corrupt stage layout files encountered (TS `corrupt`).
  pub corrupt: Vec<CorruptFileSummary>,
}

/// Metadata describing a backup archive on disk (TS `BackupArchiveInfo`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupArchiveInfo {
  /// Archive file name (TS `fileName`).
  pub file_name: String,
  /// Full path to the archive file (TS `filePath`).
  pub file_path: String,
  /// Archive size in bytes (TS `sizeBytes`).
  pub size_bytes: u64,
  /// ISO-8601 creation timestamp (TS `createdAt`).
  pub created_at: String,
  /// Whether media files are included in the archive (TS `includeMedia`).
  pub include_media: bool,
  /// Number of entries inside the archive (TS `entryCount`).
  pub entry_count: u32,
}

/// Options for creating a backup archive (TS `CreateBackupOptions`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateBackupOptions {
  /// Whether to include media files (TS `includeMedia`).
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub include_media: Option<bool>,
  /// Optional destination path override (TS `destinationPath`).
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub destination_path: Option<String>,
}

/// Result of restoring a backup archive (TS `RestoreBackupResult`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RestoreBackupResult {
  /// Number of files restored (TS `restoredFiles`).
  pub restored_files: u32,
  /// Source archive path (TS `sourcePath`).
  pub source_path: String,
  /// Whether media files were included in the restore (TS `includeMedia`).
  pub include_media: bool,
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
  use super::*;

  #[test]
  fn io_types_song_inputs_from_json() {
    let created: CreateSongInput =
      serde_json::from_str(r#"{"title":"T","maxLinesPerSlide":3}"#).unwrap();
    assert_eq!(created.title.as_deref(), Some("T"));
    assert_eq!(created.max_lines_per_slide, Some(3));
    assert_eq!(created.tags, None);

    let imported: ImportSongInput = serde_json::from_str(r#"{"lyricsText":"x"}"#).unwrap();
    assert_eq!(imported.lyrics_text, "x");
    assert_eq!(imported.title_fallback, None);
    assert_eq!(imported.max_lines_per_slide, None);
    assert_eq!(imported.section_types, None);

    let updated: UpdateSongPropertiesInput =
      serde_json::from_str(r#"{"slug":"a","title":"B"}"#).unwrap();
    assert_eq!(updated.slug, "a");
    assert_eq!(updated.title, "B");
    assert!(updated.tags.is_empty());
  }

  #[test]
  fn io_types_results_to_json() {
    let list = SongListResult {
      songs: vec![],
      corrupt_count: 2,
    };
    assert_eq!(
      serde_json::to_string(&list).unwrap(),
      r#"{"songs":[],"corruptCount":2}"#
    );

    let restored = RestoreBackupResult {
      restored_files: 3,
      source_path: "C:/b.zip".to_string(),
      include_media: true,
    };
    assert_eq!(
      serde_json::to_string(&restored).unwrap(),
      r#"{"restoredFiles":3,"sourcePath":"C:/b.zip","includeMedia":true}"#
    );

    let info = BackupArchiveInfo {
      file_name: "b.zip".to_string(),
      file_path: "C:/b.zip".to_string(),
      size_bytes: 10,
      created_at: "2026-12-13T10:00:00.000Z".to_string(),
      include_media: false,
      entry_count: 4,
    };
    assert_eq!(
      serde_json::to_string(&info).unwrap(),
      r#"{"fileName":"b.zip","filePath":"C:/b.zip","sizeBytes":10,"createdAt":"2026-12-13T10:00:00.000Z","includeMedia":false,"entryCount":4}"#
    );
  }

  #[test]
  fn io_types_presentation_inputs() {
    let created: CreatePresentationInput =
      serde_json::from_str(r#"{"title":"S","slides":[{"body":"Faithfulness"}]}"#).unwrap();
    assert_eq!(created.title, "S");
    let slides = created.slides.unwrap();
    assert_eq!(slides.len(), 1);
    assert_eq!(slides[0].body.as_deref(), Some("Faithfulness"));
    assert_eq!(slides[0].section_label, None);

    assert_eq!(
      serde_json::to_string(&CreateBackupOptions::default()).unwrap(),
      "{}"
    );
  }

  #[test]
  fn io_types_corrupt_summary() {
    let summary = CorruptFileSummary {
      id: "x".to_string(),
      file_name: "x.json".to_string(),
      message: "bad".to_string(),
    };
    assert_eq!(
      serde_json::to_string(&summary).unwrap(),
      r#"{"id":"x","fileName":"x.json","message":"bad"}"#
    );
  }
}
