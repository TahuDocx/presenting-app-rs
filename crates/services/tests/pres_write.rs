#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;

use presenting_core::AppErrorCode;
use presenting_core::library_types::{
  CreatePresentationInput, CreatePresentationSlideInput, SavePresentationInput,
};
use presenting_infra::db::open_database_readonly;
use presenting_infra::paths::resolve_data_paths;
use presenting_services::presentations::{
  create_presentation, delete_presentation, duplicate_presentation, list_presentations,
  read_presentation, resolve_presentation_file_path, save_presentation,
};
use rusqlite::{OptionalExtension, params};
use serde_json::Value;

#[test]
fn pres_write_create_save_duplicate_delete() {
  let dir = tempfile::tempdir().unwrap();
  let paths = resolve_data_paths(dir.path(), None).unwrap();

  let first = create_presentation(
    &paths,
    &CreatePresentationInput {
      title: "Sunday Sermon — John 3".to_string(),
      tags: Some(vec!["Sermon".to_string(), "Sunday AM".to_string()]),
      collections: Some(vec!["Sermons".to_string()]),
      default_template: None,
      slides: Some(vec![
        CreatePresentationSlideInput {
          section_label: Some("Opening".to_string()),
          title: Some("For God So Loved".to_string()),
          body: Some("John 3:16\nPastor Agus".to_string()),
        },
        CreatePresentationSlideInput {
          section_label: Some("Point 1".to_string()),
          title: None,
          body: Some("Grace meets us where we are".to_string()),
        },
      ]),
    },
  )
  .unwrap();

  assert_eq!(first.slug, "sunday-sermon-john-3");
  assert_eq!(first.schema_version, 1);
  assert_eq!(first.sections.len(), 2);
  assert_eq!(
    first.sections[0].slides[0].lines,
    vec!["For God So Loved", "John 3:16", "Pastor Agus"]
  );

  let second = create_presentation(
    &paths,
    &CreatePresentationInput {
      title: "Sunday Sermon — John 3".to_string(),
      ..CreatePresentationInput::default()
    },
  )
  .unwrap();
  assert_eq!(second.slug, "sunday-sermon-john-3-2");

  let updated = save_presentation(
    &paths,
    &SavePresentationInput {
      slug: first.slug.clone(),
      title: "Sunday Sermon — Updated".to_string(),
      tags: vec!["Sermon".to_string()],
      collections: vec!["Sermons".to_string(), "Archive".to_string()],
      default_template: Some("title-card".to_string()),
      sections: first.sections.clone(),
    },
  )
  .unwrap();
  assert_eq!(updated.slug, "sunday-sermon-john-3");
  assert_eq!(updated.title, "Sunday Sermon — Updated");
  assert_eq!(updated.default_template.as_deref(), Some("title-card"));

  let reloaded = read_presentation(&paths, &first.slug).unwrap();
  assert_eq!(reloaded.title, "Sunday Sermon — Updated");

  let copy = duplicate_presentation(&paths, &first.slug).unwrap();
  assert_ne!(copy.slug, first.slug);
  assert!(copy.title.contains("(Copy)"));

  delete_presentation(&paths, &second.slug).unwrap();
  let list = list_presentations(&paths).unwrap();
  assert!(!list.presentations.iter().any(|p| p.slug == second.slug));
  assert_eq!(list.corrupt_count, 0);
}

#[test]
fn pres_write_create_defaults() {
  let dir = tempfile::tempdir().unwrap();
  let paths = resolve_data_paths(dir.path(), None).unwrap();

  let deck = create_presentation(
    &paths,
    &CreatePresentationInput {
      title: "Valid Deck".to_string(),
      ..CreatePresentationInput::default()
    },
  )
  .unwrap();
  assert_eq!(deck.sections.len(), 1);
  assert_eq!(deck.sections[0].id, "sec-1");
  assert_eq!(deck.sections[0].label, "Slide 1");
  assert_eq!(deck.sections[0].section_type, "intro");
  assert_eq!(deck.sections[0].slides.len(), 1);
  assert_eq!(deck.sections[0].slides[0].id, "slide-1");
  assert_eq!(deck.sections[0].slides[0].lines, vec!["Valid Deck"]);

  let two_slide = create_presentation(
    &paths,
    &CreatePresentationInput {
      title: "Two Slides".to_string(),
      slides: Some(vec![
        CreatePresentationSlideInput {
          section_label: None,
          title: None,
          body: None,
        },
        CreatePresentationSlideInput {
          section_label: None,
          title: None,
          body: Some("Second body".to_string()),
        },
      ]),
      ..CreatePresentationInput::default()
    },
  )
  .unwrap();
  assert_eq!(two_slide.sections[0].slides[0].lines, vec!["Two Slides"]);
  assert_eq!(two_slide.sections[1].section_type, "other");

  let err = create_presentation(
    &paths,
    &CreatePresentationInput {
      title: "  ".to_string(),
      ..CreatePresentationInput::default()
    },
  )
  .unwrap_err();
  assert_eq!(err.code, AppErrorCode::InvalidInput);
  assert_eq!(err.message, "Presentation title is required.");
}

#[test]
fn pres_write_save_keeps_created_and_presented() {
  let dir = tempfile::tempdir().unwrap();
  let paths = resolve_data_paths(dir.path(), None).unwrap();

  let created = create_presentation(
    &paths,
    &CreatePresentationInput {
      title: "Keep".to_string(),
      ..CreatePresentationInput::default()
    },
  )
  .unwrap();
  let file_path = resolve_presentation_file_path(&paths, &created.slug).unwrap();
  let mut json: Value = serde_json::from_str(&fs::read_to_string(&file_path).unwrap()).unwrap();
  json.as_object_mut().unwrap().insert(
    "lastPresentedAt".to_string(),
    Value::String("2026-12-11T09:00:00.000Z".to_string()),
  );
  fs::write(&file_path, serde_json::to_string_pretty(&json).unwrap()).unwrap();

  let saved = save_presentation(
    &paths,
    &SavePresentationInput {
      slug: created.slug.clone(),
      title: "Keep".to_string(),
      tags: vec![],
      collections: vec![],
      default_template: None,
      sections: created.sections.clone(),
    },
  )
  .unwrap();
  assert_eq!(saved.created_at, created.created_at);
  assert_eq!(
    saved.last_presented_at.as_deref(),
    Some("2026-12-11T09:00:00.000Z")
  );

  let copy = duplicate_presentation(&paths, &created.slug).unwrap();
  assert_eq!(copy.last_presented_at, None);
}

#[test]
fn pres_write_delete_guard_and_index() {
  let dir = tempfile::tempdir().unwrap();
  let paths = resolve_data_paths(dir.path(), None).unwrap();

  let err = delete_presentation(&paths, "../outside").unwrap_err();
  assert_eq!(err.code, AppErrorCode::InvalidInput);

  let created = create_presentation(
    &paths,
    &CreatePresentationInput {
      title: "Indexed Deck".to_string(),
      ..CreatePresentationInput::default()
    },
  )
  .unwrap();
  let key = format!("presentation:{}", created.slug);

  let conn = open_database_readonly(&paths.library_db).unwrap();
  let found: Option<String> = conn
    .query_row(
      "SELECT item_key FROM library_hashes WHERE item_key = ?1",
      params![key],
      |row| row.get(0),
    )
    .optional()
    .unwrap();
  assert_eq!(found.as_deref(), Some(key.as_str()));
  drop(conn);

  delete_presentation(&paths, &created.slug).unwrap();
  let conn = open_database_readonly(&paths.library_db).unwrap();
  let after: Option<String> = conn
    .query_row(
      "SELECT item_key FROM library_hashes WHERE item_key = ?1",
      params![key],
      |row| row.get(0),
    )
    .optional()
    .unwrap();
  assert_eq!(after, None);
}
