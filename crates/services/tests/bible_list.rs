#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;
use std::path::Path;

use presenting_core::AppErrorCode;
use presenting_infra::paths::resolve_data_paths;
use presenting_services::bible::{
  assert_safe_translation_id, ensure_bundled_bibles, get_bible_books, list_bible_translations,
};

const BUNDLED_RELATIVE: &str = "../../../presenting-app/resources/bibles";

fn bundled_dir() -> std::path::PathBuf {
  let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join(BUNDLED_RELATIVE);
  assert!(
    dir.exists(),
    "React bundled Bibles missing: {}",
    dir.display()
  );
  dir
}

#[test]
fn bible_db_list_copies_once() {
  let dir = tempfile::tempdir().unwrap();
  let paths = resolve_data_paths(dir.path(), None).unwrap();
  let bundled = bundled_dir();

  let mut first = ensure_bundled_bibles(&paths, &bundled).unwrap();
  first.sort();
  assert_eq!(first, vec!["kjv.sqlite", "web.sqlite"]);

  let kjv_dest = paths.bibles_dir.join("kjv.sqlite");
  let web_dest = paths.bibles_dir.join("web.sqlite");
  assert!(fs::metadata(&kjv_dest).unwrap().len() > 100_000);
  assert!(fs::metadata(&web_dest).unwrap().len() > 100_000);

  // A second startup must never overwrite an existing file.
  fs::write(&web_dest, "sentinel-keep").unwrap();
  let second = ensure_bundled_bibles(&paths, &bundled).unwrap();
  assert!(second.is_empty());
  assert_eq!(fs::read_to_string(&web_dest).unwrap(), "sentinel-keep");

  // A missing bundled folder is not an error.
  let missing = dir.path().join("no-such-bibles");
  assert!(ensure_bundled_bibles(&paths, &missing).unwrap().is_empty());
}

#[test]
fn bible_db_list_translations_and_books() {
  let dir = tempfile::tempdir().unwrap();
  let paths = resolve_data_paths(dir.path(), None).unwrap();
  ensure_bundled_bibles(&paths, &bundled_dir()).unwrap();
  fs::write(paths.bibles_dir.join("broken.sqlite"), "not-a-sqlite-db").unwrap();
  fs::write(paths.bibles_dir.join("Bad Name.sqlite"), "anything").unwrap();

  let translations = list_bible_translations(&paths).unwrap();
  let ids: Vec<&str> = translations.iter().map(|t| t.id.as_str()).collect();
  assert_eq!(ids, vec!["kjv", "web"]);
  assert_eq!(translations[0].abbreviation, "KJV");
  assert_eq!(translations[0].book_count, 66);
  assert_eq!(translations[1].abbreviation, "WEB");
  assert_eq!(translations[1].book_count, 66);

  let books = get_bible_books(&paths, "kjv").unwrap();
  assert_eq!(books.len(), 66);
  let judges = books.iter().find(|b| b.name == "Judges").unwrap();
  assert_eq!(judges.id, 7);
  let jude = books.iter().find(|b| b.name == "Jude").unwrap();
  assert_eq!(jude.id, 65);
  let john = books.iter().find(|b| b.name == "John").unwrap();
  assert_eq!(john.chapter_count, 21);
  for book in &books {
    for alias in &book.aliases {
      assert!(!alias.is_empty());
      assert_eq!(alias.trim(), alias);
    }
  }
}

#[test]
fn bible_db_list_guards() {
  let dir = tempfile::tempdir().unwrap();
  let paths = resolve_data_paths(dir.path(), None).unwrap();

  let escape = get_bible_books(&paths, "../escape").unwrap_err();
  assert_eq!(escape.code, AppErrorCode::InvalidInput);

  let nope = get_bible_books(&paths, "nope").unwrap_err();
  assert_eq!(nope.code, AppErrorCode::NotFound);

  assert_eq!(assert_safe_translation_id(" KJV ").unwrap(), "kjv");
}
