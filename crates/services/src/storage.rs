//! presenting_services::storage -- Song folder list/read, meta validation, and path guard.
//! Layer: services  Rank: 2  (imports presenting_core, presenting_infra; never ui, remote-server, or app)
//! Invariant: Reads never mutate disk; slugs match `^[a-z0-9][a-z0-9-]*$` before path resolution;
//! corrupt song folders are flagged in `list_songs` without failing startup.

use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use presenting_core::content::{Song, SongMeta, SongSummary};
use presenting_core::js_text::js_trim;
use presenting_core::library_types::{
  CreateSongInput, ImportSongInput, SaveSongInput, SongListResult, UpdateSongPropertiesInput,
};
use presenting_core::lyrics::{ParseLyricsOptions, parse_lyrics_text};
use presenting_core::portable_paths::{hydrate_media_ref_to_url, to_portable_media_ref};
use presenting_core::search::SearchItemKind;
use presenting_core::slug::allocate_unique_slug;
use presenting_core::types::BackgroundSpec;
use presenting_core::{AppError, AppErrorCode, AppResult};
use presenting_infra::json::{SELF_WRITE_TTL, read_json, write_json_atomic, write_text_atomic};
use presenting_infra::logging::format_iso_timestamp;
use presenting_infra::paths::DataPaths;
use serde_json::{Map, Value, json};

use crate::search::{remove_search_item, upsert_song_in_index};

/// Current on-disk schema version for `song.json`.
pub const CURRENT_SONG_SCHEMA_VERSION: u32 = 1;

fn is_safe_slug_pattern(slug: &str) -> bool {
  let mut chars = slug.chars();
  let Some(first) = chars.next() else {
    return false;
  };
  if !(first.is_ascii_lowercase() || first.is_ascii_digit()) {
    return false;
  }
  chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

fn is_js_truthy(value: &Value) -> bool {
  match value {
    Value::Null => false,
    Value::Bool(b) => *b,
    Value::Number(n) => n.as_f64().is_some_and(|x| x != 0.0 && !x.is_nan()),
    Value::String(s) => !s.is_empty(),
    Value::Array(_) | Value::Object(_) => true,
  }
}

fn migrate_song_value(mut value: Value) -> AppResult<Value> {
  if let Some(obj) = value.as_object_mut() {
    let version = obj
      .get("schemaVersion")
      .and_then(Value::as_u64)
      .unwrap_or(0);
    if version == 0 {
      if !obj.get("tags").is_some_and(Value::is_array) {
        obj.insert("tags".to_string(), json!([]));
      }
      if !obj.get("collections").is_some_and(Value::is_array) {
        obj.insert("collections".to_string(), json!([]));
      }
      obj.insert(
        "schemaVersion".to_string(),
        json!(CURRENT_SONG_SCHEMA_VERSION),
      );
    }
  }
  Ok(value)
}

fn normalize_slide_backgrounds(raw: Option<&Value>) -> Option<Value> {
  let map = raw?.as_object()?;
  let mut normalized = Map::new();
  for (raw_key, spec_val) in map {
    let key = js_trim(raw_key);
    if key.is_empty() {
      continue;
    }
    let Some(spec) = spec_val.as_object() else {
      continue;
    };
    let Some(kind) = spec.get("kind").and_then(Value::as_str) else {
      continue;
    };
    if kind != "image" && kind != "video" {
      continue;
    }
    let Some(src) = spec.get("src").and_then(Value::as_str) else {
      continue;
    };
    let trimmed_src = js_trim(src);
    if trimmed_src.is_empty() {
      continue;
    }

    let mut entry = Map::new();
    entry.insert("kind".to_string(), Value::String(kind.to_string()));
    entry.insert("src".to_string(), Value::String(trimmed_src.to_string()));
    if let Some(fit) = spec.get("fit")
      && is_js_truthy(fit)
    {
      entry.insert("fit".to_string(), fit.clone());
    }
    if let Some(muted) = spec.get("muted") {
      entry.insert("muted".to_string(), muted.clone());
    }
    if let Some(loop_val) = spec.get("loop") {
      entry.insert("loop".to_string(), loop_val.clone());
    }
    normalized.insert(key.to_string(), Value::Object(entry));
  }
  if normalized.is_empty() {
    None
  } else {
    Some(Value::Object(normalized))
  }
}

fn filter_string_array(raw: Option<&Value>) -> Value {
  match raw.and_then(Value::as_array) {
    Some(items) => Value::Array(items.iter().filter(|v| v.is_string()).cloned().collect()),
    None => Value::Array(Vec::new()),
  }
}

fn normalize_arrangement(raw: Option<&Value>) -> Option<Value> {
  let items = raw?.as_array()?;
  let cleaned: Vec<Value> = items
    .iter()
    .filter_map(Value::as_str)
    .map(js_trim)
    .filter(|s| !s.is_empty())
    .map(|s| Value::String(s.to_string()))
    .collect();
  if cleaned.is_empty() {
    None
  } else {
    Some(Value::Array(cleaned))
  }
}

fn read_lyrics_file(lyrics_path: &Path, slug: &str) -> AppResult<String> {
  fs::read_to_string(lyrics_path).map_err(|err| {
    if err.kind() == ErrorKind::NotFound {
      AppError::new(
        AppErrorCode::NotFound,
        format!("Lyrics file missing for song \"{slug}\"."),
      )
      .with_detail(err.to_string())
    } else {
      AppError::new(
        AppErrorCode::IoError,
        format!("Failed to read lyrics for song \"{slug}\"."),
      )
      .with_detail(err.to_string())
    }
  })
}

/// Validate and trim a song slug against `^[a-z0-9][a-z0-9-]*$` (no `/`, `\`, `..`).
///
/// # Errors
/// Returns `InvalidInput` with `Invalid song slug: "<slug>".` when `slug` is empty or unsafe.
pub fn assert_safe_slug(slug: &str) -> AppResult<String> {
  let trimmed = js_trim(slug);
  if trimmed.is_empty()
    || trimmed.contains('/')
    || trimmed.contains('\\')
    || trimmed.contains("..")
    || !is_safe_slug_pattern(trimmed)
  {
    return Err(AppError::new(
      AppErrorCode::InvalidInput,
      format!("Invalid song slug: \"{slug}\"."),
    ));
  }
  Ok(trimmed.to_string())
}

/// Resolve the canonical `song.json` path for Reveal in File Manager and diagnostics.
///
/// # Errors
/// Returns `InvalidInput` if `slug` fails `assert_safe_slug`.
pub fn resolve_song_file_path(paths: &DataPaths, slug: &str) -> AppResult<PathBuf> {
  let safe_slug = assert_safe_slug(slug)?;
  Ok(paths.songs_dir.join(safe_slug).join("song.json"))
}

/// Names of sub-folders of `songs_dir`; a missing folder gives an empty set.
///
/// # Errors
/// Returns `IoError` when `songs_dir` exists but cannot be read.
pub fn list_existing_slugs(songs_dir: &Path) -> AppResult<HashSet<String>> {
  let mut slugs = HashSet::new();
  let entries = match fs::read_dir(songs_dir) {
    Ok(entries) => entries,
    Err(err) if err.kind() == ErrorKind::NotFound => return Ok(slugs),
    Err(err) => {
      return Err(
        AppError::new(
          AppErrorCode::IoError,
          format!("Failed to inspect songs directory: {}", songs_dir.display()),
        )
        .with_detail(err.to_string()),
      );
    }
  };

  for entry_result in entries {
    let entry = entry_result.map_err(|err| {
      AppError::new(
        AppErrorCode::IoError,
        format!("Failed to inspect songs directory: {}", songs_dir.display()),
      )
      .with_detail(err.to_string())
    })?;
    let file_type = entry.file_type().map_err(|err| {
      AppError::new(
        AppErrorCode::IoError,
        format!("Failed to inspect songs directory: {}", songs_dir.display()),
      )
      .with_detail(err.to_string())
    })?;
    if file_type.is_dir() {
      slugs.insert(entry.file_name().to_string_lossy().into_owned());
    }
  }
  Ok(slugs)
}

/// Hydrate portable `media/<rel>` URLs in `meta` (`lastBackground`, `slideBackgrounds`) against `library_dir`.
fn hydrate_song_meta(meta: &mut SongMeta, library_dir: &Path) {
  let lib_str = library_dir.to_string_lossy();
  if let Some(Some(bg)) = meta.last_background.as_mut() {
    bg.src = hydrate_media_ref_to_url(&bg.src, &lib_str);
  }
  if let Some(map) = meta.slide_backgrounds.as_mut() {
    for spec in map.values_mut() {
      spec.src = hydrate_media_ref_to_url(&spec.src, &lib_str);
    }
  }
}

/// Dehydrate in-folder media URLs in `meta` to portable `media/<rel>` before writing `song.json`.
fn dehydrate_song_meta(meta: &SongMeta, library_dir: &Path) -> SongMeta {
  let lib_str = library_dir.to_string_lossy();
  let mut out = meta.clone();
  if let Some(Some(bg)) = out.last_background.as_mut() {
    bg.src = to_portable_media_ref(&bg.src, &lib_str);
  }
  if let Some(map) = out.slide_backgrounds.as_mut() {
    for spec in map.values_mut() {
      spec.src = to_portable_media_ref(&spec.src, &lib_str);
    }
  }
  out
}

/// Read, migrate (v0 adds `tags`/`collections` arrays), validate, and normalize `song.json`.
///
/// # Errors
/// Returns `NotFound`, `IoError`, or `CorruptData` from `read_json` or meta validation.
pub fn read_song_meta(meta_path: &Path, slug: &str) -> AppResult<SongMeta> {
  let loaded = read_json::<Value, _>(meta_path, migrate_song_value)?;
  let Some(mut obj) = loaded.data.as_object().cloned() else {
    return Err(AppError::new(
      AppErrorCode::CorruptData,
      format!("Invalid data in file: {}", meta_path.display()),
    ));
  };

  let title = obj
    .get("title")
    .and_then(Value::as_str)
    .map(|s| js_trim(s).to_string())
    .unwrap_or_default();
  if title.is_empty() {
    return Err(AppError::new(
      AppErrorCode::CorruptData,
      format!("Song \"{slug}\" has empty or missing title."),
    ));
  }

  let tags = filter_string_array(obj.get("tags"));
  let collections = filter_string_array(obj.get("collections"));
  let arrangement = normalize_arrangement(obj.get("arrangement"));
  let slide_backgrounds = normalize_slide_backgrounds(obj.get("slideBackgrounds"));
  let section_types = obj.get("sectionTypes").filter(|v| v.is_object()).cloned();

  obj.insert(
    "schemaVersion".to_string(),
    json!(CURRENT_SONG_SCHEMA_VERSION),
  );
  obj.insert("slug".to_string(), Value::String(slug.to_string()));
  obj.insert("title".to_string(), Value::String(title));
  obj.insert("tags".to_string(), tags);
  obj.insert("collections".to_string(), collections);

  if let Some(arr) = arrangement {
    obj.insert("arrangement".to_string(), arr);
  } else {
    obj.remove("arrangement");
  }
  if let Some(bg) = slide_backgrounds {
    obj.insert("slideBackgrounds".to_string(), bg);
  } else {
    obj.remove("slideBackgrounds");
  }
  if let Some(types) = section_types {
    obj.insert("sectionTypes".to_string(), types);
  } else {
    obj.remove("sectionTypes");
  }

  let mut meta = serde_json::from_value::<SongMeta>(Value::Object(obj)).map_err(|err| {
    AppError::new(
      AppErrorCode::CorruptData,
      format!("Invalid data in file: {}", meta_path.display()),
    )
    .with_detail(err.to_string())
  })?;
  if let Some(lib_dir) = meta_path
    .parent()
    .and_then(Path::parent)
    .and_then(Path::parent)
  {
    hydrate_song_meta(&mut meta, lib_dir);
  }
  Ok(meta)
}

/// Build a full `Song` from validated metadata and raw `lyrics.txt` content.
#[must_use]
pub fn build_song_from_files(meta: &SongMeta, lyrics_raw: &str) -> Song {
  let options = ParseLyricsOptions {
    max_lines_per_slide: meta.max_lines_per_slide,
    section_types: meta.section_types.as_ref(),
    title_fallback: Some(&meta.title),
  };
  let parsed = parse_lyrics_text(lyrics_raw, &options);
  let title = if meta.title.is_empty() {
    parsed.title
  } else {
    meta.title.clone()
  };

  Song {
    schema_version: meta.schema_version,
    slug: meta.slug.clone(),
    title,
    author: normalize_optional_string(meta.author.as_deref()),
    ccli: normalize_optional_string(meta.ccli.as_deref()),
    key: normalize_optional_string(meta.key.as_deref()),
    copyright: normalize_optional_string(meta.copyright.as_deref()),
    transpose: meta.transpose,
    capo: meta.capo,
    tags: meta.tags.clone(),
    collections: meta.collections.clone(),
    default_template: meta.default_template.clone(),
    arrangement: meta.arrangement.clone(),
    last_background: meta.last_background.clone(),
    slide_backgrounds: meta.slide_backgrounds.clone(),
    last_presented_at: meta.last_presented_at.clone(),
    max_lines_per_slide: meta.max_lines_per_slide,
    section_types: meta.section_types.clone(),
    lyrics_raw: lyrics_raw.to_string(),
    sections: parsed.sections,
  }
}

/// Trim an optional string, returning `None` when absent or blank.
#[must_use]
pub fn normalize_optional_string(value: Option<&str>) -> Option<String> {
  let trimmed = js_trim(value?);
  if trimmed.is_empty() {
    None
  } else {
    Some(trimmed.to_string())
  }
}

/// Trim, drop empty items, and drop case-insensitive duplicates (first spelling wins).
#[must_use]
pub fn normalize_tags(raw_tags: &[String]) -> Vec<String> {
  let mut result = Vec::new();
  let mut seen = HashSet::new();
  for tag in raw_tags {
    let trimmed = js_trim(tag);
    if trimmed.is_empty() {
      continue;
    }
    let lower = trimmed.to_lowercase();
    if seen.insert(lower) {
      result.push(trimmed.to_string());
    }
  }
  result
}

/// List all songs under `paths.songs_dir`, flagging corrupt entries without failing.
///
/// # Errors
/// Returns `IoError` when `paths.songs_dir` exists but cannot be read.
pub fn list_songs(paths: &DataPaths) -> AppResult<SongListResult> {
  let existing_slugs = list_existing_slugs(&paths.songs_dir)?;
  if existing_slugs.is_empty() {
    return Ok(SongListResult {
      songs: Vec::new(),
      corrupt_count: 0,
    });
  }

  let mut summaries = Vec::with_capacity(existing_slugs.len());
  let mut corrupt_count: u32 = 0;

  for slug in existing_slugs {
    let song_dir = paths.songs_dir.join(&slug);
    let meta_path = song_dir.join("song.json");
    let lyrics_path = song_dir.join("lyrics.txt");

    let loaded = (|| -> AppResult<Song> {
      let meta = read_song_meta(&meta_path, &slug)?;
      let lyrics_raw = read_lyrics_file(&lyrics_path, &slug)?;
      Ok(build_song_from_files(&meta, &lyrics_raw))
    })();

    match loaded {
      Ok(song) => {
        let slide_count = song
          .sections
          .iter()
          .map(|sec| sec.slides.len())
          .sum::<usize>();
        let slide_count = u32::try_from(slide_count).unwrap_or(u32::MAX);
        summaries.push(SongSummary {
          slug: song.slug,
          title: song.title,
          author: song.author,
          key: song.key,
          ccli: song.ccli,
          tags: song.tags,
          collections: song.collections,
          slide_count,
          last_presented_at: song.last_presented_at,
          corrupt: Some(false),
          error_message: None,
        });
      }
      Err(err) => {
        corrupt_count += 1;
        summaries.push(SongSummary {
          slug: slug.clone(),
          title: slug,
          author: None,
          key: None,
          ccli: None,
          tags: Vec::new(),
          collections: Vec::new(),
          slide_count: 0,
          last_presented_at: None,
          corrupt: Some(true),
          error_message: Some(err.message),
        });
      }
    }
  }

  summaries.sort_by_key(|s| s.title.to_lowercase());
  Ok(SongListResult {
    songs: summaries,
    corrupt_count,
  })
}

/// Read and parse a complete song folder (`song.json` + `lyrics.txt`) by `slug`.
///
/// # Errors
/// Returns `InvalidInput` for unsafe slugs, `NotFound` when `song.json` or `lyrics.txt` is
/// missing, `CorruptData` for invalid metadata, or `IoError` on read failure.
pub fn read_song(paths: &DataPaths, slug: &str) -> AppResult<Song> {
  let safe_slug = assert_safe_slug(slug)?;
  let song_dir = paths.songs_dir.join(&safe_slug);
  let meta_path = song_dir.join("song.json");
  let lyrics_path = song_dir.join("lyrics.txt");

  let meta = read_song_meta(&meta_path, &safe_slug)?;
  let lyrics_raw = read_lyrics_file(&lyrics_path, &safe_slug)?;
  Ok(build_song_from_files(&meta, &lyrics_raw))
}

/// Normalize `maxLinesPerSlide`: `None` -> `fallback`; else must be in `1..=20`.
///
/// # Errors
/// Returns `InvalidInput` with `maxLinesPerSlide must be an integer between 1 and 20.` when out
/// of range.
pub fn normalize_max_lines_per_slide(raw_value: Option<u32>, fallback: u32) -> AppResult<u32> {
  let Some(value) = raw_value else {
    return Ok(fallback);
  };
  if !(1..=20).contains(&value) {
    return Err(AppError::new(
      AppErrorCode::InvalidInput,
      "maxLinesPerSlide must be an integer between 1 and 20.",
    ));
  }
  Ok(value)
}

/// Import raw/pasted or dropped lyrics into a new canonical `songs/<slug>/` folder and update the
/// search index.
///
/// # Errors
/// Returns `InvalidInput` for empty lyrics or invalid `max_lines_per_slide`, `IoError` for write
/// failures, or any error propagated from `upsert_song_in_index`.
pub fn import_song(
  paths: &DataPaths,
  input: &ImportSongInput,
  default_max_lines: u32,
) -> AppResult<Song> {
  if js_trim(&input.lyrics_text).is_empty() {
    return Err(AppError::new(
      AppErrorCode::InvalidInput,
      "Lyrics text cannot be empty.",
    ));
  }

  let max_lines = normalize_max_lines_per_slide(input.max_lines_per_slide, default_max_lines)?;
  let options = ParseLyricsOptions {
    max_lines_per_slide: Some(max_lines),
    section_types: input.section_types.as_ref(),
    title_fallback: input.title_fallback.as_deref(),
  };
  let parsed = parse_lyrics_text(&input.lyrics_text, &options);

  let existing_slugs = list_existing_slugs(&paths.songs_dir)?;
  let slug = allocate_unique_slug(&parsed.title, &existing_slugs);
  let meta = SongMeta {
    schema_version: CURRENT_SONG_SCHEMA_VERSION,
    slug: slug.clone(),
    title: parsed.title,
    author: normalize_optional_string(parsed.author.as_deref()),
    key: normalize_optional_string(parsed.key.as_deref()),
    ccli: normalize_optional_string(parsed.ccli.as_deref()),
    copyright: normalize_optional_string(parsed.copyright.as_deref()),
    tags: Vec::new(),
    collections: Vec::new(),
    max_lines_per_slide: Some(max_lines),
    section_types: input.section_types.clone(),
    ..SongMeta::default()
  };

  let song_dir = paths.songs_dir.join(&slug);
  write_text_atomic(
    &song_dir.join("lyrics.txt"),
    &input.lyrics_text,
    SELF_WRITE_TTL,
  )?;
  write_json_atomic(&song_dir.join("song.json"), &meta, SELF_WRITE_TTL)?;

  let created = build_song_from_files(&meta, &input.lyrics_text);
  upsert_song_in_index(paths, &created)?;
  Ok(created)
}

/// Create a new canonical `songs/<slug>/` folder from a title and/or lyrics plus optional metadata
/// and tags, then update the search index.
///
/// # Errors
/// Returns `InvalidInput` when both title and lyrics are blank or `max_lines_per_slide` is out of
/// range, `IoError` for write failures, or any error propagated from `upsert_song_in_index`.
pub fn create_new_song(
  paths: &DataPaths,
  input: &CreateSongInput,
  default_max_lines: u32,
) -> AppResult<Song> {
  let explicit_title = input.title.as_deref().map(js_trim).unwrap_or("");
  let custom_lyrics = input.lyrics_text.as_deref().unwrap_or("");
  let has_lyrics = !js_trim(custom_lyrics).is_empty();
  if explicit_title.is_empty() && !has_lyrics {
    return Err(AppError::new(
      AppErrorCode::InvalidInput,
      "Song title or lyrics cannot be empty.",
    ));
  }

  let max_lines = normalize_max_lines_per_slide(input.max_lines_per_slide, default_max_lines)?;
  let lyrics_raw = if has_lyrics {
    custom_lyrics.to_string()
  } else {
    format!("Title: {explicit_title}\n\n[Verse 1]\n")
  };

  let options = ParseLyricsOptions {
    max_lines_per_slide: Some(max_lines),
    section_types: None,
    title_fallback: (!explicit_title.is_empty()).then_some(explicit_title),
  };
  let parsed = parse_lyrics_text(&lyrics_raw, &options);

  // Explicit form inputs override metadata headers parsed from pasted/dropped lyrics.
  let resolved_title = if explicit_title.is_empty() {
    parsed.title
  } else {
    explicit_title.to_string()
  };
  let author = normalize_optional_string(input.author.as_deref())
    .or_else(|| normalize_optional_string(parsed.author.as_deref()));
  let key = normalize_optional_string(input.key.as_deref())
    .or_else(|| normalize_optional_string(parsed.key.as_deref()));
  let ccli = normalize_optional_string(input.ccli.as_deref())
    .or_else(|| normalize_optional_string(parsed.ccli.as_deref()));
  let copyright = normalize_optional_string(input.copyright.as_deref())
    .or_else(|| normalize_optional_string(parsed.copyright.as_deref()));
  let tags = input
    .tags
    .as_deref()
    .map(normalize_tags)
    .unwrap_or_default();

  let existing_slugs = list_existing_slugs(&paths.songs_dir)?;
  let slug = allocate_unique_slug(&resolved_title, &existing_slugs);
  let meta = SongMeta {
    schema_version: CURRENT_SONG_SCHEMA_VERSION,
    slug: slug.clone(),
    title: resolved_title,
    author,
    key,
    ccli,
    copyright,
    tags,
    collections: Vec::new(),
    max_lines_per_slide: Some(max_lines),
    ..SongMeta::default()
  };

  let song_dir = paths.songs_dir.join(&slug);
  write_text_atomic(&song_dir.join("lyrics.txt"), &lyrics_raw, SELF_WRITE_TTL)?;
  write_json_atomic(&song_dir.join("song.json"), &meta, SELF_WRITE_TTL)?;

  let created = build_song_from_files(&meta, &lyrics_raw);
  upsert_song_in_index(paths, &created)?;
  Ok(created)
}

fn normalize_slide_background_map(
  raw: Option<&BTreeMap<String, BackgroundSpec>>,
) -> Option<BTreeMap<String, BackgroundSpec>> {
  let map = raw?;
  let mut normalized = BTreeMap::new();
  for (raw_key, spec) in map {
    let key = js_trim(raw_key);
    let trimmed_src = js_trim(&spec.src);
    if key.is_empty() || trimmed_src.is_empty() {
      continue;
    }
    normalized.insert(
      key.to_string(),
      BackgroundSpec {
        kind: spec.kind,
        src: trimmed_src.to_string(),
        fit: spec.fit,
        muted: spec.muted,
        loop_playback: spec.loop_playback,
      },
    );
  }
  (!normalized.is_empty()).then_some(normalized)
}

/// Update editable metadata properties (`title / author / ccli / key / copyright / tags / maxLinesPerSlide`)
/// in `songs/<slug>/song.json` while keeping the folder `slug` immutable across title renames.
///
/// # Errors
/// Returns `InvalidInput` for unsafe slugs, empty titles, or invalid `max_lines_per_slide`,
/// `NotFound` if the song does not exist, `CorruptData` for invalid stored metadata, or `IoError`
/// on read/write failures.
pub fn update_song_properties(
  paths: &DataPaths,
  input: &UpdateSongPropertiesInput,
) -> AppResult<Song> {
  let safe_slug = assert_safe_slug(&input.slug)?;
  let title = js_trim(&input.title);
  if title.is_empty() {
    return Err(AppError::new(
      AppErrorCode::InvalidInput,
      "Song title cannot be empty.",
    ));
  }

  let current = read_song(paths, &safe_slug)?;
  let max_lines = normalize_max_lines_per_slide(
    input.max_lines_per_slide,
    current.max_lines_per_slide.unwrap_or(2),
  )?;
  let author = normalize_optional_string(input.author.as_deref());
  let ccli = normalize_optional_string(input.ccli.as_deref());
  let key = normalize_optional_string(input.key.as_deref());
  let copyright = normalize_optional_string(input.copyright.as_deref());
  let tags = normalize_tags(&input.tags);

  let next_meta = SongMeta {
    schema_version: CURRENT_SONG_SCHEMA_VERSION,
    slug: current.slug,
    title: title.to_string(),
    author,
    ccli,
    key,
    copyright,
    transpose: current.transpose,
    capo: current.capo,
    tags,
    collections: current.collections,
    default_template: current.default_template,
    arrangement: current.arrangement,
    last_background: current.last_background,
    slide_backgrounds: current.slide_backgrounds,
    last_presented_at: current.last_presented_at,
    max_lines_per_slide: Some(max_lines),
    section_types: current.section_types,
  };

  let song_dir = paths.songs_dir.join(&next_meta.slug);
  let on_disk = dehydrate_song_meta(&next_meta, &paths.library_dir);
  write_json_atomic(&song_dir.join("song.json"), &on_disk, SELF_WRITE_TTL)?;
  let mut hydrated = on_disk;
  hydrate_song_meta(&mut hydrated, &paths.library_dir);
  let updated = build_song_from_files(&hydrated, &current.lyrics_raw);
  upsert_song_in_index(paths, &updated)?;
  Ok(updated)
}

/// Persist updated metadata and `lyricsRaw` for an existing song slug and update the search index.
///
/// # Errors
/// Returns `InvalidInput` for unsafe slugs, empty titles, or invalid `max_lines_per_slide`,
/// `IoError` on write failures, or any error propagated from `upsert_song_in_index`.
pub fn save_song(paths: &DataPaths, input: &SaveSongInput) -> AppResult<Song> {
  let safe_slug = assert_safe_slug(&input.slug)?;
  let title = js_trim(&input.meta.title);
  if title.is_empty() {
    return Err(AppError::new(
      AppErrorCode::InvalidInput,
      "Song title cannot be empty.",
    ));
  }

  let max_lines = normalize_max_lines_per_slide(input.meta.max_lines_per_slide, 2)?;
  let meta = SongMeta {
    schema_version: CURRENT_SONG_SCHEMA_VERSION,
    slug: safe_slug.clone(),
    title: title.to_string(),
    max_lines_per_slide: Some(max_lines),
    tags: input.meta.tags.clone(),
    collections: input.meta.collections.clone(),
    slide_backgrounds: normalize_slide_background_map(input.meta.slide_backgrounds.as_ref()),
    section_types: input.meta.section_types.clone(),
    ..input.meta.clone()
  };

  let song_dir = paths.songs_dir.join(&safe_slug);
  write_text_atomic(
    &song_dir.join("lyrics.txt"),
    &input.lyrics_raw,
    SELF_WRITE_TTL,
  )?;
  let on_disk = dehydrate_song_meta(&meta, &paths.library_dir);
  write_json_atomic(&song_dir.join("song.json"), &on_disk, SELF_WRITE_TTL)?;

  let mut hydrated = on_disk;
  hydrate_song_meta(&mut hydrated, &paths.library_dir);
  let updated = build_song_from_files(&hydrated, &input.lyrics_raw);
  upsert_song_in_index(paths, &updated)?;
  Ok(updated)
}

/// Duplicate an existing song to a new collision-free slug preserving metadata (without
/// `lastPresentedAt`) and `lyrics.txt`, then update the search index.
///
/// # Errors
/// Returns `InvalidInput` for unsafe slugs, `NotFound` if the source song does not exist,
/// `CorruptData` for invalid stored metadata, `IoError` on read/write failures, or any error
/// propagated from `upsert_song_in_index`.
pub fn duplicate_song(paths: &DataPaths, slug: &str) -> AppResult<Song> {
  let source = read_song(paths, slug)?;
  let existing_slugs = list_existing_slugs(&paths.songs_dir)?;
  let copy_slug = allocate_unique_slug(&source.title, &existing_slugs);

  let meta = SongMeta {
    schema_version: CURRENT_SONG_SCHEMA_VERSION,
    slug: copy_slug.clone(),
    title: source.title,
    author: source.author,
    ccli: source.ccli,
    key: source.key,
    copyright: source.copyright,
    transpose: source.transpose,
    capo: source.capo,
    tags: source.tags,
    collections: source.collections,
    default_template: source.default_template,
    arrangement: source.arrangement,
    last_background: source.last_background,
    slide_backgrounds: source.slide_backgrounds,
    last_presented_at: None,
    max_lines_per_slide: source.max_lines_per_slide,
    section_types: source.section_types,
  };

  let copy_dir = paths.songs_dir.join(&copy_slug);
  write_text_atomic(
    &copy_dir.join("lyrics.txt"),
    &source.lyrics_raw,
    SELF_WRITE_TTL,
  )?;
  let on_disk = dehydrate_song_meta(&meta, &paths.library_dir);
  write_json_atomic(&copy_dir.join("song.json"), &on_disk, SELF_WRITE_TTL)?;

  let mut hydrated = on_disk;
  hydrate_song_meta(&mut hydrated, &paths.library_dir);
  let duplicated = build_song_from_files(&hydrated, &source.lyrics_raw);
  upsert_song_in_index(paths, &duplicated)?;
  Ok(duplicated)
}

/// Delete the canonical song folder `songs/<slug>/` and remove its entry from the search index.
///
/// # Errors
/// Returns `InvalidInput` for unsafe slugs, `NotFound` if the folder does not exist, `IoError` on
/// filesystem failures, or any error propagated from `remove_search_item`.
pub fn delete_song(paths: &DataPaths, slug: &str) -> AppResult<()> {
  let safe_slug = assert_safe_slug(slug)?;
  let song_dir = paths.songs_dir.join(&safe_slug);

  if let Err(err) = fs::metadata(&song_dir) {
    if err.kind() == ErrorKind::NotFound {
      return Err(
        AppError::new(
          AppErrorCode::NotFound,
          format!("Song not found: \"{safe_slug}\"."),
        )
        .with_detail(err.to_string()),
      );
    }
    return Err(
      AppError::new(
        AppErrorCode::IoError,
        format!("Failed to inspect song folder: {}", song_dir.display()),
      )
      .with_detail(err.to_string()),
    );
  }

  fs::remove_dir_all(&song_dir).map_err(|err| {
    AppError::new(
      AppErrorCode::IoError,
      format!("Failed to delete song folder: {}", song_dir.display()),
    )
    .with_detail(err.to_string())
  })?;
  remove_search_item(paths, SearchItemKind::Song, &safe_slug)
}

/// React `patchSongMeta`: read the song, apply `patch` to its meta, write song.json, re-index.
///
/// # Errors
/// Returns `InvalidInput` for unsafe slugs, `NotFound` if the song does not exist, `CorruptData`
/// for invalid stored metadata, `IoError` on read/write failures, or any error propagated from
/// `upsert_song_in_index`.
pub fn patch_song_meta(
  paths: &DataPaths,
  slug: &str,
  patch: impl FnOnce(&mut SongMeta),
) -> AppResult<Song> {
  let safe_slug = assert_safe_slug(slug)?;
  let current = read_song(paths, &safe_slug)?;
  // lyrics_raw and sections are derived from lyrics.txt and must never be written into song.json.
  let mut next_meta = SongMeta {
    schema_version: CURRENT_SONG_SCHEMA_VERSION,
    slug: current.slug,
    title: current.title,
    author: current.author,
    ccli: current.ccli,
    key: current.key,
    copyright: current.copyright,
    transpose: current.transpose,
    capo: current.capo,
    tags: current.tags,
    collections: current.collections,
    default_template: current.default_template,
    arrangement: current.arrangement,
    last_background: current.last_background,
    slide_backgrounds: current.slide_backgrounds,
    last_presented_at: current.last_presented_at,
    max_lines_per_slide: current.max_lines_per_slide,
    section_types: current.section_types,
  };
  patch(&mut next_meta);
  next_meta.schema_version = CURRENT_SONG_SCHEMA_VERSION;

  let song_dir = paths.songs_dir.join(&next_meta.slug);
  let on_disk = dehydrate_song_meta(&next_meta, &paths.library_dir);
  write_json_atomic(&song_dir.join("song.json"), &on_disk, SELF_WRITE_TTL)?;
  let mut hydrated = on_disk;
  hydrate_song_meta(&mut hydrated, &paths.library_dir);
  let updated = build_song_from_files(&hydrated, &current.lyrics_raw);
  upsert_song_in_index(paths, &updated)?;
  Ok(updated)
}

/// Update and persist a single section label's assigned type inside `songs/<slug>/song.json`.
///
/// # Errors
/// Returns `InvalidInput` when `section_label` or `type_id` is empty after trimming or when
/// `slug` is unsafe, `NotFound` if the song does not exist, `CorruptData` for invalid stored
/// metadata, `IoError` on read/write failures, or any error propagated from `upsert_song_in_index`.
pub fn update_song_section_type(
  paths: &DataPaths,
  slug: &str,
  section_label: &str,
  type_id: &str,
) -> AppResult<Song> {
  let safe_label = js_trim(section_label);
  let safe_type = js_trim(type_id);
  if safe_label.is_empty() || safe_type.is_empty() {
    return Err(AppError::new(
      AppErrorCode::InvalidInput,
      "Section label and section type must be non-empty.",
    ));
  }

  let current = read_song(paths, slug)?;
  let mut next_section_types = current.section_types.unwrap_or_default();
  next_section_types.insert(safe_label.to_string(), safe_type.to_string());

  let next_meta = SongMeta {
    schema_version: CURRENT_SONG_SCHEMA_VERSION,
    slug: current.slug,
    title: current.title,
    author: current.author,
    ccli: current.ccli,
    key: current.key,
    copyright: current.copyright,
    transpose: current.transpose,
    capo: current.capo,
    tags: current.tags,
    collections: current.collections,
    default_template: current.default_template,
    arrangement: current.arrangement,
    last_background: current.last_background,
    slide_backgrounds: current.slide_backgrounds,
    last_presented_at: current.last_presented_at,
    max_lines_per_slide: current.max_lines_per_slide,
    section_types: Some(next_section_types),
  };

  let song_dir = paths.songs_dir.join(&next_meta.slug);
  let on_disk = dehydrate_song_meta(&next_meta, &paths.library_dir);
  write_json_atomic(&song_dir.join("song.json"), &on_disk, SELF_WRITE_TTL)?;
  let mut hydrated = on_disk;
  hydrate_song_meta(&mut hydrated, &paths.library_dir);
  let updated = build_song_from_files(&hydrated, &current.lyrics_raw);
  upsert_song_in_index(paths, &updated)?;
  Ok(updated)
}

/// Update or clear a song's custom playback `arrangement` sequence in `songs/<slug>/song.json`.
/// Passing `None` or an empty slice resets to the canonical `lyrics.txt` section order.
///
/// # Errors
/// Returns `InvalidInput` for unsafe slugs, `NotFound` if the song does not exist, `CorruptData`
/// for invalid stored metadata, `IoError` on read/write failures, or any error propagated from
/// `upsert_song_in_index`.
pub fn update_song_arrangement(
  paths: &DataPaths,
  slug: &str,
  arrangement: Option<&[String]>,
) -> AppResult<Song> {
  let cleaned: Vec<String> = arrangement
    .map(|entries| {
      entries
        .iter()
        .map(|entry| js_trim(entry))
        .filter(|entry| !entry.is_empty())
        .map(str::to_string)
        .collect()
    })
    .unwrap_or_default();
  let next_arrangement = (!cleaned.is_empty()).then_some(cleaned);
  patch_song_meta(paths, slug, |meta| {
    meta.arrangement = next_arrangement;
  })
}

/// Assign or clear a per-slide background (`"<section label>#<n>"` -> `BackgroundSpec`) in
/// `songs/<slug>/song.json`.
///
/// # Errors
/// Returns `InvalidInput` when `slide_key` is empty, `background.src` is empty, or `slug` is
/// unsafe; `NotFound` if the song does not exist; `CorruptData` for invalid stored metadata;
/// `IoError` on read/write failures; or any error propagated from `upsert_song_in_index`.
pub fn set_song_slide_background(
  paths: &DataPaths,
  slug: &str,
  slide_key: &str,
  background: Option<&BackgroundSpec>,
) -> AppResult<Song> {
  let trimmed_key = js_trim(slide_key);
  if trimmed_key.is_empty() {
    return Err(AppError::new(
      AppErrorCode::InvalidInput,
      "Slide background key cannot be empty.",
    ));
  }

  let safe_slug = assert_safe_slug(slug)?;
  let current = read_song(paths, &safe_slug)?;
  let mut next_map = current.slide_backgrounds.unwrap_or_default();

  match background {
    None => {
      next_map.remove(trimmed_key);
    }
    Some(spec) => {
      let trimmed_src = js_trim(&spec.src);
      if trimmed_src.is_empty() {
        return Err(AppError::new(
          AppErrorCode::InvalidInput,
          "Invalid slide background media spec.",
        ));
      }
      next_map.insert(
        trimmed_key.to_string(),
        BackgroundSpec {
          kind: spec.kind,
          src: trimmed_src.to_string(),
          fit: spec.fit,
          muted: spec.muted,
          loop_playback: spec.loop_playback,
        },
      );
    }
  }

  let next_backgrounds = (!next_map.is_empty()).then_some(next_map);
  patch_song_meta(paths, &safe_slug, |meta| {
    meta.slide_backgrounds = next_backgrounds;
  })
}

/// Record that `slug` just went live (`lastPresentedAt` = `format_iso_timestamp(now_ms)`).
///
/// # Errors
/// Returns `InvalidInput` for unsafe slugs, `NotFound` if the song does not exist, `CorruptData`
/// for invalid stored metadata, `IoError` on read/write failures, or any error propagated from
/// `upsert_song_in_index`.
pub fn mark_song_presented(paths: &DataPaths, slug: &str, now_ms: i64) -> AppResult<Song> {
  patch_song_meta(paths, slug, |meta| {
    meta.last_presented_at = Some(format_iso_timestamp(now_ms));
  })
}

/// Replace a song's collections (trimmed, empty dropped, case-insensitive duplicates removed).
///
/// # Errors
/// Returns `InvalidInput` for unsafe slugs, `NotFound` if the song does not exist, `CorruptData`
/// for invalid stored metadata, `IoError` on read/write failures, or any error propagated from
/// `upsert_song_in_index`.
pub fn set_song_collections(
  paths: &DataPaths,
  slug: &str,
  collections: &[String],
) -> AppResult<Song> {
  let normalized = normalize_tags(collections);
  patch_song_meta(paths, slug, |meta| {
    meta.collections = normalized;
  })
}
