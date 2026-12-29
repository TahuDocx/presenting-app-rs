//! presenting_services::transfer -- Full Machine Transfer & Single Service Bundle export/inspect/import (M33.4).
//! Layer: services  Rank: 5  (depends on core, infra, and lower-rank services; never ui, remote-server, or app)
//! Invariant: Never exports or overwrites `settings.machine.json`, `library.lock`, `library.sqlite`, or `session.recovery.json`; rejects zip-slip paths.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use presenting_core::js_text::js_trim;
use presenting_core::lock::parse_iso_millis;
use presenting_core::media::{MediaLibraryFile, MediaRecord};
use presenting_core::portable_paths::{
  normalize_media_lookup_key, normalize_portable_media_rel, remap_media_ref_to_portable,
  to_portable_media_ref,
};
use presenting_core::transfer::{
  CURRENT_TRANSFER_MANIFEST_VERSION, ExportLibraryTransferOptions, ExportServiceBundleOptions,
  ImportTransferOptions, TRANSFER_MANIFEST_FILE, TransferArchiveKind, TransferConflictPolicy,
  TransferConflictSummary, TransferCounts, TransferExportResult, TransferImportResult,
  TransferInspectResult, TransferManifest,
};
use presenting_core::{AppError, AppErrorCode, AppResult};
use presenting_infra::archive::{
  ZipEntry, create_zip_buffer, extract_zip_entries, sanitize_zip_entry_name,
};
use presenting_infra::error::from_io;
use presenting_infra::json::{SELF_WRITE_TTL, mark_self_write, write_json_atomic};
use presenting_infra::logging::format_iso_timestamp;
use presenting_infra::paths::DataPaths;
use serde_json::Value;

use crate::backup::BackupClock;
use crate::bible::assert_safe_translation_id;
use crate::media::{
  load_media_file, media_url_to_path, path_to_media_url, resolve_effective_media_folder,
  resolve_stored_media_path,
};
use crate::playlists::read_playlist;
use crate::presentations::read_presentation;
use crate::search::rebuild_search_index;
use crate::storage::read_song;

const CANONICAL_SUBDIRS: [&str; 6] = [
  "songs",
  "presentations",
  "playlists",
  "templates",
  "stagelayouts",
  "confidencelayouts",
];

const CANONICAL_ROOT_FILES: [&str; 5] = [
  "settings.library.json",
  "sectiontypes.json",
  "shortcuts.json",
  "media.json",
  "messages.json",
];

const BUNDLED_BIBLE_FILES: [&str; 2] = ["kjv.sqlite", "web.sqlite"];

const BLOCKED_FILES: [&str; 4] = [
  "settings.machine.json",
  "library.lock",
  "library.sqlite",
  "session.recovery.json",
];

fn current_platform() -> &'static str {
  match std::env::consts::OS {
    "windows" => "win32",
    "macos" => "darwin",
    other => other,
  }
}

fn absolute_or_self(path: &Path) -> PathBuf {
  std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf())
}

fn write_bytes_atomic(dest_path: &Path, bytes: &[u8], suffix: u32) -> AppResult<()> {
  if let Some(parent) = dest_path.parent() {
    fs::create_dir_all(parent)
      .map_err(|err| from_io(&err, "Failed to create destination folder."))?;
  }
  mark_self_write(dest_path, Duration::from_secs(4));
  let stamp = SystemTime::now()
    .duration_since(UNIX_EPOCH)
    .map(|d| d.as_millis())
    .unwrap_or(0);
  let mut temp_name = dest_path.as_os_str().to_owned();
  temp_name.push(format!(".tmp.{}.{}.{}", std::process::id(), stamp, suffix));
  let temp_path = PathBuf::from(temp_name);
  if let Err(err) = fs::write(&temp_path, bytes).and_then(|()| fs::rename(&temp_path, dest_path)) {
    let _ = fs::remove_file(&temp_path);
    return Err(from_io(&err, "Failed to write transfer file."));
  }
  Ok(())
}

fn resolve_destination_path(raw: &str) -> AppResult<PathBuf> {
  let trimmed = js_trim(raw);
  if trimmed.is_empty() {
    return Err(AppError::new(
      AppErrorCode::InvalidInput,
      "Destination archive path cannot be empty.",
    ));
  }
  std::path::absolute(trimmed)
    .map_err(|err| from_io(&err, "Failed to resolve transfer destination path."))
}

/// Collects in-folder and outside-folder media files into collision-free `media/<rel>` archive entries.
struct MediaCollector {
  queued: BTreeMap<String, Vec<u8>>,
  lower_names: HashSet<String>,
  source_to_rel: HashMap<String, String>,
  external_media_map: BTreeMap<String, String>,
  missing_media_count: u32,
}

impl MediaCollector {
  fn new() -> Self {
    Self {
      queued: BTreeMap::new(),
      lower_names: HashSet::new(),
      source_to_rel: HashMap::new(),
      external_media_map: BTreeMap::new(),
      missing_media_count: 0,
    }
  }

  /// Queue every existing file under `paths.media_dir` under its original `media/<rel>` path.
  fn collect_library_media_dir(&mut self, paths: &DataPaths) -> AppResult<()> {
    let lib_str = absolute_or_self(&paths.library_dir)
      .to_string_lossy()
      .into_owned();
    self.walk_media_dir(&paths.media_dir, "media", &lib_str)
  }

  fn walk_media_dir(&mut self, dir: &Path, prefix: &str, lib_str: &str) -> AppResult<()> {
    if !dir.exists() {
      return Ok(());
    }
    let dirents = fs::read_dir(dir)
      .map_err(|err| from_io(&err, format!("Failed to read {}.", dir.display())))?;
    for entry in dirents {
      let entry = entry.map_err(|err| from_io(&err, "Failed to read media directory entry."))?;
      let name = entry.file_name().to_string_lossy().into_owned();
      if name.contains(".tmp.") {
        continue;
      }
      let abs = absolute_or_self(&entry.path());
      let rel = format!("{prefix}/{name}");
      let ty = entry
        .file_type()
        .map_err(|err| from_io(&err, "Failed to inspect media directory entry."))?;
      if ty.is_dir() {
        self.walk_media_dir(&abs, &rel, lib_str)?;
      } else if ty.is_file() {
        let safe_rel = sanitize_zip_entry_name(&rel)?;
        let data =
          fs::read(&abs).map_err(|err| from_io(&err, format!("Failed to read {safe_rel}.")))?;
        self.insert_queued(&abs, safe_rel, data, lib_str);
      }
    }
    Ok(())
  }

  fn insert_queued(&mut self, abs: &Path, rel: String, data: Vec<u8>, _lib_str: &str) {
    let lower = rel.to_lowercase();
    if self.lower_names.insert(lower) {
      self.queued.insert(rel.clone(), data);
    }
    if let Some(key) = normalize_media_lookup_key(&abs.to_string_lossy()) {
      self.source_to_rel.insert(key, rel.clone());
    }
    let url = path_to_media_url(abs);
    if let Some(key) = normalize_media_lookup_key(&url) {
      self.source_to_rel.insert(key, rel);
    }
  }

  fn allocate_unique_rel(&self, abs: &Path) -> String {
    let stem = abs
      .file_stem()
      .map(|s| s.to_string_lossy().into_owned())
      .filter(|s| !s.is_empty())
      .unwrap_or_else(|| "media".to_string());
    let ext = abs
      .extension()
      .map(|e| format!(".{}", e.to_string_lossy()))
      .unwrap_or_default();
    let mut candidate = format!("media/{stem}{ext}");
    let mut suffix: u32 = 1;
    while self.lower_names.contains(&candidate.to_lowercase()) {
      candidate = format!("media/{stem}-{suffix}{ext}");
      suffix += 1;
    }
    candidate
  }

  /// Resolve `raw_ref` to a local file, bundle it under `media/<rel>`, and return `"media/<rel>"`.
  fn bundle_ref(&mut self, paths: &DataPaths, raw_ref: &str) -> AppResult<Option<String>> {
    let trimmed = js_trim(raw_ref);
    if trimmed.is_empty() {
      return Ok(None);
    }
    if let Some(rel) = normalize_portable_media_rel(trimmed) {
      if self.lower_names.contains(&rel.to_lowercase()) {
        return Ok(Some(
          self
            .queued
            .keys()
            .find(|k| k.eq_ignore_ascii_case(&rel))
            .cloned()
            .unwrap_or(rel),
        ));
      }
      let abs = absolute_or_self(&paths.library_dir.join(&rel));
      if !abs.is_file() {
        self.missing_media_count = self.missing_media_count.saturating_add(1);
        return Ok(None);
      }
      let data = fs::read(&abs)
        .map_err(|err| from_io(&err, format!("Failed to read {}.", abs.display())))?;
      let lib_str = absolute_or_self(&paths.library_dir)
        .to_string_lossy()
        .into_owned();
      self.insert_queued(&abs, rel.clone(), data, &lib_str);
      return Ok(Some(rel));
    }

    if let Some(key) = normalize_media_lookup_key(trimmed)
      && let Some(existing) = self.source_to_rel.get(&key).cloned()
    {
      self
        .external_media_map
        .entry(trimmed.to_string())
        .or_insert_with(|| existing.clone());
      return Ok(Some(existing));
    }

    let abs = if let Some(from_url) = media_url_to_path(trimmed) {
      absolute_or_self(&from_url)
    } else {
      resolve_stored_media_path(paths, trimmed)
    };
    if !abs.is_file() {
      self.missing_media_count = self.missing_media_count.saturating_add(1);
      return Ok(None);
    }

    let lib_str = absolute_or_self(&paths.library_dir)
      .to_string_lossy()
      .into_owned();
    let portable_check = to_portable_media_ref(&abs.to_string_lossy(), &lib_str);
    let rel = if let Some(in_lib_rel) = normalize_portable_media_rel(&portable_check) {
      in_lib_rel
    } else {
      let allocated = self.allocate_unique_rel(&abs);
      self
        .external_media_map
        .insert(trimmed.to_string(), allocated.clone());
      self
        .external_media_map
        .insert(abs.to_string_lossy().into_owned(), allocated.clone());
      self
        .external_media_map
        .insert(path_to_media_url(&abs), allocated.clone());
      allocated
    };

    if !self.lower_names.contains(&rel.to_lowercase()) {
      let data = fs::read(&abs)
        .map_err(|err| from_io(&err, format!("Failed to read {}.", abs.display())))?;
      self.insert_queued(&abs, rel.clone(), data, &lib_str);
    } else if let Some(key) = normalize_media_lookup_key(&abs.to_string_lossy()) {
      self.source_to_rel.insert(key, rel.clone());
    }
    Ok(Some(rel))
  }
}

/// Rewrite all known media reference fields inside a canonical library JSON document.
///
/// Returns how many reference fields were rewritten.
fn rewrite_json_media_refs(
  entry_name: &str,
  value: &mut Value,
  mut map_ref: impl FnMut(&str) -> Option<String>,
) -> u32 {
  let mut changed = 0_u32;
  let lower = entry_name.to_lowercase();

  let mut rewrite_str = |slot: &mut Value| {
    if let Some(raw) = slot.as_str()
      && let Some(next) = map_ref(raw)
      && next != raw
    {
      *slot = Value::String(next);
      changed = changed.saturating_add(1);
    }
  };

  if lower == "media.json" {
    if let Some(items) = value.get_mut("items").and_then(Value::as_array_mut) {
      for item in items {
        if let Some(path_slot) = item.get_mut("filePath") {
          rewrite_str(path_slot);
        }
      }
    }
  } else if lower == "settings.library.json" {
    if let Some(obj) = value.as_object_mut() {
      obj.insert("mediaFolder".to_string(), Value::Null);
      if let Some(logo) = obj.get_mut("logoMedia") {
        rewrite_str(logo);
      }
      if let Some(empty_bg) = obj
        .get_mut("emptyBackground")
        .and_then(Value::as_object_mut)
        && let Some(media) = empty_bg.get_mut("media").and_then(Value::as_object_mut)
        && let Some(src) = media.get_mut("src")
      {
        rewrite_str(src);
      }
    }
  } else if lower.starts_with("songs/") && lower.ends_with("/song.json") {
    if let Some(obj) = value.as_object_mut() {
      if let Some(bg) = obj.get_mut("lastBackground").and_then(Value::as_object_mut)
        && let Some(src) = bg.get_mut("src")
      {
        rewrite_str(src);
      }
      if let Some(map) = obj
        .get_mut("slideBackgrounds")
        .and_then(Value::as_object_mut)
      {
        for spec in map.values_mut() {
          if let Some(src) = spec.get_mut("src") {
            rewrite_str(src);
          }
        }
      }
    }
  } else if lower.starts_with("presentations/") && lower.ends_with("/presentation.json") {
    if let Some(sections) = value.get_mut("sections").and_then(Value::as_array_mut) {
      for section in sections {
        if let Some(slides) = section.get_mut("slides").and_then(Value::as_array_mut) {
          for slide in slides {
            if let Some(bg) = slide.get_mut("background").and_then(Value::as_object_mut)
              && let Some(src) = bg.get_mut("src")
            {
              rewrite_str(src);
            }
            if let Some(elements) = slide.get_mut("elements").and_then(Value::as_array_mut) {
              for element in elements {
                if let Some(src) = element.get_mut("src") {
                  rewrite_str(src);
                }
              }
            }
          }
        }
      }
    }
  } else if lower.starts_with("templates/") && lower.ends_with(".json") {
    if let Some(elements) = value.get_mut("elements").and_then(Value::as_array_mut) {
      for element in elements {
        if let Some(src) = element.get_mut("src") {
          rewrite_str(src);
        }
      }
    }
  } else if lower.starts_with("playlists/")
    && lower.ends_with(".json")
    && let Some(items) = value.get_mut("items").and_then(Value::as_array_mut)
  {
    for item in items {
      if let Some(src) = item.get_mut("mediaSrc") {
        rewrite_str(src);
      }
    }
  }
  changed
}

fn collect_subdir_files(
  root: &Path,
  archive_prefix: &str,
  out: &mut Vec<(String, Vec<u8>)>,
) -> AppResult<()> {
  if !root.exists() {
    return Ok(());
  }
  let dirents = fs::read_dir(root)
    .map_err(|err| from_io(&err, format!("Failed to read {}.", root.display())))?;
  for entry in dirents {
    let entry = entry.map_err(|err| from_io(&err, "Failed to read library entry."))?;
    let name = entry.file_name().to_string_lossy().into_owned();
    if name.contains(".tmp.") {
      continue;
    }
    let abs = entry.path();
    let rel = format!("{archive_prefix}/{name}");
    let ty = entry
      .file_type()
      .map_err(|err| from_io(&err, "Failed to inspect library entry."))?;
    if ty.is_dir() {
      collect_subdir_files(&abs, &rel, out)?;
    } else if ty.is_file() {
      let safe = sanitize_zip_entry_name(&rel)?;
      let data = fs::read(&abs).map_err(|err| from_io(&err, format!("Failed to read {safe}.")))?;
      out.push((safe, data));
    }
  }
  Ok(())
}

fn collect_custom_bibles(paths: &DataPaths) -> AppResult<Vec<(String, Vec<u8>)>> {
  if !paths.bibles_dir.exists() {
    return Ok(Vec::new());
  }
  let dirents = fs::read_dir(&paths.bibles_dir)
    .map_err(|err| from_io(&err, "Failed to read bibles folder."))?;
  let mut out = Vec::new();
  for entry in dirents {
    let entry = entry.map_err(|err| from_io(&err, "Failed to read bibles entry."))?;
    if !entry.file_type().is_ok_and(|t| t.is_file()) {
      continue;
    }
    let name = entry.file_name().to_string_lossy().into_owned();
    let lower = name.to_lowercase();
    if !lower.ends_with(".sqlite") || BUNDLED_BIBLE_FILES.contains(&lower.as_str()) {
      continue;
    }
    let stem = &lower[..lower.len() - ".sqlite".len()];
    if assert_safe_translation_id(stem).is_err() {
      continue;
    }
    let safe_name = format!("bibles/{stem}.sqlite");
    let data = fs::read(entry.path())
      .map_err(|err| from_io(&err, format!("Failed to read custom Bible \"{name}\".")))?;
    out.push((safe_name, data));
  }
  Ok(out)
}

fn count_entries(entries: &[ZipEntry]) -> TransferCounts {
  let mut songs: HashSet<String> = HashSet::new();
  let mut presentations: HashSet<String> = HashSet::new();
  let mut playlists: HashSet<String> = HashSet::new();
  let mut templates: HashSet<String> = HashSet::new();
  let mut stage_layouts: HashSet<String> = HashSet::new();
  let mut confidence_layouts: HashSet<String> = HashSet::new();
  let mut media_files = 0_u32;
  let mut custom_bibles = 0_u32;

  for entry in entries {
    let lower = entry.name.to_lowercase();
    let parts: Vec<&str> = lower.split('/').collect();
    match parts.as_slice() {
      ["songs", slug, ..] => {
        songs.insert((*slug).to_string());
      }
      ["presentations", slug, ..] => {
        presentations.insert((*slug).to_string());
      }
      ["playlists", file] if file.ends_with(".json") => {
        playlists.insert((*file).to_string());
      }
      ["templates", file] if file.ends_with(".json") => {
        templates.insert((*file).to_string());
      }
      ["stagelayouts", file] if file.ends_with(".json") => {
        stage_layouts.insert((*file).to_string());
      }
      ["confidencelayouts", file] if file.ends_with(".json") => {
        confidence_layouts.insert((*file).to_string());
      }
      ["media", ..] => {
        media_files = media_files.saturating_add(1);
      }
      ["bibles", file] if file.ends_with(".sqlite") => {
        custom_bibles = custom_bibles.saturating_add(1);
      }
      _ => {}
    }
  }

  TransferCounts {
    songs: u32::try_from(songs.len()).unwrap_or(u32::MAX),
    presentations: u32::try_from(presentations.len()).unwrap_or(u32::MAX),
    playlists: u32::try_from(playlists.len()).unwrap_or(u32::MAX),
    templates: u32::try_from(templates.len()).unwrap_or(u32::MAX),
    stage_layouts: u32::try_from(stage_layouts.len()).unwrap_or(u32::MAX),
    confidence_layouts: u32::try_from(confidence_layouts.len()).unwrap_or(u32::MAX),
    media_files,
    custom_bibles,
  }
}

/// Rewrite one JSON entry buffer so all referenced media files are bundled and point to `media/<rel>`.
fn bundle_and_rewrite_json_entry(
  paths: &DataPaths,
  entry_name: &str,
  raw_bytes: Vec<u8>,
  collector: &mut MediaCollector,
) -> AppResult<Vec<u8>> {
  let Ok(mut value) = serde_json::from_slice::<Value>(&raw_bytes) else {
    return Ok(raw_bytes);
  };
  let mut first_err: Option<AppError> = None;
  rewrite_json_media_refs(entry_name, &mut value, |raw_ref| {
    if first_err.is_some() {
      return None;
    }
    match collector.bundle_ref(paths, raw_ref) {
      Ok(mapped) => mapped,
      Err(err) => {
        first_err = Some(err);
        None
      }
    }
  });
  if let Some(err) = first_err {
    return Err(err);
  }
  serde_json::to_vec_pretty(&value).map_err(|err| {
    AppError::new(AppErrorCode::Internal, "Failed to serialize transfer JSON.")
      .with_detail(err.to_string())
  })
}

/// Export a complete portable library transfer `.zip` (bundling outside-folder media and optional custom Bibles).
///
/// # Errors
/// Returns `InvalidInput` for blank destinations or `IoError`/`CorruptData` on read/write failures.
pub fn export_library_transfer(
  paths: &DataPaths,
  _media_folder_setting: Option<&str>,
  options: &ExportLibraryTransferOptions,
  clock: BackupClock,
) -> AppResult<TransferExportResult> {
  let dest_path = resolve_destination_path(&options.destination_path)?;
  let mut collector = MediaCollector::new();
  collector.collect_library_media_dir(paths)?;

  let mut raw_files: Vec<(String, Vec<u8>)> = Vec::new();
  for file_name in CANONICAL_ROOT_FILES {
    let abs = paths.library_dir.join(file_name);
    if abs.is_file() {
      let data =
        fs::read(&abs).map_err(|err| from_io(&err, format!("Failed to read {file_name}.")))?;
      raw_files.push((file_name.to_string(), data));
    }
  }
  for subdir in CANONICAL_SUBDIRS {
    collect_subdir_files(&paths.library_dir.join(subdir), subdir, &mut raw_files)?;
  }
  if options.include_custom_bibles {
    raw_files.extend(collect_custom_bibles(paths)?);
  }

  let mut entries: Vec<ZipEntry> = Vec::new();
  for (name, data) in raw_files {
    let final_data = if name.to_lowercase().ends_with(".json") {
      bundle_and_rewrite_json_entry(paths, &name, data, &mut collector)?
    } else {
      data
    };
    entries.push(ZipEntry {
      name,
      data: final_data,
    });
  }
  for (name, data) in collector.queued {
    entries.push(ZipEntry { name, data });
  }

  let counts = count_entries(&entries);
  let manifest = TransferManifest {
    schema_version: CURRENT_TRANSFER_MANIFEST_VERSION,
    kind: TransferArchiveKind::FullLibrary,
    exported_at: format_iso_timestamp(clock.now_ms),
    app_version: env!("CARGO_PKG_VERSION").to_string(),
    source_platform: current_platform().to_string(),
    playlist_id: None,
    playlist_name: None,
    include_custom_bibles: options.include_custom_bibles,
    counts: counts.clone(),
    external_media_map: collector.external_media_map,
    media_records: Vec::new(),
  };
  let manifest_bytes = serde_json::to_vec_pretty(&manifest).map_err(|err| {
    AppError::new(
      AppErrorCode::Internal,
      "Failed to serialize transfer manifest.",
    )
    .with_detail(err.to_string())
  })?;
  entries.push(ZipEntry {
    name: TRANSFER_MANIFEST_FILE.to_string(),
    data: manifest_bytes,
  });
  entries.sort_by_key(|entry| entry.name.to_lowercase());

  let zip_buf = create_zip_buffer(&entries, clock.local)?;
  write_bytes_atomic(&dest_path, &zip_buf, 0)?;

  let file_name = dest_path
    .file_name()
    .map(|n| n.to_string_lossy().into_owned())
    .unwrap_or_default();
  Ok(TransferExportResult {
    kind: TransferArchiveKind::FullLibrary,
    file_name,
    file_path: dest_path.to_string_lossy().into_owned(),
    size_bytes: u64::try_from(zip_buf.len()).unwrap_or(u64::MAX),
    entry_count: u32::try_from(entries.len()).unwrap_or(u32::MAX),
    counts,
    missing_media_count: collector.missing_media_count,
  })
}

/// Export a single Service Plan and only its referenced songs, presentations, templates, stage layouts, and media.
///
/// # Errors
/// Returns `InvalidInput`/`NotFound` when the playlist is invalid or missing, or `IoError` on read/write failures.
pub fn export_service_bundle(
  paths: &DataPaths,
  media_folder_setting: Option<&str>,
  options: &ExportServiceBundleOptions,
  clock: BackupClock,
) -> AppResult<TransferExportResult> {
  let dest_path = resolve_destination_path(&options.destination_path)?;
  let playlist = read_playlist(paths, &options.playlist_id)?;
  let _media_folder = resolve_effective_media_folder(paths, media_folder_setting);
  let media_library = load_media_file(paths).unwrap_or(MediaLibraryFile {
    schema_version: 1,
    collections: Vec::new(),
    items: Vec::new(),
  });

  let mut collector = MediaCollector::new();
  let mut raw_files: Vec<(String, Vec<u8>)> = Vec::new();
  let mut song_slugs: HashSet<String> = HashSet::new();
  let mut pres_slugs: HashSet<String> = HashSet::new();
  let mut template_ids: HashSet<String> = HashSet::new();
  let mut referenced_media_ids: HashSet<String> = HashSet::new();
  let mut referenced_media_rels: HashSet<String> = HashSet::new();

  // 1. Add playlist JSON itself and inspect its direct item references.
  let pl_rel = format!("playlists/{}.json", playlist.id);
  let pl_disk = paths.playlists_dir.join(format!("{}.json", playlist.id));
  let pl_bytes = fs::read(&pl_disk).map_err(|err| {
    from_io(
      &err,
      format!("Failed to read playlist \"{}\".", playlist.id),
    )
  })?;
  raw_files.push((pl_rel, pl_bytes));

  for item in &playlist.items {
    if let Some(slug) = item.song_slug.as_deref() {
      song_slugs.insert(slug.to_string());
    }
    if let Some(slug) = item.presentation_slug.as_deref() {
      pres_slugs.insert(slug.to_string());
    }
    if let Some(media_id) = item.media_id.as_deref() {
      referenced_media_ids.insert(media_id.to_string());
    }
    if let Some(media_src) = item.media_src.as_deref()
      && let Some(rel) = collector.bundle_ref(paths, media_src)?
    {
      referenced_media_rels.insert(rel);
    }
  }

  // 2. Collect referenced songs + their templates.
  for slug in &song_slugs {
    if let Ok(song) = read_song(paths, slug) {
      if let Some(tpl_id) = song.default_template.as_deref() {
        template_ids.insert(tpl_id.to_string());
      }
      let dir = paths.songs_dir.join(&song.slug);
      for file in ["lyrics.txt", "song.json"] {
        let abs = dir.join(file);
        if abs.is_file() {
          let data = fs::read(&abs)
            .map_err(|err| from_io(&err, format!("Failed to read song file {file}.")))?;
          raw_files.push((format!("songs/{}/{file}", song.slug), data));
        }
      }
    }
  }

  // 3. Collect referenced presentations + their templates.
  for slug in &pres_slugs {
    if let Ok(pres) = read_presentation(paths, slug) {
      if let Some(tpl_id) = pres.default_template.as_deref() {
        template_ids.insert(tpl_id.to_string());
      }
      let abs = paths
        .presentations_dir
        .join(&pres.slug)
        .join("presentation.json");
      if abs.is_file() {
        let data =
          fs::read(&abs).map_err(|err| from_io(&err, "Failed to read presentation.json."))?;
        raw_files.push((
          format!("presentations/{}/presentation.json", pres.slug),
          data,
        ));
      }
    }
  }

  // 4. Collect referenced templates.
  for tpl_id in &template_ids {
    let abs = paths.templates_dir.join(format!("{tpl_id}.json"));
    if abs.is_file() {
      let data = fs::read(&abs)
        .map_err(|err| from_io(&err, format!("Failed to read template {tpl_id}.")))?;
      raw_files.push((format!("templates/{tpl_id}.json"), data));
    }
  }

  // 5. Collect stage layouts (small JSON files needed for presenter display).
  collect_subdir_files(&paths.stage_layouts_dir, "stagelayouts", &mut raw_files)?;

  // 6. Bundle media referenced directly by media_id in the playlist.
  let mut bundled_records: Vec<MediaRecord> = Vec::new();
  let mut seen_record_ids: HashSet<String> = HashSet::new();
  for record in &media_library.items {
    if referenced_media_ids.contains(&record.id)
      && let Some(rel) = collector.bundle_ref(paths, &record.file_path)?
    {
      referenced_media_rels.insert(rel.clone());
      let mut copy = record.clone();
      copy.file_path = rel;
      seen_record_ids.insert(copy.id.clone());
      bundled_records.push(copy);
    }
  }

  // 7. Rewrite all collected JSON files (also discovers & bundles song/presentation/template media).
  let mut entries: Vec<ZipEntry> = Vec::new();
  for (name, data) in raw_files {
    let final_data = if name.to_lowercase().ends_with(".json") {
      bundle_and_rewrite_json_entry(paths, &name, data, &mut collector)?
    } else {
      data
    };
    entries.push(ZipEntry {
      name,
      data: final_data,
    });
  }

  // 8. Also include `media.json` records for any media discovered via songs/presentations/templates.
  for rel in collector.queued.keys() {
    referenced_media_rels.insert(rel.clone());
  }
  for record in &media_library.items {
    if seen_record_ids.contains(&record.id) {
      continue;
    }
    let abs = resolve_stored_media_path(paths, &record.file_path);
    let key = normalize_media_lookup_key(&abs.to_string_lossy());
    let matched_rel = key
      .as_deref()
      .and_then(|k| collector.source_to_rel.get(k))
      .cloned()
      .or_else(|| {
        normalize_portable_media_rel(&record.file_path)
          .filter(|rel| referenced_media_rels.contains(rel))
      });
    if let Some(rel) = matched_rel {
      let mut copy = record.clone();
      copy.file_path = rel;
      seen_record_ids.insert(copy.id.clone());
      bundled_records.push(copy);
    }
  }

  for (name, data) in collector.queued {
    entries.push(ZipEntry { name, data });
  }

  let counts = count_entries(&entries);
  let manifest = TransferManifest {
    schema_version: CURRENT_TRANSFER_MANIFEST_VERSION,
    kind: TransferArchiveKind::ServiceBundle,
    exported_at: format_iso_timestamp(clock.now_ms),
    app_version: env!("CARGO_PKG_VERSION").to_string(),
    source_platform: current_platform().to_string(),
    playlist_id: Some(playlist.id),
    playlist_name: Some(playlist.name),
    include_custom_bibles: false,
    counts: counts.clone(),
    external_media_map: collector.external_media_map,
    media_records: bundled_records,
  };
  let manifest_bytes = serde_json::to_vec_pretty(&manifest).map_err(|err| {
    AppError::new(
      AppErrorCode::Internal,
      "Failed to serialize service bundle manifest.",
    )
    .with_detail(err.to_string())
  })?;
  entries.push(ZipEntry {
    name: TRANSFER_MANIFEST_FILE.to_string(),
    data: manifest_bytes,
  });
  entries.sort_by_key(|entry| entry.name.to_lowercase());

  let zip_buf = create_zip_buffer(&entries, clock.local)?;
  write_bytes_atomic(&dest_path, &zip_buf, 0)?;

  let file_name = dest_path
    .file_name()
    .map(|n| n.to_string_lossy().into_owned())
    .unwrap_or_default();
  Ok(TransferExportResult {
    kind: TransferArchiveKind::ServiceBundle,
    file_name,
    file_path: dest_path.to_string_lossy().into_owned(),
    size_bytes: u64::try_from(zip_buf.len()).unwrap_or(u64::MAX),
    entry_count: u32::try_from(entries.len()).unwrap_or(u32::MAX),
    counts,
    missing_media_count: collector.missing_media_count,
  })
}

fn is_allowed_transfer_entry(entry_name: &str) -> bool {
  let lower = entry_name.to_lowercase();
  if lower == TRANSFER_MANIFEST_FILE || BLOCKED_FILES.contains(&lower.as_str()) {
    return false;
  }
  if CANONICAL_ROOT_FILES.contains(&lower.as_str()) {
    return true;
  }
  if let Some(bible_file) = lower.strip_prefix("bibles/") {
    if bible_file.contains('/')
      || !bible_file.ends_with(".sqlite")
      || BUNDLED_BIBLE_FILES.contains(&bible_file)
    {
      return false;
    }
    let stem = &bible_file[..bible_file.len() - ".sqlite".len()];
    return assert_safe_translation_id(stem).is_ok();
  }
  let top = lower.split('/').next().unwrap_or("");
  CANONICAL_SUBDIRS.contains(&top) || top == "media"
}

fn load_and_parse_archive(
  zip_path: &Path,
) -> AppResult<(PathBuf, u64, TransferManifest, Vec<ZipEntry>)> {
  let resolved = std::path::absolute(zip_path)
    .map_err(|err| from_io(&err, "Failed to resolve transfer archive path."))?;
  let zip_buf = fs::read(&resolved).map_err(|err| {
    AppError::new(
      AppErrorCode::NotFound,
      format!("Transfer archive not found: \"{}\"", resolved.display()),
    )
    .with_detail(err.to_string())
  })?;
  let size_bytes = u64::try_from(zip_buf.len()).unwrap_or(u64::MAX);
  let entries = extract_zip_entries(&zip_buf)?;
  let manifest_entry = entries
    .iter()
    .find(|entry| entry.name.eq_ignore_ascii_case(TRANSFER_MANIFEST_FILE))
    .ok_or_else(|| {
      AppError::new(
        AppErrorCode::CorruptData,
        "Selected ZIP archive is missing transfer-manifest.json.",
      )
    })?;
  let manifest: TransferManifest = serde_json::from_slice(&manifest_entry.data).map_err(|err| {
    AppError::new(
      AppErrorCode::CorruptData,
      "Transfer archive has an invalid transfer-manifest.json.",
    )
    .with_detail(err.to_string())
  })?;
  if manifest.schema_version > CURRENT_TRANSFER_MANIFEST_VERSION {
    return Err(AppError::new(
      AppErrorCode::SchemaTooNew,
      format!(
        "Transfer archive schema v{} is newer than supported v{}.",
        manifest.schema_version, CURRENT_TRANSFER_MANIFEST_VERSION
      ),
    ));
  }
  let allowed: Vec<ZipEntry> = entries
    .into_iter()
    .filter(|entry| is_allowed_transfer_entry(&entry.name))
    .collect();
  if allowed.is_empty() {
    return Err(AppError::new(
      AppErrorCode::CorruptData,
      "Transfer archive does not contain any recognizable presenting-app files.",
    ));
  }
  Ok((resolved, size_bytes, manifest, allowed))
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum ItemUnit {
  Song(String),
  Presentation(String),
  Playlist(String),
  Template(String),
  StageLayout(String),
  ConfidenceLayout(String),
  MediaFile(String),
  CustomBible(String),
  MediaIndex,
  RootFile(String),
}

fn classify_entry(entry_name: &str) -> ItemUnit {
  let lower = entry_name.to_lowercase();
  if lower == "media.json" {
    return ItemUnit::MediaIndex;
  }
  let parts: Vec<&str> = entry_name.split('/').collect();
  match parts.first().map(|s| s.to_lowercase()).as_deref() {
    Some("songs") if parts.len() >= 2 => ItemUnit::Song(parts[1].to_string()),
    Some("presentations") if parts.len() >= 2 => ItemUnit::Presentation(parts[1].to_string()),
    Some("playlists") if parts.len() >= 2 => ItemUnit::Playlist(parts[1].to_string()),
    Some("templates") if parts.len() >= 2 => ItemUnit::Template(parts[1].to_string()),
    Some("stagelayouts") if parts.len() >= 2 => ItemUnit::StageLayout(parts[1].to_string()),
    Some("confidencelayouts") if parts.len() >= 2 => {
      ItemUnit::ConfidenceLayout(parts[1].to_string())
    }
    Some("media") if parts.len() >= 2 => ItemUnit::MediaFile(entry_name.to_string()),
    Some("bibles") if parts.len() >= 2 => ItemUnit::CustomBible(parts[1].to_string()),
    _ => ItemUnit::RootFile(entry_name.to_string()),
  }
}

fn unit_exists_in_target(paths: &DataPaths, unit: &ItemUnit) -> bool {
  match unit {
    ItemUnit::Song(slug) => paths.songs_dir.join(slug).exists(),
    ItemUnit::Presentation(slug) => paths.presentations_dir.join(slug).exists(),
    ItemUnit::Playlist(file) => paths.playlists_dir.join(file).is_file(),
    ItemUnit::Template(file) => paths.templates_dir.join(file).is_file(),
    ItemUnit::StageLayout(file) => paths.stage_layouts_dir.join(file).is_file(),
    ItemUnit::ConfidenceLayout(file) => paths.confidence_layouts_dir.join(file).is_file(),
    ItemUnit::MediaFile(rel) => paths.library_dir.join(rel).is_file(),
    ItemUnit::CustomBible(file) => paths.bibles_dir.join(file).is_file(),
    ItemUnit::MediaIndex => paths.media_file.is_file(),
    ItemUnit::RootFile(file) => paths.library_dir.join(file).is_file(),
  }
}

fn compute_conflicts(paths: &DataPaths, entries: &[ZipEntry]) -> TransferConflictSummary {
  let mut units: Vec<ItemUnit> = entries.iter().map(|e| classify_entry(&e.name)).collect();
  units.sort();
  units.dedup();

  let mut summary = TransferConflictSummary::default();
  for unit in units {
    if !unit_exists_in_target(paths, &unit) {
      continue;
    }
    match unit {
      ItemUnit::Song(_) => summary.songs = summary.songs.saturating_add(1),
      ItemUnit::Presentation(_) => summary.presentations = summary.presentations.saturating_add(1),
      ItemUnit::Playlist(_) => summary.playlists = summary.playlists.saturating_add(1),
      ItemUnit::Template(_) => summary.templates = summary.templates.saturating_add(1),
      ItemUnit::StageLayout(_) => summary.stage_layouts = summary.stage_layouts.saturating_add(1),
      ItemUnit::ConfidenceLayout(_) => {
        summary.confidence_layouts = summary.confidence_layouts.saturating_add(1);
      }
      ItemUnit::MediaFile(_) => summary.media_files = summary.media_files.saturating_add(1),
      ItemUnit::CustomBible(_) => summary.custom_bibles = summary.custom_bibles.saturating_add(1),
      ItemUnit::MediaIndex | ItemUnit::RootFile(_) => {}
    }
  }
  summary.total = summary.songs
    + summary.presentations
    + summary.playlists
    + summary.templates
    + summary.stage_layouts
    + summary.confidence_layouts
    + summary.media_files
    + summary.custom_bibles;
  summary
}

/// Inspect a transfer or service bundle `.zip` without modifying the target library.
///
/// # Errors
/// Returns `NotFound`, `CorruptData`, `SchemaTooNew`, or `InvalidInput` (e.g. zip-slip).
pub fn inspect_transfer_archive(
  paths: &DataPaths,
  zip_path: &Path,
) -> AppResult<TransferInspectResult> {
  let (resolved, size_bytes, mut manifest, allowed) = load_and_parse_archive(zip_path)?;
  manifest.counts = count_entries(&allowed);
  let conflicts = compute_conflicts(paths, &allowed);
  let file_name = resolved
    .file_name()
    .map(|n| n.to_string_lossy().into_owned())
    .unwrap_or_default();
  let can_replace_library = manifest.kind == TransferArchiveKind::FullLibrary;

  Ok(TransferInspectResult {
    source_path: resolved.to_string_lossy().into_owned(),
    file_name,
    size_bytes,
    manifest,
    conflicts,
    can_replace_library,
  })
}

fn file_mtime_ms(path: &Path) -> Option<i64> {
  fs::metadata(path)
    .ok()?
    .modified()
    .ok()?
    .duration_since(UNIX_EPOCH)
    .ok()
    .and_then(|d| i64::try_from(d.as_millis()).ok())
}

fn json_iso_ms(bytes: &[u8], key: &str) -> Option<i64> {
  let val: Value = serde_json::from_slice(bytes).ok()?;
  let text = val.get(key)?.as_str()?;
  parse_iso_millis(text)
}

fn disk_json_iso_ms(path: &Path, key: &str) -> Option<i64> {
  let bytes = fs::read(path).ok()?;
  json_iso_ms(&bytes, key)
}

/// Return true when the archive unit is strictly newer than the existing target unit.
fn archive_unit_is_newer(
  paths: &DataPaths,
  unit: &ItemUnit,
  entries: &[&ZipEntry],
  manifest_exported_ms: i64,
) -> bool {
  match unit {
    ItemUnit::Presentation(slug) => {
      let target = paths.presentations_dir.join(slug).join("presentation.json");
      let archive_ms = entries
        .iter()
        .find(|e| e.name.to_lowercase().ends_with("/presentation.json"))
        .and_then(|e| json_iso_ms(&e.data, "updatedAt"))
        .unwrap_or(manifest_exported_ms);
      let target_ms = disk_json_iso_ms(&target, "updatedAt")
        .or_else(|| file_mtime_ms(&target))
        .unwrap_or(0);
      archive_ms > target_ms
    }
    ItemUnit::Playlist(file) => {
      let target = paths.playlists_dir.join(file);
      let archive_ms = entries
        .first()
        .and_then(|e| json_iso_ms(&e.data, "updatedAt"))
        .unwrap_or(manifest_exported_ms);
      let target_ms = disk_json_iso_ms(&target, "updatedAt")
        .or_else(|| file_mtime_ms(&target))
        .unwrap_or(0);
      archive_ms > target_ms
    }
    ItemUnit::Song(slug) => {
      let target_dir = paths.songs_dir.join(slug);
      let target_ms = file_mtime_ms(&target_dir.join("song.json"))
        .into_iter()
        .chain(file_mtime_ms(&target_dir.join("lyrics.txt")))
        .max()
        .unwrap_or(0);
      manifest_exported_ms > target_ms
    }
    ItemUnit::Template(file) => {
      manifest_exported_ms > file_mtime_ms(&paths.templates_dir.join(file)).unwrap_or(0)
    }
    ItemUnit::StageLayout(file) => {
      manifest_exported_ms > file_mtime_ms(&paths.stage_layouts_dir.join(file)).unwrap_or(0)
    }
    ItemUnit::ConfidenceLayout(file) => {
      manifest_exported_ms > file_mtime_ms(&paths.confidence_layouts_dir.join(file)).unwrap_or(0)
    }
    ItemUnit::MediaFile(rel) => {
      manifest_exported_ms > file_mtime_ms(&paths.library_dir.join(rel)).unwrap_or(0)
    }
    ItemUnit::CustomBible(file) => {
      manifest_exported_ms > file_mtime_ms(&paths.bibles_dir.join(file)).unwrap_or(0)
    }
    ItemUnit::RootFile(file) => {
      manifest_exported_ms > file_mtime_ms(&paths.library_dir.join(file)).unwrap_or(0)
    }
    ItemUnit::MediaIndex => true,
  }
}

fn clear_target_library_for_replace(paths: &DataPaths) -> AppResult<()> {
  for subdir in CANONICAL_SUBDIRS {
    let dir = paths.library_dir.join(subdir);
    if dir.exists() {
      fs::remove_dir_all(&dir)
        .map_err(|err| from_io(&err, format!("Failed to clear {subdir} folder.")))?;
    }
  }
  if paths.media_dir.exists() {
    fs::remove_dir_all(&paths.media_dir)
      .map_err(|err| from_io(&err, "Failed to clear media folder."))?;
  }
  for file in CANONICAL_ROOT_FILES {
    let abs = paths.library_dir.join(file);
    match fs::remove_file(&abs) {
      Ok(()) => {}
      Err(err) if err.kind() == ErrorKind::NotFound => {}
      Err(err) => return Err(from_io(&err, format!("Failed to clear {file}."))),
    }
  }
  Ok(())
}

/// Merge incoming media records and collections into the target `media.json`.
fn merge_media_records_into_target(
  paths: &DataPaths,
  incoming_collections: &[String],
  incoming_records: &[MediaRecord],
  policy: TransferConflictPolicy,
) -> AppResult<u32> {
  let mut target = load_media_file(paths)?;
  for col in incoming_collections {
    if !js_trim(col).is_empty()
      && !target
        .collections
        .iter()
        .any(|existing| existing.eq_ignore_ascii_case(col))
    {
      target.collections.push(col.clone());
    }
  }
  let mut added_or_updated = 0_u32;
  for incoming in incoming_records {
    for col in &incoming.collections {
      if !js_trim(col).is_empty()
        && !target
          .collections
          .iter()
          .any(|existing| existing.eq_ignore_ascii_case(col))
      {
        target.collections.push(col.clone());
      }
    }
    let existing_pos = target.items.iter().position(|existing| {
      existing.id == incoming.id || existing.file_path.eq_ignore_ascii_case(&incoming.file_path)
    });
    match existing_pos {
      None => {
        target.items.push(incoming.clone());
        added_or_updated = added_or_updated.saturating_add(1);
      }
      Some(idx) => {
        let should_overwrite = match policy {
          TransferConflictPolicy::OverwriteConflicts | TransferConflictPolicy::ReplaceLibrary => {
            true
          }
          TransferConflictPolicy::MergeKeepNewer => {
            let inc_ms = parse_iso_millis(&incoming.added_at).unwrap_or(0);
            let cur_ms = parse_iso_millis(&target.items[idx].added_at).unwrap_or(0);
            inc_ms > cur_ms
          }
        };
        if should_overwrite {
          target.items[idx] = incoming.clone();
          added_or_updated = added_or_updated.saturating_add(1);
        }
      }
    }
  }
  write_json_atomic(&paths.media_file, &target, SELF_WRITE_TTL)?;
  Ok(added_or_updated)
}

/// Import a transfer or service bundle `.zip` into `paths` according to `options.conflict_policy`.
///
/// # Errors
/// Returns `NotFound`, `CorruptData`, `SchemaTooNew`, `InvalidInput`, or `IoError`.
pub fn import_transfer_archive(
  paths: &DataPaths,
  options: &ImportTransferOptions,
) -> AppResult<TransferImportResult> {
  let (resolved, _, manifest, allowed) = load_and_parse_archive(Path::new(&options.zip_path))?;
  if manifest.kind == TransferArchiveKind::ServiceBundle
    && options.conflict_policy == TransferConflictPolicy::ReplaceLibrary
  {
    return Err(AppError::new(
      AppErrorCode::InvalidInput,
      "Replace Library is only available for Full Library Transfer archives.",
    ));
  }

  let known_media_rels: HashSet<String> = allowed
    .iter()
    .filter_map(|e| normalize_portable_media_rel(&e.name))
    .collect();
  let manifest_exported_ms = parse_iso_millis(&manifest.exported_at).unwrap_or(0);

  if options.conflict_policy == TransferConflictPolicy::ReplaceLibrary {
    clear_target_library_for_replace(paths)?;
  }

  // Group archive entries by atomic item unit so songs never mix old/new song.json + lyrics.txt.
  let mut grouped: BTreeMap<ItemUnit, Vec<&ZipEntry>> = BTreeMap::new();
  for entry in &allowed {
    grouped
      .entry(classify_entry(&entry.name))
      .or_default()
      .push(entry);
  }

  let mut imported_files = 0_u32;
  let mut skipped_conflicts = 0_u32;
  let mut overwritten_conflicts = 0_u32;
  let mut remapped_media_refs = 0_u32;
  let mut write_seq = 0_u32;

  for (unit, unit_entries) in grouped {
    if unit == ItemUnit::MediaIndex {
      // Handle `media.json`: remap legacy paths, then write (Replace) or merge (Merge/Overwrite).
      if let Some(entry) = unit_entries.first()
        && let Ok(mut val) = serde_json::from_slice::<Value>(&entry.data)
      {
        remapped_media_refs = remapped_media_refs.saturating_add(rewrite_json_media_refs(
          &entry.name,
          &mut val,
          |raw| remap_media_ref_to_portable(raw, &manifest.external_media_map, &known_media_rels),
        ));
        if options.conflict_policy == TransferConflictPolicy::ReplaceLibrary {
          let bytes = serde_json::to_vec_pretty(&val).map_err(|err| {
            AppError::new(AppErrorCode::CorruptData, "Invalid media.json in archive.")
              .with_detail(err.to_string())
          })?;
          write_seq = write_seq.saturating_add(1);
          write_bytes_atomic(&paths.media_file, &bytes, write_seq)?;
          imported_files = imported_files.saturating_add(1);
        } else if let Ok(incoming) = serde_json::from_value::<MediaLibraryFile>(val) {
          let merged = merge_media_records_into_target(
            paths,
            &incoming.collections,
            &incoming.items,
            options.conflict_policy,
          )?;
          if merged > 0 {
            imported_files = imported_files.saturating_add(1);
          }
        }
      }
      continue;
    }

    let existed = options.conflict_policy != TransferConflictPolicy::ReplaceLibrary
      && unit_exists_in_target(paths, &unit);
    if existed {
      match options.conflict_policy {
        TransferConflictPolicy::MergeKeepNewer => {
          if !archive_unit_is_newer(paths, &unit, &unit_entries, manifest_exported_ms) {
            skipped_conflicts = skipped_conflicts.saturating_add(1);
            continue;
          }
          overwritten_conflicts = overwritten_conflicts.saturating_add(1);
        }
        TransferConflictPolicy::OverwriteConflicts => {
          overwritten_conflicts = overwritten_conflicts.saturating_add(1);
        }
        TransferConflictPolicy::ReplaceLibrary => {}
      }
    }

    for entry in unit_entries {
      let safe_rel = sanitize_zip_entry_name(&entry.name)?;
      let target = paths.library_dir.join(&safe_rel);
      if !target.starts_with(&paths.library_dir) {
        return Err(AppError::new(
          AppErrorCode::InvalidInput,
          format!(
            "Blocked transfer import path outside library: \"{}\"",
            entry.name
          ),
        ));
      }
      let payload = if safe_rel.to_lowercase().ends_with(".json") {
        if let Ok(mut val) = serde_json::from_slice::<Value>(&entry.data) {
          remapped_media_refs = remapped_media_refs.saturating_add(rewrite_json_media_refs(
            &safe_rel,
            &mut val,
            |raw| remap_media_ref_to_portable(raw, &manifest.external_media_map, &known_media_rels),
          ));
          serde_json::to_vec_pretty(&val).map_err(|err| {
            AppError::new(AppErrorCode::Internal, "Failed to serialize imported JSON.")
              .with_detail(err.to_string())
          })?
        } else {
          entry.data.clone()
        }
      } else {
        entry.data.clone()
      };
      write_seq = write_seq.saturating_add(1);
      write_bytes_atomic(&target, &payload, write_seq)?;
      imported_files = imported_files.saturating_add(1);
    }
  }

  // Merge ServiceBundle media records from manifest into target `media.json`.
  if manifest.kind == TransferArchiveKind::ServiceBundle && !manifest.media_records.is_empty() {
    let mut remapped_records = manifest.media_records.clone();
    for record in &mut remapped_records {
      if let Some(mapped) = remap_media_ref_to_portable(
        &record.file_path,
        &manifest.external_media_map,
        &known_media_rels,
      ) && mapped != record.file_path
      {
        record.file_path = mapped;
        remapped_media_refs = remapped_media_refs.saturating_add(1);
      }
    }
    let _ =
      merge_media_records_into_target(paths, &[], &remapped_records, options.conflict_policy)?;
  }

  // Rebuild FTS5 search index so imported songs & presentations are searchable immediately.
  rebuild_search_index(paths)?;

  Ok(TransferImportResult {
    kind: manifest.kind,
    source_path: resolved.to_string_lossy().into_owned(),
    conflict_policy: options.conflict_policy,
    imported_files,
    skipped_conflicts,
    overwritten_conflicts,
    remapped_media_refs,
    imported_playlist_id: manifest.playlist_id,
  })
}
