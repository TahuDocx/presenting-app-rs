//! presenting_core::transfer -- Types for Full Machine Transfer and Single Service Bundle archives (M33.4).
//! Layer: core  Rank: 1 (depends only on core::media and serde)
//! Invariant: Serialized JSON keys are camelCase (`transfer-manifest.json`); `settings.machine.json` is never part of a transfer archive.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::media::MediaRecord;

/// Current schema version of `transfer-manifest.json`.
pub const CURRENT_TRANSFER_MANIFEST_VERSION: u32 = 1;

/// Canonical manifest file name inside every transfer or service bundle `.zip`.
pub const TRANSFER_MANIFEST_FILE: &str = "transfer-manifest.json";

/// Kind of portable transfer archive.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TransferArchiveKind {
  /// Complete library transfer (canonical files, media, optional custom Bibles).
  FullLibrary,
  /// Single Service Plan plus only its referenced songs, presentations, templates, stage layouts, and media.
  ServiceBundle,
}

/// How import handles items that already exist in the target library.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TransferConflictPolicy {
  /// Add missing items; on conflict, keep whichever version is newer.
  #[default]
  MergeKeepNewer,
  /// Add missing items; on conflict, overwrite with the archive version.
  OverwriteConflicts,
  /// Clear the target canonical library and media folder before extracting (FullLibrary only; never touches settings.machine.json).
  ReplaceLibrary,
}

/// Item counts inside a transfer archive.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TransferCounts {
  /// Number of song folders.
  pub songs: u32,
  /// Number of presentation folders.
  pub presentations: u32,
  /// Number of service playlists.
  pub playlists: u32,
  /// Number of templates.
  pub templates: u32,
  /// Number of stage layouts.
  pub stage_layouts: u32,
  /// Number of confidence layouts.
  pub confidence_layouts: u32,
  /// Number of media files bundled under `media/`.
  pub media_files: u32,
  /// Number of custom Bible `.sqlite` files bundled under `bibles/`.
  pub custom_bibles: u32,
}

/// Manifest stored as `transfer-manifest.json` at the root of every transfer archive.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TransferManifest {
  /// Manifest schema version.
  pub schema_version: u32,
  /// Full library transfer vs single service bundle.
  pub kind: TransferArchiveKind,
  /// ISO-8601 UTC export timestamp.
  pub exported_at: String,
  /// Exporting app version.
  pub app_version: String,
  /// Exporting OS platform (`win32`, `darwin`, `linux`).
  pub source_platform: String,
  /// Service playlist id (present for `ServiceBundle`).
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub playlist_id: Option<String>,
  /// Service playlist display name (present for `ServiceBundle`).
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub playlist_name: Option<String>,
  /// Whether custom user-imported Bibles were bundled.
  #[serde(default)]
  pub include_custom_bibles: bool,
  /// Item counts contained in the archive.
  #[serde(default)]
  pub counts: TransferCounts,
  /// Map from external/legacy media path or `media://` URL to archived `media/<rel>` path.
  #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
  pub external_media_map: BTreeMap<String, String>,
  /// Subset of `media.json` records bundled with a `ServiceBundle`.
  #[serde(default, skip_serializing_if = "Vec::is_empty")]
  pub media_records: Vec<MediaRecord>,
}

/// Options for exporting a Full Library Transfer `.zip`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportLibraryTransferOptions {
  /// Destination `.zip` file path.
  pub destination_path: String,
  /// Whether to include user-imported (non-bundled) `bibles/*.sqlite` files.
  #[serde(default)]
  pub include_custom_bibles: bool,
}

/// Options for exporting a Single Service Bundle `.zip`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportServiceBundleOptions {
  /// Service playlist id to bundle.
  pub playlist_id: String,
  /// Destination `.zip` file path.
  pub destination_path: String,
}

/// Result returned after exporting a transfer or service bundle archive.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TransferExportResult {
  /// Archive kind exported.
  pub kind: TransferArchiveKind,
  /// Output archive file name.
  pub file_name: String,
  /// Full output archive path.
  pub file_path: String,
  /// Archive size in bytes.
  pub size_bytes: u64,
  /// Total ZIP entries written.
  pub entry_count: u32,
  /// Bundled content counts.
  pub counts: TransferCounts,
  /// Count of referenced media files that were missing on disk and could not be bundled.
  pub missing_media_count: u32,
}

/// Per-category conflict counts computed during dry-run archive inspection.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TransferConflictSummary {
  /// Conflicting song slugs.
  pub songs: u32,
  /// Conflicting presentation slugs.
  pub presentations: u32,
  /// Conflicting playlist ids.
  pub playlists: u32,
  /// Conflicting template ids.
  pub templates: u32,
  /// Conflicting stage layout ids.
  pub stage_layouts: u32,
  /// Conflicting confidence layout ids.
  pub confidence_layouts: u32,
  /// Conflicting media file paths.
  pub media_files: u32,
  /// Conflicting custom Bible files.
  pub custom_bibles: u32,
  /// Total conflicting items across all categories.
  pub total: u32,
}

/// Dry-run preview produced before importing a transfer or service bundle archive.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TransferInspectResult {
  /// Resolved source `.zip` path.
  pub source_path: String,
  /// Source file name.
  pub file_name: String,
  /// Archive size in bytes.
  pub size_bytes: u64,
  /// Parsed manifest from the archive.
  pub manifest: TransferManifest,
  /// Conflicts against the active target library.
  pub conflicts: TransferConflictSummary,
  /// Whether `TransferConflictPolicy::ReplaceLibrary` is permitted (true for `FullLibrary` only).
  pub can_replace_library: bool,
}

/// Options for importing a transfer or service bundle archive.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportTransferOptions {
  /// Source `.zip` file path.
  pub zip_path: String,
  /// Conflict resolution policy.
  pub conflict_policy: TransferConflictPolicy,
}

/// Result returned after importing a transfer or service bundle archive.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TransferImportResult {
  /// Archive kind imported.
  pub kind: TransferArchiveKind,
  /// Source `.zip` file path.
  pub source_path: String,
  /// Policy applied during import.
  pub conflict_policy: TransferConflictPolicy,
  /// Number of files written into the target library.
  pub imported_files: u32,
  /// Number of conflicting items kept from the target library.
  pub skipped_conflicts: u32,
  /// Number of conflicting items overwritten by the archive.
  pub overwritten_conflicts: u32,
  /// Number of legacy absolute or `media://` paths remapped to target portable `media/<rel>`.
  pub remapped_media_refs: u32,
  /// Imported service playlist id (present for `ServiceBundle`).
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub imported_playlist_id: Option<String>,
}
