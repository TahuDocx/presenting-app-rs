//! presenting_services::presentations -- Presentation folder list/read, normalization, and slug guard.
//! Layer: services  Rank: 2  (imports presenting_core, presenting_infra; never ui, remote-server, or app)
//! Invariant: Reads never mutate disk; slugs match `^[a-z0-9][a-z0-9-]*$` before path resolution;
//! corrupt presentation folders are flagged in `list_presentations` without failing.

use std::collections::HashSet;
use std::fs;
use std::io::ErrorKind;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use presenting_core::content::{Presentation, PresentationSummary, Section, Slide};
use presenting_core::js_text::js_trim;
use presenting_core::library_types::{
  CreatePresentationInput, PresentationListResult, SavePresentationInput,
};
use presenting_core::lyrics::{SongToDeckOptions, song_to_deck_item};
use presenting_core::migrate::migrate_json;
use presenting_core::portable_paths::{hydrate_media_ref_to_url, to_portable_media_ref};
use presenting_core::search::SearchItemKind;
use presenting_core::settings::SongEmptySlideMode;
use presenting_core::slug::allocate_unique_slug;
use presenting_core::{AppError, AppErrorCode, AppResult};
use presenting_infra::json::{SELF_WRITE_TTL, read_json, write_json_atomic};
use presenting_infra::logging::format_iso_timestamp;
use presenting_infra::paths::DataPaths;
use serde_json::{Map, Value, json};

use crate::search::{remove_search_item, upsert_presentation_in_index};
use crate::storage::read_song;

/// Current on-disk schema version for `presentation.json`.
pub const CURRENT_PRESENTATION_SCHEMA_VERSION: u32 = 1;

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

fn migrate_v0_to_v1(mut value: Value) -> AppResult<Value> {
  if let Some(obj) = value.as_object_mut() {
    for key in ["tags", "collections", "sections"] {
      if !obj.get(key).is_some_and(Value::is_array) {
        obj.insert(key.to_string(), json!([]));
      }
    }
  }
  Ok(value)
}

fn now_iso_timestamp() -> String {
  let millis = SystemTime::now()
    .duration_since(UNIX_EPOCH)
    .ok()
    .and_then(|d| i64::try_from(d.as_millis()).ok())
    .unwrap_or(0);
  format_iso_timestamp(millis)
}

fn non_empty_trimmed_field(obj: &Map<String, Value>, key: &str) -> Option<String> {
  obj
    .get(key)
    .and_then(Value::as_str)
    .map(js_trim)
    .filter(|s| !s.is_empty())
    .map(ToOwned::to_owned)
}

fn non_empty_field(obj: &Map<String, Value>, key: &str) -> Option<String> {
  obj
    .get(key)
    .and_then(Value::as_str)
    .filter(|s| !s.is_empty())
    .map(ToOwned::to_owned)
}

/// Validate a presentation slug against the safe slug pattern (`^[a-z0-9][a-z0-9-]*$`).
///
/// # Errors
/// Returns `InvalidInput` with message `Invalid presentation slug: "<slug>".` when the slug is
/// empty, contains path separators or `..`, or fails the safe slug pattern.
pub fn assert_safe_presentation_slug(slug: &str) -> AppResult<String> {
  let trimmed = js_trim(slug);
  if trimmed.is_empty()
    || trimmed.contains('/')
    || trimmed.contains('\\')
    || trimmed.contains("..")
    || !is_safe_slug_pattern(trimmed)
  {
    return Err(AppError::new(
      AppErrorCode::InvalidInput,
      format!("Invalid presentation slug: \"{slug}\"."),
    ));
  }
  Ok(trimmed.to_string())
}

/// Resolve canonical `presentations/<slug>/presentation.json` path after validating `slug`.
///
/// # Errors
/// Returns `InvalidInput` when `slug` fails `assert_safe_presentation_slug`.
pub fn resolve_presentation_file_path(paths: &DataPaths, slug: &str) -> AppResult<PathBuf> {
  let safe_slug = assert_safe_presentation_slug(slug)?;
  Ok(
    paths
      .presentations_dir
      .join(safe_slug)
      .join("presentation.json"),
  )
}

/// Trim, drop non-strings and empty strings, and case-insensitively deduplicate values.
#[must_use]
pub fn normalize_string_list(values: &[Value]) -> Vec<String> {
  let mut seen = HashSet::new();
  let mut out = Vec::new();
  for raw in values {
    let Some(s) = raw.as_str() else {
      continue;
    };
    let trimmed = js_trim(s);
    let key = trimmed.to_lowercase();
    if !trimmed.is_empty() && seen.insert(key) {
      out.push(trimmed.to_string());
    }
  }
  out
}

/// Normalize raw `sections` JSON into typed `Section` values, falling back to a single default section.
///
/// # Errors
/// Returns `CorruptData` (via `serde_json`) when a normalized slide JSON cannot deserialize into `Slide`.
pub fn normalize_sections(raw_sections: &Value, fallback_title: &str) -> AppResult<Vec<Section>> {
  let Some(sections) = raw_sections.as_array() else {
    return Ok(vec![Section {
      id: "sec-1".to_string(),
      label: "Slide 1".to_string(),
      section_type: "intro".to_string(),
      slides: vec![Slide {
        id: "slide-1".to_string(),
        lines: vec![fallback_title.to_string()],
        ..Slide::default()
      }],
    }]);
  };
  if sections.is_empty() {
    return Ok(vec![Section {
      id: "sec-1".to_string(),
      label: "Slide 1".to_string(),
      section_type: "intro".to_string(),
      slides: vec![Slide {
        id: "slide-1".to_string(),
        lines: vec![fallback_title.to_string()],
        ..Slide::default()
      }],
    }]);
  }

  let mut out = Vec::with_capacity(sections.len());
  for (sec_idx, section_val) in sections.iter().enumerate() {
    let i = sec_idx + 1;
    let obj = section_val.as_object();
    let id = obj
      .and_then(|m| non_empty_trimmed_field(m, "id"))
      .unwrap_or_else(|| format!("sec-{i}"));
    let label = obj
      .and_then(|m| non_empty_trimmed_field(m, "label"))
      .unwrap_or_else(|| format!("Slide {i}"));
    let section_type = obj
      .and_then(|m| non_empty_trimmed_field(m, "type"))
      .unwrap_or_else(|| "other".to_string());

    let raw_slides = obj.and_then(|m| m.get("slides")).and_then(Value::as_array);
    let slides = match raw_slides {
      Some(items) if !items.is_empty() => {
        let mut parsed_slides = Vec::with_capacity(items.len());
        for (slide_idx, slide_val) in items.iter().enumerate() {
          let j = slide_idx + 1;
          let mut slide_obj = slide_val.as_object().cloned().unwrap_or_default();
          let slide_id =
            non_empty_trimmed_field(&slide_obj, "id").unwrap_or_else(|| format!("slide-{i}-{j}"));
          let lines = slide_obj
            .get("lines")
            .and_then(Value::as_array)
            .map(|arr| {
              arr
                .iter()
                .map(|item| match item {
                  Value::String(s) => Value::String(s.clone()),
                  other => Value::String(other.to_string()),
                })
                .collect::<Vec<Value>>()
            })
            .unwrap_or_default();
          slide_obj.insert("id".to_string(), Value::String(slide_id));
          slide_obj.insert("lines".to_string(), Value::Array(lines));
          let slide: Slide = serde_json::from_value(Value::Object(slide_obj)).map_err(|err| {
            AppError::new(
              AppErrorCode::CorruptData,
              format!("Invalid slide in presentation section {i}, slide {j}."),
            )
            .with_detail(err.to_string())
          })?;
          parsed_slides.push(slide);
        }
        parsed_slides
      }
      _ => vec![Slide {
        id: format!("slide-{i}-1"),
        lines: Vec::new(),
        ..Slide::default()
      }],
    };

    out.push(Section {
      id,
      label,
      section_type,
      slides,
    });
  }
  Ok(out)
}

/// Return sub-folder names inside `paths.presentations_dir` (empty set if the folder is missing).
///
/// # Errors
/// Returns `IoError` when reading `paths.presentations_dir` fails for a reason other than `NotFound`.
pub fn list_existing_presentation_slugs(paths: &DataPaths) -> AppResult<HashSet<String>> {
  let entries = match fs::read_dir(&paths.presentations_dir) {
    Ok(entries) => entries,
    Err(err) if err.kind() == ErrorKind::NotFound => return Ok(HashSet::new()),
    Err(err) => {
      return Err(
        AppError::new(
          AppErrorCode::IoError,
          "Failed to read presentations directory.",
        )
        .with_detail(err.to_string()),
      );
    }
  };
  let mut slugs = HashSet::new();
  for entry in entries {
    let entry = entry.map_err(|err| {
      AppError::new(
        AppErrorCode::IoError,
        "Failed to read presentations directory entry.",
      )
      .with_detail(err.to_string())
    })?;
    let file_type = entry.file_type().map_err(|err| {
      AppError::new(
        AppErrorCode::IoError,
        "Failed to read presentations directory entry type.",
      )
      .with_detail(err.to_string())
    })?;
    if file_type.is_dir() {
      slugs.insert(entry.file_name().to_string_lossy().into_owned());
    }
  }
  Ok(slugs)
}

/// Convert a full `Presentation` into a `PresentationSummary` for list views.
#[must_use]
pub fn presentation_summary(deck: &Presentation) -> PresentationSummary {
  let slide_count_usize: usize = deck.sections.iter().map(|sec| sec.slides.len()).sum();
  let slide_count = u32::try_from(slide_count_usize).unwrap_or(u32::MAX);
  let first_slide = deck
    .sections
    .iter()
    .flat_map(|sec| sec.slides.iter())
    .next();
  let preview_lines = first_slide
    .filter(|slide| !slide.lines.is_empty())
    .map(|slide| slide.lines.iter().take(3).cloned().collect());
  PresentationSummary {
    slug: deck.slug.clone(),
    title: deck.title.clone(),
    tags: deck.tags.clone(),
    collections: deck.collections.clone(),
    slide_count,
    preview_lines,
    updated_at: deck.updated_at.clone(),
    last_presented_at: deck.last_presented_at.clone(),
    corrupt: None,
    error_message: None,
  }
}

/// List all presentations in `paths.presentations_dir`; corrupt decks are flagged and skipped cleanly.
///
/// # Errors
/// Returns `IoError` when reading `paths.presentations_dir` fails for a reason other than `NotFound`.
pub fn list_presentations(paths: &DataPaths) -> AppResult<PresentationListResult> {
  let entries = match fs::read_dir(&paths.presentations_dir) {
    Ok(entries) => entries,
    Err(err) if err.kind() == ErrorKind::NotFound => {
      return Ok(PresentationListResult {
        presentations: Vec::new(),
        corrupt_count: 0,
      });
    }
    Err(err) => {
      return Err(
        AppError::new(
          AppErrorCode::IoError,
          "Failed to read presentations directory.",
        )
        .with_detail(err.to_string()),
      );
    }
  };

  let mut summaries = Vec::new();
  let mut corrupt_count = 0_u32;

  for entry in entries {
    let entry = entry.map_err(|err| {
      AppError::new(
        AppErrorCode::IoError,
        "Failed to read presentations directory entry.",
      )
      .with_detail(err.to_string())
    })?;
    let file_type = entry.file_type().map_err(|err| {
      AppError::new(
        AppErrorCode::IoError,
        "Failed to read presentations directory entry type.",
      )
      .with_detail(err.to_string())
    })?;
    if !file_type.is_dir() {
      continue;
    }
    let slug = entry.file_name().to_string_lossy().into_owned();
    if !is_safe_slug_pattern(&slug) {
      continue;
    }
    match read_presentation(paths, &slug) {
      Ok(deck) => summaries.push(presentation_summary(&deck)),
      Err(err) => {
        corrupt_count += 1;
        summaries.push(PresentationSummary {
          slug: slug.clone(),
          title: slug,
          tags: Vec::new(),
          collections: Vec::new(),
          slide_count: 0,
          preview_lines: None,
          updated_at: format_iso_timestamp(0),
          last_presented_at: None,
          corrupt: Some(true),
          error_message: Some(err.message),
        });
      }
    }
  }

  summaries.sort_by(|a, b| {
    a.title
      .to_lowercase()
      .cmp(&b.title.to_lowercase())
      .then_with(|| a.title.cmp(&b.title))
  });
  Ok(PresentationListResult {
    presentations: summaries,
    corrupt_count,
  })
}

fn transform_section_media_refs(sections: &mut [Section], map_fn: impl Fn(&str) -> String) {
  for section in sections {
    for slide in &mut section.slides {
      if let Some(bg) = slide.background.as_mut() {
        bg.src = map_fn(&bg.src);
      }
      if let Some(elements) = slide.elements.as_mut() {
        for element in elements {
          if let Some(src) = element.src.as_deref() {
            element.src = Some(map_fn(src));
          }
        }
      }
    }
  }
}

fn hydrate_presentation_media(presentation: &mut Presentation, paths: &DataPaths) {
  let lib_str = paths.library_dir.to_string_lossy().into_owned();
  transform_section_media_refs(&mut presentation.sections, |src| {
    hydrate_media_ref_to_url(src, &lib_str)
  });
}

fn dehydrate_presentation_media(presentation: &Presentation, paths: &DataPaths) -> Presentation {
  let lib_str = paths.library_dir.to_string_lossy().into_owned();
  let mut out = presentation.clone();
  transform_section_media_refs(&mut out.sections, |src| {
    to_portable_media_ref(src, &lib_str)
  });
  out
}

/// Read and migrate a single presentation from `presentations/<slug>/presentation.json`.
///
/// # Errors
/// Returns `InvalidInput` for an unsafe slug, `NotFound` when the file is missing, `IoError` for
/// other read failures, `SchemaTooNew` for unsupported versions, or `CorruptData` for invalid JSON/data.
pub fn read_presentation(paths: &DataPaths, slug: &str) -> AppResult<Presentation> {
  let safe_slug = assert_safe_presentation_slug(slug)?;
  let file_path = resolve_presentation_file_path(paths, &safe_slug)?;
  let loaded = read_json::<Value, _>(&file_path, |value| {
    migrate_json(
      value,
      CURRENT_PRESENTATION_SCHEMA_VERSION,
      &[migrate_v0_to_v1],
    )
    .map(|(migrated, _)| migrated)
  })?;
  let raw_obj = loaded.data.as_object();
  let title = raw_obj
    .and_then(|m| non_empty_trimmed_field(m, "title"))
    .unwrap_or_else(|| safe_slug.clone());
  let now_iso = now_iso_timestamp();

  let tags = raw_obj
    .and_then(|m| m.get("tags"))
    .and_then(Value::as_array)
    .map(|arr| normalize_string_list(arr))
    .unwrap_or_default();
  let collections = raw_obj
    .and_then(|m| m.get("collections"))
    .and_then(Value::as_array)
    .map(|arr| normalize_string_list(arr))
    .unwrap_or_default();
  let default_template = raw_obj.and_then(|m| non_empty_trimmed_field(m, "defaultTemplate"));
  let sections = normalize_sections(
    raw_obj
      .and_then(|m| m.get("sections"))
      .unwrap_or(&Value::Null),
    &title,
  )?;
  let created_at = raw_obj
    .and_then(|m| non_empty_field(m, "createdAt"))
    .unwrap_or_else(|| now_iso.clone());
  let updated_at = raw_obj
    .and_then(|m| non_empty_field(m, "updatedAt"))
    .unwrap_or(now_iso);
  let last_presented_at = raw_obj.and_then(|m| non_empty_field(m, "lastPresentedAt"));

  let mut presentation = Presentation {
    schema_version: CURRENT_PRESENTATION_SCHEMA_VERSION,
    slug: safe_slug,
    title,
    tags,
    collections,
    default_template,
    sections,
    created_at,
    updated_at,
    last_presented_at,
  };
  hydrate_presentation_media(&mut presentation, paths);
  Ok(presentation)
}

fn trimmed_non_empty(raw: Option<&str>) -> Option<String> {
  raw
    .map(js_trim)
    .filter(|s| !s.is_empty())
    .map(ToOwned::to_owned)
}

fn require_presentation_title(raw: &str) -> AppResult<String> {
  let title = js_trim(raw);
  if title.is_empty() {
    return Err(AppError::new(
      AppErrorCode::InvalidInput,
      "Presentation title is required.",
    ));
  }
  Ok(title.to_string())
}

fn normalize_string_vec(values: &[String]) -> Vec<String> {
  let raw: Vec<Value> = values.iter().cloned().map(Value::String).collect();
  normalize_string_list(&raw)
}

/// Create a new canonical presentation under `presentations/<slug>/presentation.json`.
///
/// # Errors
/// Returns `InvalidInput` when the trimmed title is empty, `IoError` when writing fails, or
/// search-index errors from `upsert_presentation_in_index`.
pub fn create_presentation(
  paths: &DataPaths,
  input: &CreatePresentationInput,
) -> AppResult<Presentation> {
  let title = require_presentation_title(&input.title)?;
  let existing_slugs = list_existing_presentation_slugs(paths)?;
  let slug = allocate_unique_slug(&title, &existing_slugs);
  let now_iso = now_iso_timestamp();

  let sections = match input.slides.as_deref() {
    Some(slides) if !slides.is_empty() => slides
      .iter()
      .enumerate()
      .map(|(idx, slide)| {
        let mut lines = Vec::new();
        if let Some(slide_title) = trimmed_non_empty(slide.title.as_deref()) {
          lines.push(slide_title);
        }
        if let Some(body) = slide.body.as_deref()
          && !js_trim(body).is_empty()
        {
          for raw_line in body.split('\n') {
            let trimmed = js_trim(raw_line.strip_suffix('\r').unwrap_or(raw_line));
            if !trimmed.is_empty() {
              lines.push(trimmed.to_string());
            }
          }
        }
        Section {
          id: format!("sec-{}", idx + 1),
          label: trimmed_non_empty(slide.section_label.as_deref())
            .unwrap_or_else(|| format!("Slide {}", idx + 1)),
          section_type: if idx == 0 { "intro" } else { "other" }.to_string(),
          slides: vec![Slide {
            id: format!("slide-{}", idx + 1),
            lines: if lines.is_empty() {
              vec![title.clone()]
            } else {
              lines
            },
            ..Slide::default()
          }],
        }
      })
      .collect(),
    _ => vec![Section {
      id: "sec-1".to_string(),
      label: "Slide 1".to_string(),
      section_type: "intro".to_string(),
      slides: vec![Slide {
        id: "slide-1".to_string(),
        lines: vec![title.clone()],
        ..Slide::default()
      }],
    }],
  };

  let presentation = Presentation {
    schema_version: CURRENT_PRESENTATION_SCHEMA_VERSION,
    slug,
    title,
    tags: input
      .tags
      .as_deref()
      .map(normalize_string_vec)
      .unwrap_or_default(),
    collections: input
      .collections
      .as_deref()
      .map(normalize_string_vec)
      .unwrap_or_default(),
    default_template: trimmed_non_empty(input.default_template.as_deref()),
    sections,
    created_at: now_iso.clone(),
    updated_at: now_iso,
    last_presented_at: None,
  };

  let file_path = resolve_presentation_file_path(paths, &presentation.slug)?;
  let on_disk = dehydrate_presentation_media(&presentation, paths);
  write_json_atomic(&file_path, &on_disk, SELF_WRITE_TTL)?;
  let mut hydrated = on_disk;
  hydrate_presentation_media(&mut hydrated, paths);
  upsert_presentation_in_index(paths, &hydrated)?;
  Ok(hydrated)
}

/// Save edits to an existing presentation while keeping its folder `slug` immutable.
///
/// # Errors
/// Returns `InvalidInput` when `slug` is unsafe or the trimmed title is empty, `CorruptData` if
/// sections cannot be normalized, `IoError` when writing fails, or search-index errors.
pub fn save_presentation(
  paths: &DataPaths,
  input: &SavePresentationInput,
) -> AppResult<Presentation> {
  let safe_slug = assert_safe_presentation_slug(&input.slug)?;
  let title = require_presentation_title(&input.title)?;
  let existing = read_presentation(paths, &safe_slug).ok();
  let now_iso = now_iso_timestamp();
  let raw_sections = serde_json::to_value(&input.sections).map_err(|err| {
    AppError::new(
      AppErrorCode::CorruptData,
      "Failed to serialize presentation sections.",
    )
    .with_detail(err.to_string())
  })?;
  let sections = normalize_sections(&raw_sections, &title)?;

  let updated = Presentation {
    schema_version: CURRENT_PRESENTATION_SCHEMA_VERSION,
    slug: safe_slug.clone(),
    title,
    tags: normalize_string_vec(&input.tags),
    collections: normalize_string_vec(&input.collections),
    default_template: trimmed_non_empty(input.default_template.as_deref()),
    sections,
    created_at: existing
      .as_ref()
      .map_or_else(|| now_iso.clone(), |deck| deck.created_at.clone()),
    updated_at: now_iso,
    last_presented_at: existing.and_then(|deck| deck.last_presented_at),
  };

  let file_path = resolve_presentation_file_path(paths, &safe_slug)?;
  let on_disk = dehydrate_presentation_media(&updated, paths);
  write_json_atomic(&file_path, &on_disk, SELF_WRITE_TTL)?;
  let mut hydrated = on_disk;
  hydrate_presentation_media(&mut hydrated, paths);
  upsert_presentation_in_index(paths, &hydrated)?;
  Ok(hydrated)
}

/// Duplicate an existing presentation into a new unique slug with `(Copy)` title suffix.
///
/// # Errors
/// Returns read errors for the source deck, `IoError` when listing or writing fails, or
/// search-index errors from `upsert_presentation_in_index`.
pub fn duplicate_presentation(paths: &DataPaths, slug: &str) -> AppResult<Presentation> {
  let source = read_presentation(paths, slug)?;
  let existing_slugs = list_existing_presentation_slugs(paths)?;
  let copy_title = format!("{} (Copy)", source.title);
  let copy_slug = allocate_unique_slug(&copy_title, &existing_slugs);
  let now_iso = now_iso_timestamp();

  let copy = Presentation {
    slug: copy_slug,
    title: copy_title,
    created_at: now_iso.clone(),
    updated_at: now_iso,
    last_presented_at: None,
    ..source
  };

  let file_path = resolve_presentation_file_path(paths, &copy.slug)?;
  let on_disk = dehydrate_presentation_media(&copy, paths);
  write_json_atomic(&file_path, &on_disk, SELF_WRITE_TTL)?;
  let mut hydrated = on_disk;
  hydrate_presentation_media(&mut hydrated, paths);
  upsert_presentation_in_index(paths, &hydrated)?;
  Ok(hydrated)
}

/// Delete a presentation folder under `presentations/<slug>/` and remove it from search.
///
/// # Errors
/// Returns `InvalidInput` when `slug` is unsafe, `IoError` when removing the directory fails for
/// reasons other than `NotFound`, or search-index errors from `remove_search_item`.
pub fn delete_presentation(paths: &DataPaths, slug: &str) -> AppResult<()> {
  let safe_slug = assert_safe_presentation_slug(slug)?;
  let dir = paths.presentations_dir.join(&safe_slug);
  match fs::remove_dir_all(&dir) {
    Ok(()) => {}
    Err(err) if err.kind() == ErrorKind::NotFound => {}
    Err(err) => {
      return Err(
        AppError::new(
          AppErrorCode::IoError,
          "Failed to delete presentation directory.",
        )
        .with_detail(err.to_string()),
      );
    }
  }
  remove_search_item(paths, SearchItemKind::Presentation, &safe_slug)?;
  Ok(())
}

/// Update a presentation's collections list cleanly (trimmed, deduplicated).
///
/// # Errors
/// Returns read errors for the existing presentation or save errors from `save_presentation`.
pub fn set_presentation_collections(
  paths: &DataPaths,
  slug: &str,
  collections: &[String],
) -> AppResult<Presentation> {
  let existing = read_presentation(paths, slug)?;
  save_presentation(
    paths,
    &SavePresentationInput {
      slug: existing.slug,
      title: existing.title,
      tags: existing.tags,
      collections: collections.to_vec(),
      default_template: existing.default_template,
      sections: existing.sections,
    },
  )
}

/// Convert an existing song into an independent editable presentation deck.
///
/// # Errors
/// Returns read errors for the source song, `CorruptData` if sections fail to normalize, `IoError`
/// when listing or writing fails, or search-index errors from `upsert_presentation_in_index`.
pub fn convert_song_to_presentation(paths: &DataPaths, song_slug: &str) -> AppResult<Presentation> {
  let song = read_song(paths, song_slug)?;
  let deck = song_to_deck_item(
    &song,
    &SongToDeckOptions {
      empty_slide: Some(SongEmptySlideMode::None),
    },
  );
  let existing_slugs = list_existing_presentation_slugs(paths)?;
  let slug = allocate_unique_slug(&song.title, &existing_slugs);
  let now_iso = now_iso_timestamp();
  let raw_sections = serde_json::to_value(&deck.sections).map_err(|err| {
    AppError::new(
      AppErrorCode::CorruptData,
      "Failed to serialize presentation sections.",
    )
    .with_detail(err.to_string())
  })?;
  let sections = normalize_sections(&raw_sections, &song.title)?;

  let presentation = Presentation {
    schema_version: CURRENT_PRESENTATION_SCHEMA_VERSION,
    slug,
    title: song.title,
    tags: normalize_string_vec(&song.tags),
    collections: normalize_string_vec(&song.collections),
    default_template: trimmed_non_empty(song.default_template.as_deref()),
    sections,
    created_at: now_iso.clone(),
    updated_at: now_iso,
    last_presented_at: None,
  };

  let file_path = resolve_presentation_file_path(paths, &presentation.slug)?;
  let on_disk = dehydrate_presentation_media(&presentation, paths);
  write_json_atomic(&file_path, &on_disk, SELF_WRITE_TTL)?;
  let mut hydrated = on_disk;
  hydrate_presentation_media(&mut hydrated, paths);
  upsert_presentation_in_index(paths, &hydrated)?;
  Ok(hydrated)
}
