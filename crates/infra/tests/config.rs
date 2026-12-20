//! tests::config -- Behaviour tests for machine and library settings persistence (port of tests/main/infra/config.test.ts).
//! Layer: tests  Rank: test  (verifies infra::config)
//! Invariant: Missing files materialize defaults; old schemas migrate and persist; future or corrupt files fail explicitly.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use presenting_core::AppErrorCode;
use presenting_core::settings::{
  BackgroundPriority, EmptyBackground, EndOfDeckAction, InitialOutputMode, LibrarySettings,
  MachineSettings, RemoteSettings, SongEmptySlideMode, Theme, WindowBounds,
};
use presenting_infra::config::{
  load_library_settings, load_machine_settings, save_library_settings, save_machine_settings,
};
use presenting_infra::paths::resolve_data_paths;
use serde_json::json;

#[test]
fn creates_and_returns_default_machine_settings_when_missing() {
  let temp = tempfile::TempDir::new().unwrap();

  let loaded = load_machine_settings(temp.path()).unwrap();
  assert_eq!(loaded, MachineSettings::default());

  let raw = std::fs::read_to_string(temp.path().join("settings.machine.json")).unwrap();
  let on_disk: serde_json::Value = serde_json::from_str(&raw).unwrap();
  assert_eq!(
    on_disk,
    serde_json::to_value(MachineSettings::default()).unwrap()
  );
}

#[test]
fn saves_and_reloads_machine_settings() {
  let temp = tempfile::TempDir::new().unwrap();
  let library_folder = temp
    .path()
    .join("portable-library")
    .to_string_lossy()
    .into_owned();
  let custom = MachineSettings {
    library_folder: Some(library_folder),
    output_monitor: Some("display-2".into()),
    remote: RemoteSettings {
      enabled: true,
      port: 8080,
    },
    pin_length: 6,
    safe_area_pct: 5.0,
    window_bounds: Some(WindowBounds {
      x: 100,
      y: 100,
      width: 1440,
      height: 900,
      is_maximized: Some(false),
    }),
    ..MachineSettings::default()
  };

  save_machine_settings(temp.path(), &custom).unwrap();
  let reloaded = load_machine_settings(temp.path()).unwrap();
  assert_eq!(reloaded, custom);
}

#[test]
fn creates_and_returns_default_library_settings_when_missing() {
  let temp = tempfile::TempDir::new().unwrap();
  let paths = resolve_data_paths(
    temp.path(),
    Some(temp.path().join("church-library").to_str().unwrap()),
  )
  .unwrap();

  let loaded = load_library_settings(&paths, false).unwrap();
  assert_eq!(loaded, LibrarySettings::default());
  assert_eq!(loaded.max_lines_per_slide, 2);
  assert_eq!(loaded.default_song_empty_slide, SongEmptySlideMode::Start);

  let raw = std::fs::read_to_string(&paths.settings_library).unwrap();
  let on_disk: serde_json::Value = serde_json::from_str(&raw).unwrap();
  assert_eq!(
    on_disk,
    serde_json::to_value(LibrarySettings::default()).unwrap()
  );
}

#[test]
fn saves_and_reloads_library_settings_and_handles_v0_migration() {
  let temp = tempfile::TempDir::new().unwrap();
  let paths =
    resolve_data_paths(temp.path(), Some(temp.path().join("lib").to_str().unwrap())).unwrap();

  let updated = LibrarySettings {
    theme: Theme::Light,
    max_lines_per_slide: 3,
    default_song_empty_slide: SongEmptySlideMode::Both,
    background_priority: BackgroundPriority::Media,
    empty_background: EmptyBackground::Media {
      media: json!({"kind": "image", "src": "media://backgrounds/default-worship.jpg", "fit": "cover"}),
    },
    ..LibrarySettings::default()
  };

  save_library_settings(&paths, &updated).unwrap();
  assert_eq!(load_library_settings(&paths, false).unwrap(), updated);

  // Simulate an older schemaVersion 0 file: it migrates to 1, fills defaults, and persists.
  std::fs::write(
    &paths.settings_library,
    json!({"schemaVersion": 0, "theme": "light"}).to_string(),
  )
  .unwrap();
  let migrated = load_library_settings(&paths, false).unwrap();
  assert_eq!(migrated.schema_version, 1);
  assert_eq!(migrated.theme, Theme::Light);
  assert_eq!(migrated.accent, "#EC9C14");
  assert_eq!(migrated.empty_background, EmptyBackground::Black);

  let persisted: serde_json::Value =
    serde_json::from_str(&std::fs::read_to_string(&paths.settings_library).unwrap()).unwrap();
  assert_eq!(persisted["schemaVersion"], 1);
}

#[test]
fn audit_saves_and_reloads_library_settings_all_fields() {
  let temp = tempfile::TempDir::new().unwrap();
  let paths =
    resolve_data_paths(temp.path(), Some(temp.path().join("lib").to_str().unwrap())).unwrap();

  let updated = LibrarySettings {
    theme: Theme::Light,
    max_lines_per_slide: 3,
    default_song_empty_slide: SongEmptySlideMode::Both,
    end_of_deck_action: EndOfDeckAction::Advance,
    initial_output: InitialOutputMode::Logo,
    verses_per_slide: 2,
    show_verse_numbers: false,
    background_priority: BackgroundPriority::Media,
    empty_background: EmptyBackground::Media {
      media: json!({"kind": "image", "src": "media://backgrounds/default-worship.jpg", "fit": "cover"}),
    },
    ..LibrarySettings::default()
  };

  save_library_settings(&paths, &updated).unwrap();
  assert_eq!(load_library_settings(&paths, false).unwrap(), updated);

  let on_disk: serde_json::Value =
    serde_json::from_str(&std::fs::read_to_string(&paths.settings_library).unwrap()).unwrap();
  assert_eq!(on_disk["theme"], "light");
  assert_eq!(on_disk["endOfDeckAction"], "advance");
  assert_eq!(on_disk["initialOutput"], "logo");
  assert_eq!(on_disk["versesPerSlide"], 2);
  assert_eq!(on_disk["showVerseNumbers"], false);
  assert_eq!(on_disk["backgroundPriority"], "media");
}

#[test]
fn read_only_load_migrates_in_memory_without_writing_back() {
  let temp = tempfile::TempDir::new().unwrap();
  let paths = resolve_data_paths(temp.path(), None).unwrap();
  std::fs::write(
    &paths.settings_library,
    json!({"schemaVersion": 0, "theme": "light"}).to_string(),
  )
  .unwrap();

  let loaded = load_library_settings(&paths, true).unwrap();
  assert_eq!(loaded.schema_version, 1);

  let persisted: serde_json::Value =
    serde_json::from_str(&std::fs::read_to_string(&paths.settings_library).unwrap()).unwrap();
  assert_eq!(persisted["schemaVersion"], 0);
}

#[test]
fn migrates_v0_machine_settings_and_rejects_corrupt_or_future_settings() {
  let temp = tempfile::TempDir::new().unwrap();
  let machine_path = temp.path().join("settings.machine.json");
  std::fs::write(
    &machine_path,
    json!({"schemaVersion": 0, "remote": {"enabled": true}}).to_string(),
  )
  .unwrap();

  let migrated = load_machine_settings(temp.path()).unwrap();
  assert_eq!(migrated.schema_version, 1);
  assert!(migrated.remote.enabled);
  assert_eq!(migrated.remote.port, 7777);

  std::fs::write(&machine_path, json!({"schemaVersion": 99}).to_string()).unwrap();
  let err = load_machine_settings(temp.path()).unwrap_err();
  assert_eq!(err.code, AppErrorCode::SchemaTooNew);

  std::fs::write(&machine_path, "{broken").unwrap();
  let err = load_machine_settings(temp.path()).unwrap_err();
  assert_eq!(err.code, AppErrorCode::CorruptData);
}
