//! presenting_services::bible_import -- Installs a Zefania, OSIS or USFX Bible as `bibles/<id>.sqlite` (M16).
//! Layer: services  Rank: 3  (imports bible, bible_xml, presenting_core, presenting_infra, rusqlite)
//! Invariant: the database is written beside its place and renamed when it is complete; an installed
//! Bible is never overwritten.

use std::collections::HashSet;
use std::fs;
use std::path::Path;

use presenting_core::bible::{BibleTranslationInfo, normalize_bible_lookup_token};
use presenting_core::slug::{UNTITLED_SLUG, allocate_unique_slug, slugify_ascii};
use presenting_core::{AppError, AppErrorCode, AppResult};
use presenting_infra::db::{BIBLE_DB_SCHEMA_VERSION, init_bible_database_schema};
use presenting_infra::error::{from_io, from_sqlite};
use presenting_infra::paths::DataPaths;
use rusqlite::{Connection, params};

use crate::bible::list_bible_translations;
use crate::bible_xml::{XmlBible, XmlBook, parse_bible_xml};

/// Largest file that is read, far above any real Bible.
const MAX_FILE_BYTES: u64 = 256 * 1024 * 1024;

/// Longest short name; the translation list of the Bible tab has room for no more.
const MAX_ABBREVIATION: usize = 12;

/// Part of the progress bar for reading the file; the rest is for writing the database.
const READ_PERCENT: u64 = 40;

/// `text` when it can be a short name as it is.
fn as_abbreviation(text: &str) -> Option<String> {
  let is_short = !text.is_empty() && text.chars().count() <= MAX_ABBREVIATION;
  (is_short && !text.contains(char::is_whitespace)).then(|| text.to_string())
}

/// Short name: the code in the file, the initials of its title ("King James Version 1769" ->
/// "KJV1769"), or the start of the file name.
fn abbreviation_of(bible: &XmlBible, stem: &str) -> String {
  let initials: String = bible
    .title
    .split(|c: char| !c.is_alphanumeric())
    .flat_map(|word| {
      let is_number = word.chars().all(|c| c.is_ascii_digit());
      word.chars().take(if is_number { 4 } else { 1 })
    })
    .collect();
  let initials = Some(initials.to_uppercase()).filter(|text| text.chars().count() > 1);
  as_abbreviation(&bible.identifier)
    .or_else(|| as_abbreviation(&initials?))
    .unwrap_or_else(|| stem.chars().take(MAX_ABBREVIATION).collect())
}

/// English aliases of `book`, without those that name another book in the language of this Bible.
fn aliases_of(book: &XmlBook, books: &[XmlBook]) -> String {
  let is_taken = |alias: &str| {
    let token = normalize_bible_lookup_token(alias);
    books.iter().any(|other| {
      other.id != book.id
        && [&other.name, &other.short_name]
          .iter()
          .any(|name| normalize_bible_lookup_token(name) == token)
    })
  };
  let aliases = book.aliases.split(',');
  let kept: Vec<&str> = aliases
    .filter(|alias| !alias.is_empty() && !is_taken(alias))
    .collect();
  kept.join(",")
}

/// Create the empty database at `path`.
fn create_schema(path: &Path) -> AppResult<()> {
  let conn = Connection::open(path)
    .map_err(|err| from_sqlite(&err, "Failed to create the Bible database."))?;
  init_bible_database_schema(&conn)
}

/// Fill the new database at `path`; `on_progress` gets the percentage of the verses written.
fn write_database(
  path: &Path,
  info: &BibleTranslationInfo,
  source: &str,
  books: &[XmlBook],
  on_progress: &mut dyn FnMut(u64),
) -> rusqlite::Result<()> {
  let mut conn = Connection::open(path)?;
  let tx = conn.transaction()?;
  {
    let version = BIBLE_DB_SCHEMA_VERSION.to_string();
    let mut add_meta = tx.prepare("INSERT INTO meta (key, value) VALUES (?1, ?2)")?;
    for (key, value) in [
      ("id", info.id.as_str()),
      ("name", &info.name),
      ("abbreviation", &info.abbreviation),
      ("language", &info.language),
      ("source", source),
      ("schemaVersion", &version),
    ] {
      add_meta.execute([key, value])?;
    }
    let mut add_book =
      tx.prepare("INSERT INTO books (id, name, short_name, aliases) VALUES (?1, ?2, ?3, ?4)")?;
    let mut add_verse =
      tx.prepare("INSERT INTO verses (book_id, chapter, verse, text) VALUES (?1, ?2, ?3, ?4)")?;
    let total: usize = books.iter().map(|book| book.verses.len()).sum();
    let mut written = 0_usize;
    for book in books {
      let aliases = aliases_of(book, books);
      add_book.execute(params![book.id, book.name, book.short_name, aliases])?;
      for ((chapter, verse), text) in &book.verses {
        add_verse.execute(params![book.id, chapter, verse, text])?;
      }
      written += book.verses.len();
      on_progress(u64::try_from(written * 100 / total.max(1)).unwrap_or(100));
    }
    tx.execute("INSERT INTO verses_fts (verses_fts) VALUES ('rebuild')", [])?;
  }
  tx.commit()?;
  conn.close().map_err(|(_, err)| err)
}

/// Install the Zefania, OSIS or USFX Bible in `file`; `on_progress` gets growing percentages up to 100.
///
/// # Errors
/// Returns `NotFound` or `IoError` when the file cannot be read, `InvalidInput` when it is not a whole
/// Bible in one of the formats or is installed already, and `IoError` when the database cannot be written.
///
/// # Side Effects
/// Creates the Bibles folder and `<id>.sqlite` in it.
pub fn import_bible_xml(
  paths: &DataPaths,
  file: &Path,
  on_progress: &mut dyn FnMut(u8),
) -> AppResult<BibleTranslationInfo> {
  let mut last = 0;
  let mut report = |percent: u64| {
    let percent = u8::try_from(percent.min(100)).unwrap_or(100);
    if percent > last {
      last = percent;
      on_progress(percent);
    }
  };

  let unreadable = |err: std::io::Error| from_io(&err, "Failed to read the Bible file.");
  if fs::metadata(file).map_err(unreadable)?.len() > MAX_FILE_BYTES {
    return Err(AppError::new(
      AppErrorCode::InvalidInput,
      "The file is too large for a Bible.",
    ));
  }
  let bytes = fs::read(file).map_err(unreadable)?;
  let bible = parse_bible_xml(&bytes, &mut |percent| report(percent * READ_PERCENT / 100))?;
  drop(bytes);

  let stem = file.file_stem().unwrap_or_default().to_string_lossy();
  let abbreviation = abbreviation_of(&bible, &stem);
  let name = if bible.title.is_empty() {
    stem.to_string()
  } else {
    bible.title
  };
  let slug = match slugify_ascii(&abbreviation) {
    slug if slug == UNTITLED_SLUG => "bible".to_string(),
    slug => slug,
  };
  let installed = list_bible_translations(paths)?;
  let is_same = |known: &BibleTranslationInfo| known.name == name && known.id.starts_with(&slug);
  if installed.iter().any(is_same) {
    return Err(AppError::new(
      AppErrorCode::InvalidInput,
      format!("\"{name}\" is already installed."),
    ));
  }

  fs::create_dir_all(&paths.bibles_dir)
    .map_err(|err| from_io(&err, "Failed to create Bibles folder."))?;
  // Every file counts, also one that is no valid Bible.
  let taken: HashSet<String> = fs::read_dir(&paths.bibles_dir)
    .map_err(|err| from_io(&err, "Failed to read Bibles folder."))?
    .flatten()
    .filter_map(|entry| {
      let name = entry.file_name().to_string_lossy().to_lowercase();
      name.strip_suffix(".sqlite").map(str::to_string)
    })
    .collect();
  let id = allocate_unique_slug(&slug, &taken);
  let info = BibleTranslationInfo {
    abbreviation: if id == slug {
      abbreviation
    } else {
      id.to_uppercase()
    },
    id,
    name,
    language: if bible.language.is_empty() {
      "und".to_string()
    } else {
      bible.language.to_lowercase()
    },
    book_count: u32::try_from(bible.books.len()).unwrap_or(u32::MAX),
  };

  let target = paths.bibles_dir.join(format!("{}.sqlite", info.id));
  let temp = target.with_extension(format!("sqlite.tmp.{}", std::process::id()));
  let _ = fs::remove_file(&temp); // left by a crash of a process with the same number
  let source = file.file_name().unwrap_or_default().to_string_lossy();
  let written = create_schema(&temp)
    .and_then(|()| {
      let mut on_write = |percent| report(READ_PERCENT + percent * (99 - READ_PERCENT) / 100);
      write_database(&temp, &info, &source, &bible.books, &mut on_write)
        .map_err(|err| from_sqlite(&err, "Failed to write the Bible database."))
    })
    .and_then(|()| {
      fs::rename(&temp, &target).map_err(|err| from_io(&err, "Failed to install the Bible."))
    });
  if let Err(err) = written {
    let _ = fs::remove_file(&temp);
    return Err(err);
  }
  report(100);
  Ok(info)
}
