//! Text search in the bundled Bibles (M16): ranking, folding and harmless input.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::Path;

use presenting_core::AppErrorCode;
use presenting_core::bible::{BIBLE_SEARCH_LIMIT, BibleSearchResult};
use presenting_infra::paths::{DataPaths, resolve_data_paths};
use presenting_services::bible::{ensure_bundled_bibles, search_bible};

fn library() -> (tempfile::TempDir, DataPaths) {
  let dir = tempfile::tempdir().unwrap();
  let paths = resolve_data_paths(dir.path(), None).unwrap();
  let bundled = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../resources/bibles");
  assert_eq!(ensure_bundled_bibles(&paths, &bundled).unwrap().len(), 2);
  (dir, paths)
}

fn first(found: &BibleSearchResult) -> (String, u32, u32) {
  let verse = &found.verses[0];
  (verse.book_name.clone(), verse.chapter, verse.verse)
}

#[test]
fn bible_search_puts_the_closest_verse_first() {
  let (_dir, paths) = library();
  let find = |query| search_bible(&paths, "kjv", query).unwrap();
  assert_eq!(
    first(&find("the lord is my shepherd")),
    ("Psalms".to_string(), 23, 1)
  );
  let john = ("John".to_string(), 3, 16);
  assert_eq!(first(&find("god so loved the world")), john);
  // Case, accents, punctuation and the end of a word do not matter.
  assert_eq!(first(&find("GÓD so lov, the (world)!")), john);
}

#[test]
fn bible_search_counts_all_and_returns_a_part() {
  let (_dir, paths) = library();
  let found = search_bible(&paths, "web", "love").unwrap();
  assert!(found.total as usize > BIBLE_SEARCH_LIMIT, "{}", found.total);
  assert_eq!(found.verses.len(), BIBLE_SEARCH_LIMIT);
}

#[test]
fn bible_search_survives_any_text() {
  let (_dir, paths) = library();
  for query in [
    "",
    "   ",
    "\"",
    "*",
    "-",
    "AND OR NOT",
    "NEAR(",
    "text:love",
    "a\"b",
    "'; DROP TABLE verses",
    "\u{0}",
    "love\u{0}\"",
  ] {
    let found = search_bible(&paths, "kjv", query);
    assert!(found.is_ok(), "{query:?}: {found:?}");
  }
  for nothing in ["", "  ", "-", "zzzzqq"] {
    let found = search_bible(&paths, "kjv", nothing).unwrap();
    assert_eq!(found, BibleSearchResult::default(), "{nothing:?}");
  }
  let error = search_bible(&paths, "../kjv", "love").unwrap_err();
  assert_eq!(error.code, AppErrorCode::InvalidInput);
  let error = search_bible(&paths, "none", "love").unwrap_err();
  assert_eq!(error.code, AppErrorCode::NotFound);
}
