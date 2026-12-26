#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;

use presenting_core::AppErrorCode;
use presenting_infra::paths::{DataPaths, resolve_data_paths};
use presenting_services::presentations::{list_presentations, read_presentation};

fn make_paths(dir: &tempfile::TempDir) -> DataPaths {
  resolve_data_paths(dir.path(), None).unwrap()
}

fn write_deck(paths: &DataPaths, slug: &str, text: &str) {
  let deck_dir = paths.presentations_dir.join(slug);
  fs::create_dir_all(&deck_dir).unwrap();
  fs::write(deck_dir.join("presentation.json"), text).unwrap();
}

#[test]
fn pres_read_flags_corrupt_and_guards() {
  let dir = tempfile::tempdir().unwrap();
  let paths = make_paths(&dir);

  write_deck(
    &paths,
    "valid-deck",
    r#"{"schemaVersion":1,"slug":"valid-deck","title":"Valid Deck","tags":[],"collections":[],"sections":[{"id":"sec-1","label":"Slide 1","type":"intro","slides":[{"id":"slide-1","lines":["Valid Deck"]}]}],"createdAt":"2026-12-13T10:00:00.000Z","updatedAt":"2026-12-13T10:00:00.000Z"}"#,
  );
  write_deck(&paths, "broken-deck", "{not-json");

  let listed = list_presentations(&paths).unwrap();
  assert_eq!(listed.corrupt_count, 1);

  let bad = listed
    .presentations
    .iter()
    .find(|item| item.slug == "broken-deck")
    .unwrap();
  assert_eq!(bad.corrupt, Some(true));
  assert_eq!(bad.title, "broken-deck");
  assert_eq!(bad.updated_at, "1970-01-01T00:00:00.000Z");
  assert!(bad.error_message.is_some());

  let valid = listed
    .presentations
    .iter()
    .find(|item| item.slug == "valid-deck")
    .unwrap();
  assert_eq!(valid.corrupt, None);
  assert_eq!(valid.slide_count, 1);
  assert_eq!(
    valid.preview_lines.as_deref(),
    Some(&["Valid Deck".to_string()][..])
  );

  let err = read_presentation(&paths, "../outside").unwrap_err();
  assert_eq!(err.code, AppErrorCode::InvalidInput);
}

#[test]
fn pres_read_fills_defaults() {
  let dir = tempfile::tempdir().unwrap();
  let paths = make_paths(&dir);

  write_deck(&paths, "bare", r#"{"schemaVersion":0,"title":"  "}"#);

  let deck = read_presentation(&paths, "bare").unwrap();
  assert_eq!(deck.title, "bare");
  assert_eq!(deck.tags, Vec::<String>::new());
  assert_eq!(deck.sections.len(), 1);
  assert_eq!(deck.sections[0].id, "sec-1");
  assert_eq!(deck.sections[0].label, "Slide 1");
  assert_eq!(deck.sections[0].section_type, "intro");
  assert_eq!(deck.sections[0].slides.len(), 1);
  assert_eq!(deck.sections[0].slides[0].id, "slide-1");
  assert_eq!(deck.sections[0].slides[0].lines, vec!["bare"]);
  assert!(!deck.created_at.is_empty());
  assert!(!deck.updated_at.is_empty());
}

#[test]
fn pres_read_normalizes_sections() {
  let dir = tempfile::tempdir().unwrap();
  let paths = make_paths(&dir);

  write_deck(
    &paths,
    "n",
    r#"{"schemaVersion":1,"title":"N","tags":[" A ","a",5,""],"defaultTemplate":" t ","sections":[{"label":" ","slides":[{"lines":[1,"x"],"notes":"keep"}]},{"id":" s2 ","type":" verse ","slides":[]}]}"#,
  );

  let deck = read_presentation(&paths, "n").unwrap();
  assert_eq!(deck.tags, vec!["A"]);
  assert_eq!(deck.default_template.as_deref(), Some("t"));
  assert_eq!(deck.sections.len(), 2);

  assert_eq!(deck.sections[0].id, "sec-1");
  assert_eq!(deck.sections[0].label, "Slide 1");
  assert_eq!(deck.sections[0].section_type, "other");
  assert_eq!(deck.sections[0].slides.len(), 1);
  assert_eq!(deck.sections[0].slides[0].id, "slide-1-1");
  assert_eq!(deck.sections[0].slides[0].lines, vec!["1", "x"]);

  assert_eq!(deck.sections[1].id, "s2");
  assert_eq!(deck.sections[1].label, "Slide 2");
  assert_eq!(deck.sections[1].section_type, "verse");
  assert_eq!(deck.sections[1].slides.len(), 1);
  assert_eq!(deck.sections[1].slides[0].id, "slide-2-1");
  assert_eq!(deck.sections[1].slides[0].lines, Vec::<String>::new());
}

#[test]
fn pres_read_list_sorted_and_skips_bad_names() {
  let dir = tempfile::tempdir().unwrap();
  let paths = make_paths(&dir);

  write_deck(
    &paths,
    "b",
    r#"{"schemaVersion":1,"slug":"b","title":"beta","tags":[],"collections":[],"sections":[]}"#,
  );
  write_deck(
    &paths,
    "a",
    r#"{"schemaVersion":1,"slug":"a","title":"Alpha","tags":[],"collections":[],"sections":[]}"#,
  );
  write_deck(
    &paths,
    "Bad_Name",
    r#"{"schemaVersion":1,"slug":"Bad_Name","title":"Bad","tags":[],"collections":[],"sections":[]}"#,
  );

  let listed = list_presentations(&paths).unwrap();
  let slugs: Vec<&str> = listed
    .presentations
    .iter()
    .map(|item| item.slug.as_str())
    .collect();
  assert_eq!(slugs, vec!["a", "b"]);
  assert_eq!(listed.corrupt_count, 0);
}

#[test]
fn pres_read_empty_library() {
  let dir = tempfile::tempdir().unwrap();
  let paths = make_paths(&dir);

  let listed = list_presentations(&paths).unwrap();
  assert_eq!(listed.presentations.len(), 0);
  assert_eq!(listed.corrupt_count, 0);
}
