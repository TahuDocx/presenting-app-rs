#![allow(clippy::unwrap_used, clippy::expect_used)]

use presenting_core::AppErrorCode;
use presenting_core::group_colors::{SectionTypeDef, default_section_types};
use presenting_infra::paths::resolve_data_paths;
use presenting_services::section_types::{
  CURRENT_SECTION_TYPES_VERSION, SectionTypesFile, load_section_types, normalize_section_types,
  save_section_types,
};
use serde_json::json;

#[test]
fn section_types_first_load_writes_8_defaults() {
  let dir = tempfile::tempdir().unwrap();
  let paths = resolve_data_paths(dir.path(), None).unwrap();

  let loaded = load_section_types(&paths).unwrap();
  let defaults = default_section_types();
  assert_eq!(loaded.len(), 8);
  assert_eq!(loaded, defaults);
  let ids: Vec<&str> = loaded.iter().map(|item| item.id.as_str()).collect();
  assert_eq!(
    ids,
    vec![
      "verse",
      "chorus",
      "bridge",
      "pre-chorus",
      "tag",
      "intro",
      "outro",
      "other",
    ]
  );

  let raw = std::fs::read_to_string(&paths.section_types_file).unwrap();
  let parsed: SectionTypesFile = serde_json::from_str(&raw).unwrap();
  assert_eq!(parsed.schema_version, CURRENT_SECTION_TYPES_VERSION);
  assert_eq!(parsed.types, defaults);
}

#[test]
fn section_types_save_and_reload_trimmed() {
  let dir = tempfile::tempdir().unwrap();
  let library_dir = dir.path().join("library");
  let library_str = library_dir.to_string_lossy().into_owned();
  let paths = resolve_data_paths(dir.path(), Some(&library_str)).unwrap();

  let mut custom_types = default_section_types();
  custom_types.push(SectionTypeDef {
    id: " refrain ".to_string(),
    label: " Refrain ".to_string(),
    color_token: "--section-chorus".to_string(),
    custom_color: Some(" #E67E22 ".to_string()),
  });

  let saved = save_section_types(&paths, &custom_types).unwrap();
  assert_eq!(saved.len(), 9);
  assert_eq!(
    saved[8],
    SectionTypeDef {
      id: "refrain".to_string(),
      label: "Refrain".to_string(),
      color_token: "--section-chorus".to_string(),
      custom_color: Some("#E67E22".to_string()),
    }
  );

  let reloaded = load_section_types(&paths).unwrap();
  assert_eq!(reloaded, saved);
}

#[test]
fn section_types_rejects_invalid_input() {
  let dir = tempfile::tempdir().unwrap();
  let paths = resolve_data_paths(dir.path(), None).unwrap();
  load_section_types(&paths).unwrap();

  let bad_lists: Vec<Vec<SectionTypeDef>> = vec![
    // Empty array
    vec![],
    // Duplicate IDs (case-insensitive + trimmed)
    vec![
      SectionTypeDef {
        id: "verse".to_string(),
        label: "Verse".to_string(),
        color_token: "--section-verse".to_string(),
        custom_color: None,
      },
      SectionTypeDef {
        id: " Verse ".to_string(),
        label: "Verse 2".to_string(),
        color_token: "--section-chorus".to_string(),
        custom_color: None,
      },
    ],
    // Empty label
    vec![SectionTypeDef {
      id: "verse".to_string(),
      label: "   ".to_string(),
      color_token: "--section-verse".to_string(),
      custom_color: None,
    }],
    // Empty ID
    vec![SectionTypeDef {
      id: "  ".to_string(),
      label: "Verse".to_string(),
      color_token: "--section-verse".to_string(),
      custom_color: None,
    }],
    // Invalid colorToken
    vec![SectionTypeDef {
      id: "verse".to_string(),
      label: "Verse".to_string(),
      color_token: "--bg-base".to_string(),
      custom_color: None,
    }],
    // Unsafe customColor
    vec![SectionTypeDef {
      id: "verse".to_string(),
      label: "Verse".to_string(),
      color_token: "--section-verse".to_string(),
      custom_color: Some("javascript:alert(1)".to_string()),
    }],
  ];

  for list in bad_lists {
    let err = save_section_types(&paths, &list).unwrap_err();
    assert_eq!(err.code, AppErrorCode::InvalidInput);
  }

  let valid_hex = vec![SectionTypeDef {
    id: "vamp".to_string(),
    label: "Vamp".to_string(),
    color_token: String::new(),
    custom_color: Some("#3B82F6".to_string()),
  }];
  let saved = save_section_types(&paths, &valid_hex).unwrap();
  assert_eq!(saved, valid_hex);
}

#[test]
fn section_types_migrates_v0() {
  let dir = tempfile::tempdir().unwrap();
  let paths = resolve_data_paths(dir.path(), None).unwrap();
  std::fs::create_dir_all(&paths.library_dir).unwrap();
  std::fs::write(
    &paths.section_types_file,
    serde_json::to_string(&json!({
      "schemaVersion": 0,
      "types": [
        { "id": "verse", "label": "Verse", "colorToken": "--section-verse" },
        { "id": "chorus", "label": "Chorus", "colorToken": "--section-chorus" }
      ]
    }))
    .unwrap(),
  )
  .unwrap();

  let loaded = load_section_types(&paths).unwrap();
  assert_eq!(
    loaded,
    vec![
      SectionTypeDef {
        id: "verse".to_string(),
        label: "Verse".to_string(),
        color_token: "--section-verse".to_string(),
        custom_color: None,
      },
      SectionTypeDef {
        id: "chorus".to_string(),
        label: "Chorus".to_string(),
        color_token: "--section-chorus".to_string(),
        custom_color: None,
      },
    ]
  );

  let raw = std::fs::read_to_string(&paths.section_types_file).unwrap();
  let persisted: SectionTypesFile = serde_json::from_str(&raw).unwrap();
  assert_eq!(persisted.schema_version, CURRENT_SECTION_TYPES_VERSION);
  assert_eq!(persisted.types, loaded);
}

#[test]
fn section_types_rejects_corrupt_and_future() {
  let dir = tempfile::tempdir().unwrap();
  let paths = resolve_data_paths(dir.path(), None).unwrap();
  std::fs::create_dir_all(&paths.library_dir).unwrap();

  std::fs::write(
    &paths.section_types_file,
    serde_json::to_string(&json!({ "schemaVersion": 1, "types": [] })).unwrap(),
  )
  .unwrap();
  let corrupt = load_section_types(&paths).unwrap_err();
  assert_eq!(corrupt.code, AppErrorCode::CorruptData);

  std::fs::write(
    &paths.section_types_file,
    serde_json::to_string(&json!({
      "schemaVersion": 99,
      "types": [{ "id": "verse", "label": "Verse", "colorToken": "--section-verse" }]
    }))
    .unwrap(),
  )
  .unwrap();
  let future = load_section_types(&paths).unwrap_err();
  assert_eq!(future.code, AppErrorCode::SchemaTooNew);
}

#[test]
fn section_types_messages() {
  let err = normalize_section_types(&json!([]), AppErrorCode::InvalidInput).unwrap_err();
  assert_eq!(err.code, AppErrorCode::InvalidInput);
  assert_eq!(err.message, "Section types list must be a non-empty array.");

  let err = normalize_section_types(&json!([1]), AppErrorCode::InvalidInput).unwrap_err();
  assert_eq!(err.code, AppErrorCode::InvalidInput);
  assert_eq!(err.message, "Section type at index 0 must be an object.");

  let err = normalize_section_types(
    &json!([{ "id": "a", "label": "A", "colorToken": "--bg" }]),
    AppErrorCode::InvalidInput,
  )
  .unwrap_err();
  assert_eq!(err.code, AppErrorCode::InvalidInput);
  assert_eq!(
    err.message,
    "Section type \"a\" has invalid colorToken: \"--bg\"."
  );

  let err = normalize_section_types(
    &json!([{ "id": "a", "label": "A", "colorToken": "", "customColor": 5 }]),
    AppErrorCode::InvalidInput,
  )
  .unwrap_err();
  assert_eq!(err.code, AppErrorCode::InvalidInput);
  assert_eq!(
    err.message,
    "Section type \"a\" has non-string customColor."
  );

  let err = normalize_section_types(
    &json!([{ "id": "a", "label": "A", "colorToken": "" }]),
    AppErrorCode::InvalidInput,
  )
  .unwrap_err();
  assert_eq!(err.code, AppErrorCode::InvalidInput);
  assert_eq!(
    err.message,
    "Section type \"a\" must specify a valid colorToken or safe hex customColor."
  );
}
