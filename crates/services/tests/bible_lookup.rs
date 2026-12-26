#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::Path;

use presenting_core::AppErrorCode;
use presenting_infra::db::open_database_readonly;
use presenting_infra::paths::resolve_data_paths;
use presenting_services::bible::{
  ensure_bundled_bibles, get_bible_chapter, lookup_bible_reference,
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
fn bible_db_lookup_chapter_and_ranges() {
  let dir = tempfile::tempdir().unwrap();
  let paths = resolve_data_paths(dir.path(), None).unwrap();
  ensure_bundled_bibles(&paths, &bundled_dir()).unwrap();

  let chapter = get_bible_chapter(&paths, "kjv", 43, 3).unwrap();
  assert!(chapter.len() >= 36);
  let verse_16 = chapter.iter().find(|v| v.verse == 16).unwrap();
  assert!(verse_16.text.contains("For God so loved the world"));

  let kjv_lookup = lookup_bible_reference(&paths, "kjv", "Judges 6:12").unwrap();
  assert_eq!(kjv_lookup.verses.len(), 1);
  assert_eq!(kjv_lookup.verses[0].book_name, "Judges");

  let web_lookup = lookup_bible_reference(&paths, "web", "John 3:16-18").unwrap();
  assert_eq!(web_lookup.translation_abbreviation, "WEB");
  assert_eq!(web_lookup.verses.len(), 3);
  assert!(
    web_lookup.verses[0]
      .text
      .contains("For God so loved the world")
  );

  for id in ["kjv", "web"] {
    let conn = open_database_readonly(&paths.bibles_dir.join(format!("{id}.sqlite"))).unwrap();
    let hits: i64 = conn
      .query_row(
        "SELECT COUNT(*) FROM verses_fts WHERE verses_fts MATCH ?1",
        ["everlasting"],
        |row| row.get(0),
      )
      .unwrap();
    assert!(hits > 10, "{id}: {hits} FTS hits");
  }
}

#[test]
fn bible_db_lookup_whole_chapter_and_errors() {
  let dir = tempfile::tempdir().unwrap();
  let paths = resolve_data_paths(dir.path(), None).unwrap();
  ensure_bundled_bibles(&paths, &bundled_dir()).unwrap();

  let psalm = lookup_bible_reference(&paths, "kjv", "Psalm 23").unwrap();
  assert!(psalm.reference.whole_chapter);
  assert_eq!(psalm.verses.len(), 6);
  assert_eq!(psalm.translation_id, "kjv");

  let unknown = lookup_bible_reference(&paths, "kjv", "Nowhere 1:1").unwrap_err();
  assert_eq!(unknown.code, AppErrorCode::NotFound);
  assert_eq!(
    unknown.message,
    "Bible reference not recognized: \"Nowhere 1:1\"."
  );

  let no_verses = lookup_bible_reference(&paths, "kjv", "Jude 1:99").unwrap_err();
  assert_eq!(no_verses.code, AppErrorCode::NotFound);
  assert_eq!(
    no_verses.message,
    "No verses found for \"Jude 1:99\" in KJV."
  );

  let bad_chapter = get_bible_chapter(&paths, "kjv", 0, 1).unwrap_err();
  assert_eq!(bad_chapter.code, AppErrorCode::InvalidInput);
  assert_eq!(
    bad_chapter.message,
    "Bible book id and chapter must be positive integers."
  );
}
