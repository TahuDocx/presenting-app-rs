//! presenting_services::media -- Media library index (`media.json`) load, folder rules, `media://` URLs and snapshot (React `services/media.ts`).
//! Layer: services  Rank: 2  (imports presenting_core, presenting_infra; never ui, remote-server, or app)
//! Invariant: Files are referenced by path and never moved by these reads; a missing `media.json` is created with the default collections.

use std::fs;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use presenting_core::js_text::js_trim;
use presenting_core::media::{
  ImportMediaResult, MediaItem, MediaKind, MediaLibraryFile, MediaLibrarySnapshot, MediaRecord,
  MediaTranscodeProgress, MediaTranscodeStatus,
};
use presenting_core::migrate::{MigrationStep, migrate_json};
use presenting_core::portable_paths::{normalize_portable_media_rel, to_portable_media_ref};
use presenting_core::{AppError, AppErrorCode, AppResult};
use presenting_infra::error::from_json;
use presenting_infra::json::{SELF_WRITE_TTL, read_json, write_json_atomic};
use presenting_infra::logging::format_iso_timestamp;
use presenting_infra::media_probe::{TranscodeOptions, probe_media_file, transcode_media_to_mp4};
use presenting_infra::paths::DataPaths;
use serde_json::Value;

/// Schema version written to `media.json` (React `CURRENT_MEDIA_SCHEMA_VERSION`).
pub const CURRENT_MEDIA_SCHEMA_VERSION: u32 = 1;

/// Collections used when the library has none (React `DEFAULT_MEDIA_COLLECTIONS`).
pub const DEFAULT_MEDIA_COLLECTIONS: [&str; 3] = ["Backgrounds", "Foregrounds", "Stills"];

/// Migrators indexed by the version they upgrade from (React `MEDIA_FILE_MIGRATORS`).
const MEDIA_FILE_MIGRATORS: [MigrationStep; 1] = [media_step0];

/// Upgrade a version-0 `media.json`: keep arrays, default the missing ones (React migrator 0).
fn media_step0(raw: Value) -> AppResult<Value> {
  let collections = raw
    .get("collections")
    .filter(|value| value.is_array())
    .cloned()
    .unwrap_or_else(|| serde_json::json!(DEFAULT_MEDIA_COLLECTIONS));
  let items = raw
    .get("items")
    .filter(|value| value.is_array())
    .cloned()
    .unwrap_or_else(|| serde_json::json!([]));
  Ok(serde_json::json!({
    "schemaVersion": CURRENT_MEDIA_SCHEMA_VERSION,
    "collections": collections,
    "items": items,
  }))
}

/// The default collection names as owned strings.
fn default_collections() -> Vec<String> {
  DEFAULT_MEDIA_COLLECTIONS
    .iter()
    .map(|name| (*name).to_string())
    .collect()
}

/// `path` made absolute, or unchanged when the OS cannot resolve it.
fn absolute_or_self(path: &Path) -> PathBuf {
  std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf())
}

/// Resolve `.` and `..` lexically, without touching the disk.
fn normalize_lexical(path: &Path) -> PathBuf {
  let mut out = PathBuf::new();
  for component in path.components() {
    match component {
      Component::ParentDir => {
        out.pop();
      }
      Component::CurDir => {}
      other => out.push(other.as_os_str()),
    }
  }
  out
}

/// Whether a URL segment is a Windows drive such as `C:`, kept unencoded.
fn is_drive_segment(segment: &str) -> bool {
  let bytes = segment.as_bytes();
  bytes.len() == 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':'
}

/// Percent-encode a segment like JS `encodeURIComponent`: keep ASCII alphanumerics and `-_.!~*'()`,
/// encode every other UTF-8 byte as uppercase `%XX`.
fn encode_uri_component(segment: &str) -> String {
  let mut out = String::new();
  for &byte in segment.as_bytes() {
    if byte.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&byte) {
      out.push(char::from(byte));
    } else {
      out.push_str(&format!("%{byte:02X}"));
    }
  }
  out
}

/// Resolve the effective media root folder: the trimmed setting when non-empty, else `paths.media_dir`.
#[must_use]
pub fn resolve_effective_media_folder(
  paths: &DataPaths,
  media_folder_setting: Option<&str>,
) -> PathBuf {
  let trimmed = media_folder_setting
    .map(js_trim)
    .filter(|setting| !setting.is_empty());
  match trimmed {
    Some(setting) => absolute_or_self(Path::new(setting)),
    None => absolute_or_self(&paths.media_dir),
  }
}

/// Convert an absolute local file path into a `media://local/...` URL with percent-encoded segments.
#[must_use]
pub fn path_to_media_url(abs_path: &Path) -> String {
  let absolute = absolute_or_self(abs_path);
  let text = absolute.to_string_lossy().replace('\\', "/");
  let trimmed: &str = text.strip_prefix('/').unwrap_or(text.as_str());
  let segments: Vec<String> = trimmed
    .split('/')
    .enumerate()
    .map(|(index, segment)| {
      if index == 0 && is_drive_segment(segment) {
        segment.to_string()
      } else {
        encode_uri_component(segment)
      }
    })
    .collect();
  format!("media://local/{}", segments.join("/"))
}

/// File behind a `media://` address, the way back from `path_to_media_url` (React `resolveMediaRequestPath`).
///
/// `None` for another scheme or host, broken percent codes, a NUL byte or a `..` segment.
#[must_use]
pub fn media_url_to_path(url: &str) -> Option<PathBuf> {
  let rest = url.strip_prefix("media://")?;
  let (host, path) = rest.split_once('/')?;
  if !matches!(host, "" | "local" | "file" | "media") {
    return None;
  }
  let path = path.split(['?', '#']).next().unwrap_or_default();
  let text = decode_uri_component(path)?;
  let is_unsafe = text.contains('\0') || text.split(['/', '\\']).any(|part| part == "..");
  if text.is_empty() || is_unsafe {
    return None;
  }
  let has_drive = cfg!(windows) && is_drive_segment(text.get(..2).unwrap_or_default());
  Some(PathBuf::from(if has_drive {
    text
  } else {
    format!("/{text}")
  }))
}

/// Decode `%XX` codes like JS `decodeURIComponent`; `None` when a code is broken or not UTF-8.
fn decode_uri_component(text: &str) -> Option<String> {
  let mut bytes = Vec::with_capacity(text.len());
  let mut rest = text.as_bytes();
  while let [first, tail @ ..] = rest {
    rest = tail;
    if *first != b'%' {
      bytes.push(*first);
      continue;
    }
    let code = std::str::from_utf8(tail.get(..2)?).ok()?;
    let is_hex = code.bytes().all(|digit| digit.is_ascii_hexdigit());
    bytes.push(u8::from_str_radix(code, 16).ok().filter(|_| is_hex)?);
    rest = &tail[2..];
  }
  String::from_utf8(bytes).ok()
}

/// Resolve a stored `media.json` `filePath` (either portable `media/<rel>` or legacy absolute) to an absolute path.
#[must_use]
pub fn resolve_stored_media_path(paths: &DataPaths, stored: &str) -> PathBuf {
  if let Some(rel) = normalize_portable_media_rel(stored) {
    return absolute_or_self(&paths.library_dir.join(rel));
  }
  absolute_or_self(Path::new(stored))
}

/// Convert an absolute file path to portable `media/<rel>` when it lies inside `<library>/media/`.
#[must_use]
pub fn to_stored_media_path(paths: &DataPaths, abs_path: &Path) -> String {
  let abs = absolute_or_self(abs_path);
  let lib = absolute_or_self(&paths.library_dir);
  to_portable_media_ref(&abs.to_string_lossy(), &lib.to_string_lossy())
}

/// File behind `url` when the stage may show it: inside the library or the media folder, or registered
/// in `media.json`. A song file from somebody else cannot reach other files (React `registerMediaProtocol`).
#[must_use]
pub fn resolve_media_url(
  paths: &DataPaths,
  media_folder_setting: Option<&str>,
  url: &str,
) -> Option<PathBuf> {
  if let Some(rel) = normalize_portable_media_rel(url) {
    let candidate = absolute_or_self(&paths.library_dir.join(rel));
    if is_path_inside_dir(&candidate, &paths.library_dir) {
      return Some(candidate);
    }
    return None;
  }
  let path = media_url_to_path(url)?;
  let media_folder = resolve_effective_media_folder(paths, media_folder_setting);
  let is_in_library = [&paths.library_dir, &media_folder]
    .into_iter()
    .any(|folder| is_path_inside_dir(&path, folder));
  let is_registered = || {
    let mut known = get_registered_media_file_paths(paths).into_iter();
    known.any(|file| is_path_inside_dir(&path, &file))
  };
  (is_in_library || is_registered()).then_some(path)
}

/// Whether `candidate_path` is `folder_path` or lies inside it (lexical, case-insensitive on Windows).
#[must_use]
pub fn is_path_inside_dir(candidate_path: &Path, folder_path: &Path) -> bool {
  let candidate = normalize_lexical(&absolute_or_self(candidate_path));
  let folder = normalize_lexical(&absolute_or_self(folder_path));
  if cfg!(windows) {
    let candidate = PathBuf::from(candidate.to_string_lossy().to_lowercase());
    let folder = PathBuf::from(folder.to_string_lossy().to_lowercase());
    return candidate.starts_with(&folder);
  }
  candidate.starts_with(&folder)
}

/// Read the `collections` array: unique non-blank strings in first-seen order; an empty array gives the defaults.
fn normalize_collections(data: &Value) -> Vec<String> {
  match data.get("collections").and_then(Value::as_array) {
    Some(list) if !list.is_empty() => {
      let mut out: Vec<String> = Vec::new();
      for text in list.iter().filter_map(Value::as_str) {
        if !js_trim(text).is_empty() && !out.iter().any(|known| known == text) {
          out.push(text.to_string());
        }
      }
      out
    }
    _ => default_collections(),
  }
}

/// Load `media.json`. Missing file -> writes and returns the default library; other errors propagate.
///
/// # Errors
/// Returns `CorruptData` for invalid JSON or invalid items, `SchemaTooNew` for a newer schema, and `IoError` for read or write failures.
///
/// # Side Effects
/// Writes `media.json` when it is missing or when a migration changed it.
pub fn load_media_file(paths: &DataPaths) -> AppResult<MediaLibraryFile> {
  let loaded = read_json::<Value, _>(&paths.media_file, |raw| {
    migrate_json(raw, CURRENT_MEDIA_SCHEMA_VERSION, &MEDIA_FILE_MIGRATORS).map(|(value, _)| value)
  });
  match loaded {
    Ok(loaded) => {
      let data = loaded.data;
      let items: Vec<MediaRecord> = match data.get("items").and_then(Value::as_array) {
        Some(array) => serde_json::from_value(Value::Array(array.clone())).map_err(|err| {
          from_json(
            &err,
            format!("Invalid data in file: {}", paths.media_file.display()),
          )
        })?,
        None => Vec::new(),
      };
      let normalized = MediaLibraryFile {
        schema_version: CURRENT_MEDIA_SCHEMA_VERSION,
        collections: normalize_collections(&data),
        items,
      };
      if loaded.migrated {
        write_json_atomic(&paths.media_file, &normalized, SELF_WRITE_TTL)?;
      }
      Ok(normalized)
    }
    Err(err) if err.code == AppErrorCode::NotFound => {
      let initial = MediaLibraryFile {
        schema_version: CURRENT_MEDIA_SCHEMA_VERSION,
        collections: default_collections(),
        items: Vec::new(),
      };
      write_json_atomic(&paths.media_file, &initial, SELF_WRITE_TTL)?;
      Ok(initial)
    }
    Err(err) => Err(err),
  }
}

/// Build the UI snapshot: absolute paths, `media_url`, outside-folder flag and missing-on-disk flag per item.
#[must_use]
pub fn build_media_snapshot(
  paths: &DataPaths,
  library: &MediaLibraryFile,
  media_folder: &Path,
) -> MediaLibrarySnapshot {
  let items = library
    .items
    .iter()
    .map(|stored| {
      let resolved = resolve_stored_media_path(paths, &stored.file_path);
      let mut record = stored.clone();
      record.file_path = resolved.to_string_lossy().into_owned();
      MediaItem {
        media_url: path_to_media_url(&resolved),
        is_outside_media_folder: !is_path_inside_dir(&resolved, media_folder),
        missing_on_disk: !resolved.is_file(),
        record,
      }
    })
    .collect();
  MediaLibrarySnapshot {
    collections: library.collections.clone(),
    items,
    media_folder: media_folder.to_string_lossy().into_owned(),
  }
}

/// List the referenced media items, collections and folder flags.
///
/// # Errors
/// Returns the errors of `load_media_file`.
///
/// # Side Effects
/// Creates `media.json` with the default collections when it is missing.
pub fn list_media(
  paths: &DataPaths,
  media_folder_setting: Option<&str>,
) -> AppResult<MediaLibrarySnapshot> {
  let media_folder = resolve_effective_media_folder(paths, media_folder_setting);
  let library = load_media_file(paths)?;
  Ok(build_media_snapshot(paths, &library, &media_folder))
}

/// Every absolute file path registered in `media.json`. Never fails: any error gives `[]`.
#[must_use]
pub fn get_registered_media_file_paths(paths: &DataPaths) -> Vec<PathBuf> {
  match load_media_file(paths) {
    Ok(library) => library
      .items
      .iter()
      .map(|item| resolve_stored_media_path(paths, &item.file_path))
      .collect(),
    Err(_) => Vec::new(),
  }
}

/// Absolute file path of one media item.
///
/// # Errors
/// Returns `NotFound` with `Media item not found: "<id>"` when no item has `media_id`, and the errors of `load_media_file`.
pub fn get_media_item_file_path(paths: &DataPaths, media_id: &str) -> AppResult<PathBuf> {
  let library = load_media_file(paths)?;
  match library.items.iter().find(|item| item.id == media_id) {
    Some(item) => Ok(resolve_stored_media_path(paths, &item.file_path)),
    None => Err(AppError::new(
      AppErrorCode::NotFound,
      format!("Media item not found: \"{media_id}\""),
    )),
  }
}

/// `media-` + 8 random lowercase hex chars (React `crypto.randomUUID().slice(0, 8)`).
#[must_use]
pub fn new_media_id() -> String {
  format!("media-{:08x}", rand::random::<u32>())
}

/// `AppError` for an unknown media id (React `Media item not found`).
fn media_not_found(media_id: &str) -> AppError {
  AppError::new(
    AppErrorCode::NotFound,
    format!("Media item not found: \"{media_id}\""),
  )
}

/// Current time as an ISO-8601 UTC string with milliseconds.
fn now_iso_timestamp() -> String {
  let millis = SystemTime::now()
    .duration_since(UNIX_EPOCH)
    .ok()
    .and_then(|d| i64::try_from(d.as_millis()).ok())
    .unwrap_or(0);
  format_iso_timestamp(millis)
}

/// Whether a stored file path names the same file as `resolved` (case-insensitive on Windows).
fn same_media_path(paths: &DataPaths, stored: &str, resolved: &Path) -> bool {
  let left = normalize_lexical(&resolve_stored_media_path(paths, stored))
    .to_string_lossy()
    .into_owned();
  let right = resolved.to_string_lossy().into_owned();
  if cfg!(windows) {
    left.to_lowercase() == right.to_lowercase()
  } else {
    left == right
  }
}

/// First free `<base><ext>`, then `<base>-1<ext>`, `-2`, ...; creates `target_dir`.
///
/// # Errors
/// Returns `IoError` when `target_dir` cannot be created.
///
/// # Side Effects
/// Creates `target_dir` and its parents when missing.
pub fn resolve_unique_destination_path(
  target_dir: &Path,
  base_name: &str,
  ext_name: &str,
) -> AppResult<PathBuf> {
  fs::create_dir_all(target_dir).map_err(|err| {
    AppError::new(
      AppErrorCode::IoError,
      format!("Failed to create media folder: {}", target_dir.display()),
    )
    .with_detail(err.to_string())
  })?;
  let trimmed = js_trim(base_name);
  let sanitized = if trimmed.is_empty() { "media" } else { trimmed };
  let mut candidate = target_dir.join(format!("{sanitized}{ext_name}"));
  let mut suffix: u32 = 1;
  while candidate.exists() {
    candidate = target_dir.join(format!("{sanitized}-{suffix}{ext_name}"));
    suffix += 1;
  }
  Ok(candidate)
}

/// Probe and register local files in `media.json` by reference, without moving them.
///
/// # Errors
/// Returns the errors of `load_media_file`, `probe_media_file`, and the `media.json` write.
///
/// # Side Effects
/// Runs `ffprobe` on each new file and atomically rewrites `media.json`.
pub fn import_media_files(
  paths: &DataPaths,
  file_paths: &[String],
  media_folder_setting: Option<&str>,
  collection: Option<&str>,
) -> AppResult<ImportMediaResult> {
  let media_folder = resolve_effective_media_folder(paths, media_folder_setting);
  let mut library = load_media_file(paths)?;
  let valid_collection = collection
    .map(js_trim)
    .filter(|name| !name.is_empty() && *name != "All Media" && *name != "Outside");
  if let Some(name) = valid_collection
    && !library.collections.iter().any(|known| known == name)
  {
    library.collections.push(name.to_string());
  }

  let mut imported_ids: Vec<String> = Vec::new();
  for raw_path in file_paths {
    let trimmed_path = js_trim(raw_path);
    if trimmed_path.is_empty() {
      continue;
    }
    let resolved = normalize_lexical(&absolute_or_self(Path::new(trimmed_path)));
    if let Some(existing) = library
      .items
      .iter_mut()
      .find(|item| same_media_path(paths, &item.file_path, &resolved))
    {
      if let Some(name) = valid_collection
        && !existing.collections.iter().any(|known| known == name)
      {
        existing.collections.push(name.to_string());
      }
      imported_ids.push(existing.id.clone());
      continue;
    }

    let probe = probe_media_file(&resolved)?;
    let default_collections: Vec<String> = match valid_collection {
      Some(name) => vec![name.to_string()],
      None if probe.kind == MediaKind::Image => vec!["Stills".to_string()],
      None => Vec::new(),
    };
    let id = new_media_id();
    library.items.push(MediaRecord {
      id: id.clone(),
      name: resolved
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default(),
      file_path: to_stored_media_path(paths, &resolved),
      kind: probe.kind,
      collections: default_collections,
      size_bytes: probe.size_bytes,
      duration_sec: probe.duration_sec,
      width: probe.width,
      height: probe.height,
      video_codec: probe.video_codec,
      audio_codec: probe.audio_codec,
      container: probe.container,
      codec_status: probe.codec_status,
      codec_warning: probe.codec_warning,
      loop_playback: None,
      added_at: now_iso_timestamp(),
    });
    imported_ids.push(id);
  }

  write_json_atomic(&paths.media_file, &library, SELF_WRITE_TTL)?;
  let snapshot = build_media_snapshot(paths, &library, &media_folder);
  let imported: Vec<MediaItem> = snapshot
    .items
    .iter()
    .filter(|item| imported_ids.contains(&item.record.id))
    .cloned()
    .collect();
  Ok(ImportMediaResult { snapshot, imported })
}

/// Copy an outside-referenced media file into the media folder and update its reference.
///
/// # Errors
/// Returns `NotFound` for an unknown id or a missing source file, and the `media.json` errors.
///
/// # Side Effects
/// Copies bytes into the media folder and rewrites `media.json`.
pub fn copy_media_into_folder(
  paths: &DataPaths,
  media_id: &str,
  media_folder_setting: Option<&str>,
) -> AppResult<MediaLibrarySnapshot> {
  let media_folder = resolve_effective_media_folder(paths, media_folder_setting);
  let mut library = load_media_file(paths)?;
  let index = library
    .items
    .iter()
    .position(|item| item.id == media_id)
    .ok_or_else(|| media_not_found(media_id))?;
  let stored_path = library.items[index].file_path.clone();
  let source = resolve_stored_media_path(paths, &stored_path);
  if is_path_inside_dir(&source, &media_folder) {
    return Ok(build_media_snapshot(paths, &library, &media_folder));
  }
  if !source.is_file() {
    return Err(AppError::new(
      AppErrorCode::NotFound,
      format!("Source media file is missing on disk: \"{stored_path}\""),
    ));
  }

  let stem = source
    .file_stem()
    .map(|value| value.to_string_lossy().into_owned())
    .unwrap_or_default();
  let ext = source
    .extension()
    .map(|value| format!(".{}", value.to_string_lossy()))
    .unwrap_or_default();
  let dest = resolve_unique_destination_path(&media_folder, &stem, &ext)?;
  fs::copy(&source, &dest).map_err(|err| {
    AppError::new(
      AppErrorCode::IoError,
      "Failed to copy media file into the media folder.",
    )
    .with_detail(err.to_string())
  })?;

  let dest_abs = absolute_or_self(&dest);
  let record = &mut library.items[index];
  record.file_path = to_stored_media_path(paths, &dest_abs);
  record.name = dest_abs
    .file_name()
    .map(|name| name.to_string_lossy().into_owned())
    .unwrap_or_default();
  write_json_atomic(&paths.media_file, &library, SELF_WRITE_TTL)?;
  Ok(build_media_snapshot(paths, &library, &media_folder))
}

/// Remove a media reference from `media.json`; the file on disk is kept.
///
/// # Errors
/// Returns `NotFound` when no item has `media_id`, and the `media.json` errors.
///
/// # Side Effects
/// Atomically rewrites `media.json`.
pub fn remove_media_item(
  paths: &DataPaths,
  media_id: &str,
  media_folder_setting: Option<&str>,
) -> AppResult<MediaLibrarySnapshot> {
  let media_folder = resolve_effective_media_folder(paths, media_folder_setting);
  let mut library = load_media_file(paths)?;
  let previous = library.items.len();
  library.items.retain(|item| item.id != media_id);
  if library.items.len() == previous {
    return Err(media_not_found(media_id));
  }
  write_json_atomic(&paths.media_file, &library, SELF_WRITE_TTL)?;
  Ok(build_media_snapshot(paths, &library, &media_folder))
}

/// React `TranscodeMediaOptions`; `cancel` replaces `AbortSignal`.
#[derive(Default)]
pub struct TranscodeMediaOptions<'a> {
  /// Keep the source record and add the MP4 as a new item instead of replacing it.
  pub keep_original: bool,
  /// Optional cancellation flag checked while FFmpeg runs.
  pub cancel: Option<&'a AtomicBool>,
}

/// Create a new collection tag (React `createMediaCollection`).
///
/// # Errors
/// Returns `InvalidInput` for a blank or reserved name, and the `media.json` errors.
///
/// # Side Effects
/// Atomically rewrites `media.json` when the collection is new.
pub fn create_media_collection(
  paths: &DataPaths,
  name: &str,
  media_folder_setting: Option<&str>,
) -> AppResult<MediaLibrarySnapshot> {
  let trimmed = js_trim(name);
  if trimmed.is_empty() || trimmed == "All Media" || trimmed == "Outside" {
    return Err(AppError::new(
      AppErrorCode::InvalidInput,
      "Media collection name is invalid or reserved.",
    ));
  }
  let media_folder = resolve_effective_media_folder(paths, media_folder_setting);
  let mut library = load_media_file(paths)?;
  let lowered = trimmed.to_lowercase();
  if !library
    .collections
    .iter()
    .any(|existing| existing.to_lowercase() == lowered)
  {
    library.collections.push(trimmed.to_string());
    write_json_atomic(&paths.media_file, &library, SELF_WRITE_TTL)?;
  }
  Ok(build_media_snapshot(paths, &library, &media_folder))
}

/// Replace a media item's collections (React `setMediaItemCollections`).
///
/// # Errors
/// Returns `NotFound` for an unknown id, and the `media.json` errors.
///
/// # Side Effects
/// Registers new collection names and atomically rewrites `media.json`.
pub fn set_media_item_collections(
  paths: &DataPaths,
  media_id: &str,
  collections: &[String],
  media_folder_setting: Option<&str>,
) -> AppResult<MediaLibrarySnapshot> {
  let media_folder = resolve_effective_media_folder(paths, media_folder_setting);
  let mut library = load_media_file(paths)?;
  let index = library
    .items
    .iter()
    .position(|item| item.id == media_id)
    .ok_or_else(|| media_not_found(media_id))?;
  let mut cleaned: Vec<String> = Vec::new();
  for raw in collections {
    let trimmed = js_trim(raw);
    if !trimmed.is_empty()
      && trimmed != "All Media"
      && trimmed != "Outside"
      && !cleaned.iter().any(|known| known == trimmed)
    {
      cleaned.push(trimmed.to_string());
    }
  }
  for name in &cleaned {
    if !library.collections.iter().any(|known| known == name) {
      library.collections.push(name.clone());
    }
  }
  library.items[index].collections = cleaned;
  write_json_atomic(&paths.media_file, &library, SELF_WRITE_TTL)?;
  Ok(build_media_snapshot(paths, &library, &media_folder))
}

/// Persist a media item's loop flag (React `setMediaItemLoop`).
///
/// # Errors
/// Returns `NotFound` for an unknown id, and the `media.json` errors.
///
/// # Side Effects
/// Atomically rewrites `media.json`.
pub fn set_media_item_loop(
  paths: &DataPaths,
  media_id: &str,
  loop_playback: bool,
  media_folder_setting: Option<&str>,
) -> AppResult<MediaLibrarySnapshot> {
  let media_folder = resolve_effective_media_folder(paths, media_folder_setting);
  let mut library = load_media_file(paths)?;
  let index = library
    .items
    .iter()
    .position(|item| item.id == media_id)
    .ok_or_else(|| media_not_found(media_id))?;
  library.items[index].loop_playback = Some(loop_playback);
  write_json_atomic(&paths.media_file, &library, SELF_WRITE_TTL)?;
  Ok(build_media_snapshot(paths, &library, &media_folder))
}

/// Transcode a media item to H.264/AAC MP4 in the media folder (React `transcodeMediaItem`).
///
/// # Errors
/// Returns `NotFound` for an unknown id or a missing source, and the FFmpeg and `media.json` errors.
///
/// # Side Effects
/// Runs FFmpeg, writes an MP4 into the media folder, and atomically rewrites `media.json`.
pub fn transcode_media_item(
  paths: &DataPaths,
  media_id: &str,
  media_folder_setting: Option<&str>,
  options: TranscodeMediaOptions<'_>,
  on_progress: &mut dyn FnMut(MediaTranscodeProgress),
) -> AppResult<MediaLibrarySnapshot> {
  let media_folder = resolve_effective_media_folder(paths, media_folder_setting);
  let mut library = load_media_file(paths)?;
  let target_index = library
    .items
    .iter()
    .position(|item| item.id == media_id)
    .ok_or_else(|| media_not_found(media_id))?;
  let source = library.items[target_index].clone();
  let source_path = resolve_stored_media_path(paths, &source.file_path);
  if !source_path.is_file() {
    return Err(AppError::new(
      AppErrorCode::NotFound,
      format!(
        "Source media file is missing on disk: \"{}\"",
        source.file_path
      ),
    ));
  }
  let stem = source_path
    .file_stem()
    .map(|value| value.to_string_lossy().into_owned())
    .unwrap_or_default();
  let output_path = resolve_unique_destination_path(&media_folder, &stem, ".mp4")?;
  let output_text = output_path.to_string_lossy().into_owned();

  on_progress(MediaTranscodeProgress {
    media_id: media_id.to_string(),
    status: MediaTranscodeStatus::Running,
    percent: 0.0,
    output_path: None,
    message: None,
  });

  let mut report = |percent: u8| {
    let done = percent >= 100;
    on_progress(MediaTranscodeProgress {
      media_id: media_id.to_string(),
      status: if done {
        MediaTranscodeStatus::Completed
      } else {
        MediaTranscodeStatus::Running
      },
      percent: f64::from(percent),
      output_path: done.then(|| output_text.clone()),
      message: None,
    });
  };
  let transcoded = transcode_media_to_mp4(
    &source_path,
    &output_path,
    TranscodeOptions {
      duration_sec: source.duration_sec,
      cancel: options.cancel,
      on_progress: Some(&mut report),
    },
  );
  if let Err(err) = transcoded {
    let cancelled = options
      .cancel
      .is_some_and(|flag| flag.load(Ordering::Acquire));
    on_progress(MediaTranscodeProgress {
      media_id: media_id.to_string(),
      status: if cancelled {
        MediaTranscodeStatus::Cancelled
      } else {
        MediaTranscodeStatus::Error
      },
      percent: 0.0,
      output_path: None,
      message: Some(err.message.clone()),
    });
    return Err(err);
  }

  let probed = probe_media_file(&output_path)?;
  let output_abs = absolute_or_self(&output_path);
  let record = MediaRecord {
    id: if options.keep_original {
      new_media_id()
    } else {
      source.id.clone()
    },
    name: output_abs
      .file_name()
      .map(|name| name.to_string_lossy().into_owned())
      .unwrap_or_default(),
    file_path: to_stored_media_path(paths, &output_abs),
    kind: probed.kind,
    collections: source.collections.clone(),
    size_bytes: probed.size_bytes,
    duration_sec: probed.duration_sec,
    width: probed.width,
    height: probed.height,
    video_codec: probed.video_codec,
    audio_codec: probed.audio_codec,
    container: probed.container,
    codec_status: probed.codec_status,
    codec_warning: probed.codec_warning,
    loop_playback: source.loop_playback,
    added_at: now_iso_timestamp(),
  };
  if options.keep_original {
    library.items.insert(target_index + 1, record);
  } else {
    library.items[target_index] = record;
  }
  write_json_atomic(&paths.media_file, &library, SELF_WRITE_TTL)?;
  Ok(build_media_snapshot(paths, &library, &media_folder))
}
