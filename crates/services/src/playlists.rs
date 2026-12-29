//! presenting_services::playlists -- List, read, and create service playlists under `playlists/`.
//! Layer: services  Rank: 2  (imports presenting_core, presenting_infra; never ui, remote-server, or app)
//! Invariant: Playlist ids match `^[a-z0-9][a-z0-9_-]*$` (ASCII case-insensitive) before path resolution;
//! corrupt playlist files are surfaced in `list_playlists` without failing.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use presenting_core::js_text::js_trim;
use presenting_core::migrate::migrate_json;
use presenting_core::portable_paths::{hydrate_media_ref_to_url, to_portable_media_ref};
use presenting_core::service::{
  PlaylistListResult, ServiceItem, ServicePlaylist, ServicePlaylistSummary,
};
use presenting_core::{AppError, AppErrorCode, AppResult};
use presenting_infra::json::{SELF_WRITE_TTL, read_json, write_json_atomic};
use presenting_infra::logging::format_iso_timestamp;
use presenting_infra::paths::DataPaths;
use serde_json::{Value, json};

/// Current on-disk schema version for playlist JSON files.
pub const CURRENT_PLAYLIST_SCHEMA_VERSION: u32 = 1;

fn is_safe_playlist_id(playlist_id: &str) -> bool {
  let mut chars = playlist_id.chars();
  let Some(first) = chars.next() else {
    return false;
  };
  if !first.is_ascii_alphanumeric() {
    return false;
  }
  chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

fn now_iso_timestamp() -> String {
  let millis = SystemTime::now()
    .duration_since(UNIX_EPOCH)
    .ok()
    .and_then(|d| i64::try_from(d.as_millis()).ok())
    .unwrap_or(0);
  format_iso_timestamp(millis)
}

fn migrate_v0_to_v1(value: Value) -> AppResult<Value> {
  let now = now_iso_timestamp();
  let obj = value.as_object();
  let id = obj
    .and_then(|o| o.get("id"))
    .and_then(Value::as_str)
    .unwrap_or("playlist");
  let name = obj
    .and_then(|o| o.get("name"))
    .and_then(Value::as_str)
    .unwrap_or("Service Plan");
  let created_at = obj
    .and_then(|o| o.get("createdAt"))
    .and_then(Value::as_str)
    .unwrap_or(&now);
  let updated_at = obj
    .and_then(|o| o.get("updatedAt"))
    .and_then(Value::as_str)
    .unwrap_or(&now);
  let items = obj
    .and_then(|o| o.get("items"))
    .filter(|v| v.is_array())
    .cloned()
    .unwrap_or_else(|| json!([]));

  Ok(json!({
    "schemaVersion": CURRENT_PLAYLIST_SCHEMA_VERSION,
    "id": id,
    "name": name,
    "createdAt": created_at,
    "updatedAt": updated_at,
    "items": items
  }))
}

fn normalize_playlist(raw: &Value, fallback_id: &str) -> AppResult<ServicePlaylist> {
  let now = now_iso_timestamp();
  let obj = raw.as_object();
  let id = obj
    .and_then(|o| o.get("id"))
    .and_then(Value::as_str)
    .filter(|s| is_safe_playlist_id(s))
    .unwrap_or(fallback_id);
  let name = obj
    .and_then(|o| o.get("name"))
    .and_then(Value::as_str)
    .map(js_trim)
    .filter(|s| !s.is_empty())
    .unwrap_or("Untitled Service");
  let created_at = obj
    .and_then(|o| o.get("createdAt"))
    .and_then(Value::as_str)
    .unwrap_or(&now);
  let updated_at = obj
    .and_then(|o| o.get("updatedAt"))
    .and_then(Value::as_str)
    .unwrap_or(&now);
  let items = obj
    .and_then(|o| o.get("items"))
    .filter(|v| v.is_array())
    .cloned()
    .unwrap_or_else(|| json!([]));

  let normalized = json!({
    "schemaVersion": CURRENT_PLAYLIST_SCHEMA_VERSION,
    "id": id,
    "name": name,
    "createdAt": created_at,
    "updatedAt": updated_at,
    "items": items
  });

  serde_json::from_value(normalized).map_err(|err| {
    AppError::new(
      AppErrorCode::CorruptData,
      format!("Invalid playlist payload for \"{fallback_id}\": {err}"),
    )
  })
}

fn read_and_migrate_playlist(
  file_path: &Path,
  fallback_id: &str,
) -> AppResult<(ServicePlaylist, bool)> {
  let load = read_json::<Value, _>(file_path, |raw| {
    let (migrated_value, _) =
      migrate_json(raw, CURRENT_PLAYLIST_SCHEMA_VERSION, &[migrate_v0_to_v1])?;
    Ok(migrated_value)
  })?;
  let normalized = normalize_playlist(&load.data, fallback_id)?;
  Ok((normalized, load.migrated))
}

/// Resolve `<playlists_dir>/<id>.json` after validating `playlist_id`.
///
/// # Errors
/// Returns `InvalidInput` with `Invalid playlist id: "<id>"` when `playlist_id` does not match
/// `^[a-z0-9][a-z0-9_-]*$` (ASCII case-insensitive).
pub fn playlist_file_path(paths: &DataPaths, playlist_id: &str) -> AppResult<PathBuf> {
  if !is_safe_playlist_id(playlist_id) {
    return Err(AppError::new(
      AppErrorCode::InvalidInput,
      format!("Invalid playlist id: \"{playlist_id}\""),
    ));
  }
  Ok(paths.playlists_dir.join(format!("{playlist_id}.json")))
}

/// Convert a raw playlist name and 6-char suffix into a filesystem-safe playlist slug.
#[must_use]
pub fn sanitize_playlist_slug(raw_name: &str, short_id: &str) -> String {
  let mut slug = String::new();
  let mut prev_dash = false;
  for ch in raw_name.to_lowercase().chars() {
    if ch.is_ascii_lowercase() || ch.is_ascii_digit() {
      slug.push(ch);
      prev_dash = false;
    } else if !prev_dash && !slug.is_empty() {
      slug.push('-');
      prev_dash = true;
    }
  }
  let base: String = slug.trim_matches('-').chars().take(40).collect();
  if base.is_empty() {
    format!("service-{short_id}")
  } else {
    format!("{base}-{short_id}")
  }
}

/// Return 6 random lowercase hexadecimal characters.
#[must_use]
pub fn random_short_id() -> String {
  format!("{:06x}", rand::random::<u32>() & 0x00ff_ffff)
}

/// List all saved service playlists under `<library>/playlists/*.json`.
///
/// # Errors
/// Returns `IoError` when `playlists_dir` cannot be created or read.
pub fn list_playlists(paths: &DataPaths) -> AppResult<PlaylistListResult> {
  fs::create_dir_all(&paths.playlists_dir).map_err(|err| {
    AppError::new(
      AppErrorCode::IoError,
      format!("Failed to create playlists directory: {err}"),
    )
  })?;
  let entries = fs::read_dir(&paths.playlists_dir).map_err(|err| {
    AppError::new(
      AppErrorCode::IoError,
      format!("Failed to read playlists directory: {err}"),
    )
  })?;

  let mut summaries = Vec::new();
  let mut corrupt_count: u32 = 0;

  for entry_res in entries {
    let entry = entry_res.map_err(|err| {
      AppError::new(
        AppErrorCode::IoError,
        format!("Failed to read playlists directory entry: {err}"),
      )
    })?;
    let file_type = entry.file_type().map_err(|err| {
      AppError::new(
        AppErrorCode::IoError,
        format!("Failed to inspect playlists directory entry: {err}"),
      )
    })?;
    if !file_type.is_file() {
      continue;
    }
    let file_name = entry.file_name().to_string_lossy().into_owned();
    if file_name.len() < 5 || !file_name[file_name.len() - 5..].eq_ignore_ascii_case(".json") {
      continue;
    }
    let id = file_name[..file_name.len() - 5].to_string();
    let file_path = entry.path();
    match read_and_migrate_playlist(&file_path, &id) {
      Ok((normalized, _)) => {
        summaries.push(ServicePlaylistSummary {
          id: normalized.id,
          name: normalized.name,
          item_count: u32::try_from(normalized.items.len()).unwrap_or(u32::MAX),
          updated_at: normalized.updated_at,
          corrupt: None,
          error_message: None,
        });
      }
      Err(err) => {
        corrupt_count = corrupt_count.saturating_add(1);
        summaries.push(ServicePlaylistSummary {
          id: id.clone(),
          name: id,
          item_count: 0,
          updated_at: String::new(),
          corrupt: Some(true),
          error_message: Some(err.message),
        });
      }
    }
  }

  summaries.sort_by(|a, b| {
    let a_corrupt = a.corrupt.unwrap_or(false);
    let b_corrupt = b.corrupt.unwrap_or(false);
    a_corrupt
      .cmp(&b_corrupt)
      .then_with(|| b.updated_at.cmp(&a.updated_at))
      .then_with(|| a.name.cmp(&b.name))
  });

  Ok(PlaylistListResult {
    playlists: summaries,
    corrupt_count,
  })
}

fn hydrate_playlist_media(playlist: &mut ServicePlaylist, paths: &DataPaths) {
  let lib_str = paths.library_dir.to_string_lossy();
  for item in &mut playlist.items {
    if let Some(src) = item.media_src.as_deref() {
      item.media_src = Some(hydrate_media_ref_to_url(src, &lib_str));
    }
  }
}

fn dehydrate_playlist_media(playlist: &ServicePlaylist, paths: &DataPaths) -> ServicePlaylist {
  let lib_str = paths.library_dir.to_string_lossy();
  let mut out = playlist.clone();
  for item in &mut out.items {
    if let Some(src) = item.media_src.as_deref() {
      item.media_src = Some(to_portable_media_ref(src, &lib_str));
    }
  }
  out
}

/// Read a single service playlist JSON file by id, persisting schema migrations.
///
/// # Errors
/// Returns `InvalidInput` for an unsafe id, `IoError` for filesystem failures, `CorruptData` for
/// invalid JSON or missing schema fields, or `SchemaTooNew` for unsupported schema versions.
pub fn read_playlist(paths: &DataPaths, playlist_id: &str) -> AppResult<ServicePlaylist> {
  let file_path = playlist_file_path(paths, playlist_id)?;
  let (mut normalized, migrated) = read_and_migrate_playlist(&file_path, playlist_id)?;
  if migrated {
    let on_disk = dehydrate_playlist_media(&normalized, paths);
    write_json_atomic(&file_path, &on_disk, SELF_WRITE_TTL)?;
  }
  hydrate_playlist_media(&mut normalized, paths);
  Ok(normalized)
}

/// Create and atomically persist a new service playlist with optional initial items.
///
/// # Errors
/// Returns `IoError` when `playlists_dir` cannot be created or the playlist file cannot be written.
pub fn create_playlist(
  paths: &DataPaths,
  name: &str,
  items: &[ServiceItem],
) -> AppResult<ServicePlaylist> {
  let trimmed = js_trim(name);
  let final_name = if trimmed.is_empty() {
    "Sunday Service"
  } else {
    trimmed
  };
  fs::create_dir_all(&paths.playlists_dir).map_err(|err| {
    AppError::new(
      AppErrorCode::IoError,
      format!("Failed to create playlists directory: {err}"),
    )
  })?;
  let id = sanitize_playlist_slug(final_name, &random_short_id());
  let now = now_iso_timestamp();
  let playlist = ServicePlaylist {
    schema_version: CURRENT_PLAYLIST_SCHEMA_VERSION,
    id: id.clone(),
    name: final_name.to_string(),
    created_at: now.clone(),
    updated_at: now,
    items: items.to_vec(),
  };
  let on_disk = dehydrate_playlist_media(&playlist, paths);
  write_json_atomic(&playlist_file_path(paths, &id)?, &on_disk, SELF_WRITE_TTL)?;
  let mut hydrated = on_disk;
  hydrate_playlist_media(&mut hydrated, paths);
  Ok(hydrated)
}

/// Atomically persist an updated service playlist (`name`, `items`, ordering, notes).
///
/// # Errors
/// Returns `InvalidInput` for an unsafe playlist id, or `IoError` when writing fails.
pub fn save_playlist(paths: &DataPaths, playlist: &ServicePlaylist) -> AppResult<ServicePlaylist> {
  let file_path = playlist_file_path(paths, &playlist.id)?;
  let now = now_iso_timestamp();
  let trimmed = js_trim(&playlist.name);
  let name = if trimmed.is_empty() {
    "Untitled Service"
  } else {
    trimmed
  };
  let created_at = if playlist.created_at.is_empty() {
    now.clone()
  } else {
    playlist.created_at.clone()
  };
  let updated = ServicePlaylist {
    schema_version: CURRENT_PLAYLIST_SCHEMA_VERSION,
    id: playlist.id.clone(),
    name: name.to_string(),
    created_at,
    updated_at: now,
    items: playlist.items.clone(),
  };
  let on_disk = dehydrate_playlist_media(&updated, paths);
  write_json_atomic(&file_path, &on_disk, SELF_WRITE_TTL)?;
  let mut hydrated = on_disk;
  hydrate_playlist_media(&mut hydrated, paths);
  Ok(hydrated)
}

/// Delete a saved service playlist JSON file by id.
///
/// # Errors
/// Returns `InvalidInput` for an unsafe playlist id, `NotFound` when missing, or `IoError` on
/// other filesystem errors.
pub fn delete_playlist(paths: &DataPaths, playlist_id: &str) -> AppResult<()> {
  let file_path = playlist_file_path(paths, playlist_id)?;
  fs::remove_file(&file_path).map_err(|err| {
    if err.kind() == std::io::ErrorKind::NotFound {
      AppError::new(
        AppErrorCode::NotFound,
        format!("Playlist not found: \"{playlist_id}\""),
      )
    } else {
      AppError::new(
        AppErrorCode::IoError,
        format!("Failed to delete playlist \"{playlist_id}\"."),
      )
      .with_detail(err.to_string())
    }
  })
}
