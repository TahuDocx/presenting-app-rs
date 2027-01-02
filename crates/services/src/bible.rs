//! presenting_services::bible -- Bundled Bible provisioning, translations, books, passages (React `services/bible.ts`) and text search (M16).
//! Layer: services  Rank: 2  (imports presenting_core, presenting_infra; never ui, remote-server, or app)
//! Invariant: Installed Bible files are never overwritten; a translation id is always a safe lowercase file stem.

use std::collections::HashMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use presenting_core::bible::{
  BIBLE_SEARCH_LIMIT, BibleBook, BibleLookupResult, BibleSearchResult, BibleTranslationInfo,
  BibleVerse, parse_reference,
};
use presenting_core::js_text::js_trim;
use presenting_core::search::build_fts_match_query;
use presenting_core::{AppError, AppErrorCode, AppResult};
use presenting_infra::db::{open_database_readonly, validate_bible_database};
use presenting_infra::error::from_sqlite;
use presenting_infra::paths::DataPaths;

/// Books-table SQL, identical to React `readBooksFromOpenDb`.
const BOOKS_SQL: &str = "
  SELECT
    b.id AS id,
    b.name AS name,
    b.short_name AS shortName,
    b.aliases AS aliases,
    COALESCE(MAX(v.chapter), 1) AS chapterCount
  FROM books b
  LEFT JOIN verses v ON v.book_id = b.id
  GROUP BY b.id
  ORDER BY b.id ASC";

/// True when `id` matches `^[a-z0-9][a-z0-9_-]*$`.
fn is_safe_id(id: &str) -> bool {
  let mut chars = id.chars();
  matches!(chars.next(), Some(first) if first.is_ascii_lowercase() || first.is_ascii_digit())
    && chars.all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '_' || ch == '-')
}

/// Lowercased trimmed id matching `^[a-z0-9][a-z0-9_-]*$`, else InvalidInput `Invalid Bible translation id: "<id>".`
///
/// # Errors
/// Returns `InvalidInput` when the id is empty, contains a path separator or `..`, or breaks the pattern.
pub fn assert_safe_translation_id(translation_id: &str) -> AppResult<String> {
  let trimmed = js_trim(translation_id).to_lowercase();
  if trimmed.is_empty()
    || trimmed.contains('/')
    || trimmed.contains('\\')
    || trimmed.contains("..")
    || !is_safe_id(&trimmed)
  {
    return Err(AppError::new(
      AppErrorCode::InvalidInput,
      format!("Invalid Bible translation id: \"{translation_id}\"."),
    ));
  }
  Ok(trimmed)
}

/// Path of the installed database for `translation_id` inside the Bibles folder.
///
/// # Errors
/// Returns `InvalidInput` when the translation id is not safe.
pub fn resolve_bible_db_path(paths: &DataPaths, translation_id: &str) -> AppResult<PathBuf> {
  let safe_id = assert_safe_translation_id(translation_id)?;
  Ok(paths.bibles_dir.join(format!("{safe_id}.sqlite")))
}

/// Names of the files copied this time (missing bundled dir -> empty).
///
/// # Errors
/// Returns `IoError` when the bundled folder cannot be read, or a copy into the Bibles folder fails.
///
/// # Side Effects
/// Creates the Bibles folder and copies each missing `.sqlite` file via a temp file and rename.
pub fn ensure_bundled_bibles(
  paths: &DataPaths,
  bundled_bibles_dir: &Path,
) -> AppResult<Vec<String>> {
  let entries = match fs::read_dir(bundled_bibles_dir) {
    Ok(entries) => entries,
    Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
    Err(err) => {
      return Err(
        AppError::new(
          AppErrorCode::IoError,
          format!(
            "Failed to read bundled Bibles directory: {}",
            bundled_bibles_dir.display()
          ),
        )
        .with_detail(err.to_string()),
      );
    }
  };

  let mut names = Vec::new();
  for entry in entries {
    let entry = entry.map_err(|err| {
      AppError::new(
        AppErrorCode::IoError,
        "Failed to read bundled Bibles entry.",
      )
      .with_detail(err.to_string())
    })?;
    let name = entry.file_name().to_string_lossy().into_owned();
    let is_file = entry.file_type().is_ok_and(|t| t.is_file());
    if is_file && name.to_lowercase().ends_with(".sqlite") {
      names.push(name);
    }
  }
  if names.is_empty() {
    return Ok(Vec::new());
  }

  fs::create_dir_all(&paths.bibles_dir).map_err(|err| {
    AppError::new(AppErrorCode::IoError, "Failed to create Bibles folder.")
      .with_detail(err.to_string())
  })?;

  let stamp = SystemTime::now()
    .duration_since(UNIX_EPOCH)
    .map(|d| d.as_millis())
    .unwrap_or(0);
  let mut copied = Vec::new();
  for name in names {
    let source = bundled_bibles_dir.join(&name);
    let dest = paths.bibles_dir.join(&name);

    match fs::metadata(&dest) {
      Ok(_) => continue,
      Err(err) if err.kind() == io::ErrorKind::NotFound => {}
      Err(err) => {
        return Err(
          AppError::new(
            AppErrorCode::IoError,
            format!("Failed to inspect Bible destination: {}", dest.display()),
          )
          .with_detail(err.to_string()),
        );
      }
    }

    let temp = dest.with_file_name(format!("{name}.tmp.{}.{stamp}", std::process::id()));
    if let Err(err) = fs::copy(&source, &temp).and_then(|_| fs::rename(&temp, &dest)) {
      let _ = fs::remove_file(&temp);
      return Err(
        AppError::new(
          AppErrorCode::IoError,
          format!("Failed to provision bundled Bible \"{name}\"."),
        )
        .with_detail(err.to_string()),
      );
    }
    copied.push(name);
  }
  Ok(copied)
}

/// Trimmed, non-empty meta value for `key`.
fn meta_value(meta: &HashMap<String, String>, key: &str) -> Option<String> {
  meta
    .get(key)
    .map(|value| js_trim(value))
    .filter(|value| !value.is_empty())
    .map(str::to_string)
}

/// Read the `meta` rows and the book count of one database; any failure is returned to the caller.
fn read_meta_and_book_count(db_path: &Path) -> AppResult<(HashMap<String, String>, i64)> {
  let conn = open_database_readonly(db_path)?;
  validate_bible_database(&conn)?;
  let meta: HashMap<String, String> = conn
    .prepare("SELECT key, value FROM meta")
    .and_then(|mut stmt| {
      stmt
        .query_map([], |row| {
          Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })?
        .collect::<Result<HashMap<_, _>, _>>()
    })
    .map_err(|err| from_sqlite(&err, "Failed to read Bible metadata."))?;
  let count: i64 = conn
    .query_row("SELECT COUNT(*) FROM books", [], |row| row.get(0))
    .map_err(|err| from_sqlite(&err, "Failed to count Bible books."))?;
  Ok((meta, count))
}

/// Installed valid translations, kjv first, then web, then by name; corrupt files are skipped.
///
/// # Errors
/// Returns `IoError` when the Bibles folder exists but cannot be read.
pub fn list_bible_translations(paths: &DataPaths) -> AppResult<Vec<BibleTranslationInfo>> {
  let entries = match fs::read_dir(&paths.bibles_dir) {
    Ok(entries) => entries,
    Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
    Err(err) => {
      return Err(
        AppError::new(
          AppErrorCode::IoError,
          format!(
            "Failed to read Bibles folder: {}",
            paths.bibles_dir.display()
          ),
        )
        .with_detail(err.to_string()),
      );
    }
  };

  let mut translations = Vec::new();
  for entry in entries.flatten() {
    let name = entry.file_name().to_string_lossy().into_owned();
    let is_file = entry.file_type().is_ok_and(|t| t.is_file());
    if !is_file || !name.to_lowercase().ends_with(".sqlite") {
      continue;
    }
    let raw_id = name[..name.len() - ".sqlite".len()].to_lowercase();
    if !is_safe_id(&raw_id) {
      continue;
    }

    // Corrupt or incompatible files are skipped so the valid Bibles still load.
    let Ok((meta, book_count)) = read_meta_and_book_count(&paths.bibles_dir.join(&name)) else {
      continue;
    };
    let book_count = u32::try_from(book_count).unwrap_or(0);
    if book_count == 0 {
      continue;
    }

    let abbreviation = meta_value(&meta, "abbreviation").unwrap_or_else(|| raw_id.to_uppercase());
    let name = meta_value(&meta, "name").unwrap_or_else(|| abbreviation.clone());
    let language = meta_value(&meta, "language").unwrap_or_else(|| "en".to_string());
    translations.push(BibleTranslationInfo {
      id: raw_id,
      name,
      abbreviation,
      language,
      book_count,
    });
  }

  let priority = |id: &str| match id {
    "kjv" => 0,
    "web" => 1,
    _ => 2,
  };
  translations.sort_by(|a, b| {
    priority(&a.id)
      .cmp(&priority(&b.id))
      .then_with(|| a.name.cmp(&b.name))
  });
  Ok(translations)
}

/// Books of an open, validated database (React `readBooksFromOpenDb`).
///
/// # Errors
/// Returns `CorruptData` or `IoError` when the books cannot be read.
pub fn read_books(conn: &rusqlite::Connection) -> AppResult<Vec<BibleBook>> {
  let rows = conn
    .prepare(BOOKS_SQL)
    .and_then(|mut stmt| {
      stmt
        .query_map([], |row| {
          Ok((
            row.get::<_, i64>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, String>(2)?,
            row.get::<_, String>(3)?,
            row.get::<_, i64>(4)?,
          ))
        })?
        .collect::<Result<Vec<_>, _>>()
    })
    .map_err(|err| from_sqlite(&err, "Failed to read Bible books."))?;

  let mut books = Vec::with_capacity(rows.len());
  for (id, name, short_name, aliases, chapter_count) in rows {
    let out_of_range =
      || AppError::new(AppErrorCode::CorruptData, "Bible book row is out of range.");
    books.push(BibleBook {
      id: u32::try_from(id).map_err(|_| out_of_range())?,
      name,
      short_name,
      aliases: aliases
        .split(',')
        .map(js_trim)
        .filter(|item| !item.is_empty())
        .map(str::to_string)
        .collect(),
      chapter_count: u32::try_from(chapter_count).map_err(|_| out_of_range())?,
    });
  }
  Ok(books)
}

/// Books of an installed translation, in id order.
///
/// # Errors
/// Returns `InvalidInput` for an unsafe id, `NotFound` when the translation is not installed, or `CorruptData` when it is invalid.
pub fn get_bible_books(paths: &DataPaths, translation_id: &str) -> AppResult<Vec<BibleBook>> {
  let db_path = resolve_bible_db_path(paths, translation_id)?;
  let conn = open_database_readonly(&db_path)?;
  validate_bible_database(&conn)?;
  read_books(&conn)
}

/// Chapter verses SQL, identical to React `getBibleChapter` and the whole-chapter branch of lookup.
const CHAPTER_VERSES_SQL: &str = "
  SELECT
    v.book_id AS bookId,
    b.name AS bookName,
    v.chapter AS chapter,
    v.verse AS verse,
    v.text AS text
  FROM verses v
  JOIN books b ON b.id = v.book_id
  WHERE v.book_id = ?1 AND v.chapter = ?2
  ORDER BY v.verse ASC";

/// Verse-range SQL, identical to React `lookupBibleReference` for a partial reference.
const RANGE_VERSES_SQL: &str = "
  SELECT
    v.book_id AS bookId,
    b.name AS bookName,
    v.chapter AS chapter,
    v.verse AS verse,
    v.text AS text
  FROM verses v
  JOIN books b ON b.id = v.book_id
  WHERE v.book_id = ?1 AND v.chapter = ?2 AND v.verse BETWEEN ?3 AND ?4
  ORDER BY v.verse ASC";

/// Text search, closest match first (FTS5 `bm25`: rare words and short verses count more).
const SEARCH_VERSES_SQL: &str = "
  SELECT
    v.book_id AS bookId,
    b.name AS bookName,
    v.chapter AS chapter,
    v.verse AS verse,
    v.text AS text
  FROM verses_fts f
  JOIN verses v ON v.id = f.rowid
  JOIN books b ON b.id = v.book_id
  WHERE verses_fts MATCH ?1
  ORDER BY f.rank, v.id
  LIMIT ?2";

/// Maps one verse row (columns: bookId, bookName, chapter, verse, text).
fn verse_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<BibleVerse> {
  let book_id: i64 = row.get(0)?;
  let chapter: i64 = row.get(2)?;
  let verse: i64 = row.get(3)?;
  Ok(BibleVerse {
    book_id: u32::try_from(book_id)
      .map_err(|_| rusqlite::Error::IntegralValueOutOfRange(0, book_id))?,
    book_name: row.get(1)?,
    chapter: u32::try_from(chapter)
      .map_err(|_| rusqlite::Error::IntegralValueOutOfRange(2, chapter))?,
    verse: u32::try_from(verse).map_err(|_| rusqlite::Error::IntegralValueOutOfRange(3, verse))?,
    text: row.get(4)?,
  })
}

/// Runs a verse query with bound parameters and maps every row.
///
/// # Errors
/// Returns `CorruptData` or `IoError` when the query or a row cannot be read.
fn query_verses(
  conn: &rusqlite::Connection,
  sql: &str,
  params: &[&dyn rusqlite::ToSql],
) -> AppResult<Vec<BibleVerse>> {
  conn
    .prepare(sql)
    .and_then(|mut stmt| {
      stmt
        .query_map(params, verse_from_row)?
        .collect::<Result<Vec<_>, _>>()
    })
    .map_err(|err| from_sqlite(&err, "Failed to read Bible verses."))
}

/// Verses of one chapter, ordered by verse number (React `getBibleChapter`).
///
/// # Errors
/// Returns `InvalidInput` when the book id or chapter is below 1, plus the errors of opening the translation.
pub fn get_bible_chapter(
  paths: &DataPaths,
  translation_id: &str,
  book_id: u32,
  chapter: u32,
) -> AppResult<Vec<BibleVerse>> {
  if book_id < 1 || chapter < 1 {
    return Err(AppError::new(
      AppErrorCode::InvalidInput,
      "Bible book id and chapter must be positive integers.",
    ));
  }
  let db_path = resolve_bible_db_path(paths, translation_id)?;
  let conn = open_database_readonly(&db_path)?;
  validate_bible_database(&conn)?;
  let book = i64::from(book_id);
  let chapter = i64::from(chapter);
  query_verses(&conn, CHAPTER_VERSES_SQL, &[&book, &chapter])
}

/// Verses of a translation that contain every word of `query`; case, accents and punctuation do not
/// matter, and a word also finds longer ones that start with it.
///
/// # Errors
/// Returns `InvalidInput` for an unsafe id, `NotFound` when the translation is not installed, or
/// `CorruptData` / `IoError` when it cannot be searched.
pub fn search_bible(
  paths: &DataPaths,
  translation_id: &str,
  query: &str,
) -> AppResult<BibleSearchResult> {
  let db_path = resolve_bible_db_path(paths, translation_id)?;
  let conn = open_database_readonly(&db_path)?;
  validate_bible_database(&conn)?;
  // SQLite would end the text at a NUL, in the middle of a quoted word.
  let Some(words) = build_fts_match_query(&query.replace('\0', " ")) else {
    return Ok(BibleSearchResult::default());
  };
  let total: i64 = conn
    .query_row(
      "SELECT COUNT(*) FROM verses_fts WHERE verses_fts MATCH ?1",
      [&words],
      |row| row.get(0),
    )
    .map_err(|err| from_sqlite(&err, "Failed to search the Bible."))?;
  let limit = i64::try_from(BIBLE_SEARCH_LIMIT).unwrap_or(i64::MAX);
  Ok(BibleSearchResult {
    total: u32::try_from(total).unwrap_or(u32::MAX),
    verses: query_verses(&conn, SEARCH_VERSES_SQL, &[&words, &limit])?,
  })
}

/// Resolve a typed reference against a translation and fetch its verses (React `lookupBibleReference`).
///
/// # Errors
/// Returns `InvalidInput` for an unsafe id, `NotFound` when the reference is not recognized or has no verses.
pub fn lookup_bible_reference(
  paths: &DataPaths,
  translation_id: &str,
  reference_query: &str,
) -> AppResult<BibleLookupResult> {
  let safe_id = assert_safe_translation_id(translation_id)?;
  let db_path = resolve_bible_db_path(paths, &safe_id)?;
  let conn = open_database_readonly(&db_path)?;
  validate_bible_database(&conn)?;

  let abbreviation = conn
    .query_row(
      "SELECT value FROM meta WHERE key = 'abbreviation'",
      [],
      |row| row.get::<_, String>(0),
    )
    .ok()
    .map(|value| js_trim(&value).to_string())
    .filter(|value| !value.is_empty())
    .unwrap_or_else(|| safe_id.to_uppercase());

  let books = read_books(&conn)?;
  let reference = parse_reference(reference_query, &books).ok_or_else(|| {
    AppError::new(
      AppErrorCode::NotFound,
      format!("Bible reference not recognized: \"{reference_query}\"."),
    )
  })?;

  let book = i64::from(reference.book_id);
  let chapter = i64::from(reference.chapter);
  let verses = if reference.whole_chapter {
    query_verses(&conn, CHAPTER_VERSES_SQL, &[&book, &chapter])?
  } else {
    let start = i64::from(reference.verse_start);
    let end = i64::from(reference.verse_end.unwrap_or(reference.verse_start));
    query_verses(&conn, RANGE_VERSES_SQL, &[&book, &chapter, &start, &end])?
  };

  if verses.is_empty() {
    return Err(AppError::new(
      AppErrorCode::NotFound,
      format!(
        "No verses found for \"{}\" in {abbreviation}.",
        reference.normalized_ref
      ),
    ));
  }

  Ok(BibleLookupResult {
    translation_id: safe_id,
    translation_abbreviation: abbreviation,
    reference,
    verses,
  })
}
