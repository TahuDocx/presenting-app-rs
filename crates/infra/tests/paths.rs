//! tests::paths -- Behaviour tests for two-phase DataPaths resolution (port of tests/main/infra/paths.test.ts).
//! Layer: tests  Rank: test  (verifies infra::paths and infra::error)
//! Invariant: Machine files stay under the app data dir; portable content follows the library folder.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::{Path, PathBuf};

use presenting_core::AppErrorCode;
use presenting_infra::paths::{app_data_root, get_app_data_dir, resolve_data_paths};

#[test]
fn normalizes_base_directory_in_get_app_data_dir() {
  let raw_dir = PathBuf::from("tmp")
    .join("presenting")
    .join("..")
    .join("presenting-app");
  let resolved = get_app_data_dir(raw_dir.to_str().unwrap()).unwrap();
  assert_eq!(resolved, PathBuf::from("tmp").join("presenting-app"));
}

#[test]
fn throws_invalid_input_when_app_data_dir_is_empty() {
  for raw in ["   ", ""] {
    let err = get_app_data_dir(raw).unwrap_err();
    assert_eq!(err.code, AppErrorCode::InvalidInput);
  }
}

#[test]
fn defaults_library_dir_to_app_data_dir_when_library_folder_is_null_or_empty() {
  let temp = tempfile::TempDir::new().unwrap();
  let base_dir = temp.path().join("presenting-app");

  let paths_none = resolve_data_paths(&base_dir, None).unwrap();
  let paths_blank = resolve_data_paths(&base_dir, Some("   ")).unwrap();

  assert_eq!(paths_none.app_data_dir, base_dir);
  assert_eq!(paths_none.library_dir, base_dir);
  assert_eq!(paths_blank.library_dir, base_dir);

  assert_eq!(
    paths_none.settings_machine,
    base_dir.join("settings.machine.json")
  );
  assert_eq!(
    paths_none.settings_library,
    base_dir.join("settings.library.json")
  );
  assert_eq!(paths_none.logs_dir, base_dir.join("logs"));
  assert_eq!(paths_none.backups_dir, base_dir.join("backups"));
  assert_eq!(
    paths_none.recovery_file,
    base_dir.join("session.recovery.json")
  );
  assert_eq!(paths_none.songs_dir, base_dir.join("songs"));
  assert_eq!(paths_none.presentations_dir, base_dir.join("presentations"));
  assert_eq!(paths_none.bibles_dir, base_dir.join("bibles"));
  assert_eq!(paths_none.templates_dir, base_dir.join("templates"));
  assert_eq!(paths_none.playlists_dir, base_dir.join("playlists"));
  assert_eq!(paths_none.media_dir, base_dir.join("media"));
  assert_eq!(paths_none.media_file, base_dir.join("media.json"));
  assert_eq!(paths_none.stage_layouts_dir, base_dir.join("stagelayouts"));
  assert_eq!(
    paths_none.confidence_layouts_dir,
    base_dir.join("confidencelayouts")
  );
  assert_eq!(paths_none.library_db, base_dir.join("library.sqlite"));
  assert_eq!(paths_none.library_lock, base_dir.join("library.lock"));
  assert_eq!(
    paths_none.section_types_file,
    base_dir.join("sectiontypes.json")
  );
  assert_eq!(paths_none.shortcuts_file, base_dir.join("shortcuts.json"));
  assert_eq!(paths_none.messages_file, base_dir.join("messages.json"));
}

#[test]
fn keeps_machine_paths_under_app_data_and_relocates_portable_paths_to_library_folder() {
  let temp = tempfile::TempDir::new().unwrap();
  let app_data = temp.path().join("presenting-app");
  let custom_library = temp.path().join("WorshipLibrary");

  let resolved = resolve_data_paths(&app_data, Some(custom_library.to_str().unwrap())).unwrap();

  assert_eq!(resolved.app_data_dir, app_data);
  assert_eq!(resolved.library_dir, custom_library);

  // Machine-specific files stay under app_data_dir.
  assert_eq!(
    resolved.settings_machine,
    app_data.join("settings.machine.json")
  );
  assert_eq!(resolved.logs_dir, app_data.join("logs"));
  assert_eq!(resolved.backups_dir, app_data.join("backups"));
  assert_eq!(
    resolved.recovery_file,
    app_data.join("session.recovery.json")
  );

  // Portable content and index live under library_dir.
  let lib: &Path = &resolved.library_dir;
  assert_eq!(resolved.settings_library, lib.join("settings.library.json"));
  assert_eq!(resolved.songs_dir, lib.join("songs"));
  assert_eq!(resolved.presentations_dir, lib.join("presentations"));
  assert_eq!(resolved.bibles_dir, lib.join("bibles"));
  assert_eq!(resolved.templates_dir, lib.join("templates"));
  assert_eq!(resolved.playlists_dir, lib.join("playlists"));
  assert_eq!(resolved.media_dir, lib.join("media"));
  assert_eq!(resolved.stage_layouts_dir, lib.join("stagelayouts"));
  assert_eq!(
    resolved.confidence_layouts_dir,
    lib.join("confidencelayouts")
  );
  assert_eq!(resolved.library_db, lib.join("library.sqlite"));
  assert_eq!(resolved.library_lock, lib.join("library.lock"));
  assert_eq!(resolved.section_types_file, lib.join("sectiontypes.json"));
}

#[test]
fn trimi_infra_paths() {
  let err = get_app_data_dir("\u{feff}").unwrap_err();
  assert_eq!(err.code, AppErrorCode::InvalidInput);
  assert_eq!(get_app_data_dir("\u{85}").unwrap(), PathBuf::from("\u{85}"));
  assert_eq!(
    app_data_root(Some("\u{85}")).unwrap(),
    PathBuf::from("\u{85}")
  );
  assert_eq!(
    app_data_root(Some("\u{feff}")).unwrap(),
    app_data_root(None).unwrap()
  );
  let blank = resolve_data_paths(Path::new("appdata"), Some("\u{feff}")).unwrap();
  assert_eq!(blank.library_dir, blank.app_data_dir);
  let nel = resolve_data_paths(Path::new("appdata"), Some("\u{85}")).unwrap();
  assert_ne!(nel.library_dir, nel.app_data_dir);
  assert!(nel.library_dir.ends_with("\u{85}"));
}

#[test]
fn app_data_root_prefers_non_blank_env_override_and_falls_back_to_default() {
  let temp = tempfile::TempDir::new().unwrap();
  let override_dir = temp.path().join("custom-user-data");

  let overridden = app_data_root(Some(override_dir.to_str().unwrap())).unwrap();
  assert_eq!(overridden, override_dir);

  let fallback = app_data_root(Some("   ")).unwrap();
  let default = app_data_root(None).unwrap();
  assert_eq!(fallback, default);
  assert!(default.ends_with("presenting-app"));
}
