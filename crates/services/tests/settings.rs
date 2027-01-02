#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use presenting_core::AppErrorCode;
use presenting_core::portable_paths::path_to_media_url_str;
use presenting_core::settings::{
  BackgroundPriority, ClickerRejection, EmptyBackground, LibrarySettings, MachineSettings,
  MediaClickBehavior, RemoteSettings, ScreenBackground, SongEmptySlideMode, Theme,
};
use presenting_infra::config::{load_library_settings, load_machine_settings};
use presenting_infra::paths::resolve_data_paths;
use presenting_services::settings::{
  hydrate_machine_settings, update_library_settings, update_machine_settings,
};
use serde_json::{Value, json};
use tempfile::tempdir;

#[test]
fn settings_patch_machine_deep_merge() {
  let dir = tempdir().unwrap();
  let initial = load_machine_settings(dir.path()).unwrap();

  let first_result = update_machine_settings(
    dir.path(),
    &initial,
    &json!({
      "remote": { "enabled": true },
      "workspaceLayout": {
        "bottomBinCollapsed": true,
        "activeBottomTab": "bible"
      }
    }),
  )
  .unwrap();

  let defaults = MachineSettings::default();
  assert_eq!(first_result.machine.schema_version, defaults.schema_version);
  assert_eq!(
    first_result.machine.remote,
    RemoteSettings {
      enabled: true,
      port: 7777
    }
  );
  let mut expected_layout = defaults.workspace_layout;
  expected_layout.bottom_bin_collapsed = true;
  expected_layout.active_bottom_tab = "bible".to_string();
  assert_eq!(first_result.machine.workspace_layout, expected_layout);

  let persisted_raw: MachineSettings =
    serde_json::from_str(&fs::read_to_string(dir.path().join("settings.machine.json")).unwrap())
      .unwrap();
  assert_eq!(persisted_raw, first_result.machine);

  let second_result = update_machine_settings(
    dir.path(),
    &first_result.machine,
    &json!({
      "remote": { "port": 8080 }
    }),
  )
  .unwrap();
  assert_eq!(
    second_result.machine.remote,
    RemoteSettings {
      enabled: true,
      port: 8080
    }
  );
}

#[test]
fn settings_patch_library_folder_paths() {
  let dir = tempdir().unwrap();
  let initial = load_machine_settings(dir.path()).unwrap();
  let custom_library = dir.path().join("custom-church-library");
  let custom_library_str = custom_library.to_string_lossy().to_string();

  let result = update_machine_settings(
    dir.path(),
    &initial,
    &json!({ "libraryFolder": custom_library_str }),
  )
  .unwrap();

  assert_eq!(
    result.machine.library_folder.as_deref(),
    Some(custom_library_str.as_str())
  );
  assert_eq!(result.paths.library_dir, custom_library);
  assert_eq!(
    result.paths.settings_library,
    custom_library.join("settings.library.json")
  );

  let reloaded = load_machine_settings(dir.path()).unwrap();
  assert_eq!(
    reloaded.library_folder.as_deref(),
    Some(custom_library_str.as_str())
  );

  let reset_result = update_machine_settings(
    dir.path(),
    &result.machine,
    &json!({ "libraryFolder": null }),
  )
  .unwrap();
  assert_eq!(reset_result.paths.library_dir, dir.path());
}

#[test]
fn settings_patch_machine_rejects_ranges() {
  let dir = tempdir().unwrap();
  let initial = load_machine_settings(dir.path()).unwrap();

  for invalid_port in [json!(0), json!(-1), json!(65536), json!(8080.5)] {
    let err = update_machine_settings(
      dir.path(),
      &initial,
      &json!({ "remote": { "enabled": true, "port": invalid_port } }),
    )
    .unwrap_err();
    assert_eq!(err.code, AppErrorCode::InvalidInput);
  }

  for invalid_pin in [json!(3), json!(9), json!(4.5)] {
    let err = update_machine_settings(dir.path(), &initial, &json!({ "pinLength": invalid_pin }))
      .unwrap_err();
    assert_eq!(err.code, AppErrorCode::InvalidInput);
  }

  for invalid_safe_area in [json!(-0.1), json!(15.1)] {
    let err = update_machine_settings(
      dir.path(),
      &initial,
      &json!({ "safeAreaPct": invalid_safe_area }),
    )
    .unwrap_err();
    assert_eq!(err.code, AppErrorCode::InvalidInput);
  }

  let boundary = update_machine_settings(
    dir.path(),
    &initial,
    &json!({
      "remote": { "enabled": true, "port": 65535 },
      "pinLength": 8,
      "safeAreaPct": 15
    }),
  )
  .unwrap();
  assert_eq!(boundary.machine.remote.port, 65535);
  assert_eq!(boundary.machine.pin_length, 8);
  assert_eq!(boundary.machine.safe_area_pct, 15.0);
}

#[test]
fn settings_patch_library_theme_background() {
  let dir = tempdir().unwrap();
  let lib_dir = dir.path().join("lib");
  let paths = resolve_data_paths(dir.path(), Some(&lib_dir.to_string_lossy())).unwrap();
  let initial = load_library_settings(&paths, false).unwrap();

  let expected_media = json!({
    "kind": "image",
    "src": "media://backgrounds/sanctuary.jpg",
    "fit": "cover"
  });
  let updated = update_library_settings(
    &paths,
    &initial,
    &json!({
      "theme": "light",
      "backgroundPriority": "media",
      "emptyBackground": {
        "mode": "media",
        "media": expected_media
      }
    }),
  )
  .unwrap();

  assert_eq!(
    updated.schema_version,
    LibrarySettings::default().schema_version
  );
  assert_eq!(updated.theme, Theme::Light);
  assert_eq!(updated.background_priority, BackgroundPriority::Media);
  assert_eq!(
    updated.empty_background,
    EmptyBackground::Media {
      media: expected_media
    }
  );

  let reloaded = load_library_settings(&paths, false).unwrap();
  assert_eq!(reloaded, updated);
}

#[test]
fn settings_patch_library_rejects_ranges() {
  let dir = tempdir().unwrap();
  let lib_dir = dir.path().join("lib");
  let paths = resolve_data_paths(dir.path(), Some(&lib_dir.to_string_lossy())).unwrap();
  let initial = load_library_settings(&paths, false).unwrap();

  for invalid_lines in [json!(0), json!(17), json!(2.5)] {
    let err = update_library_settings(
      &paths,
      &initial,
      &json!({ "maxLinesPerSlide": invalid_lines }),
    )
    .unwrap_err();
    assert_eq!(err.code, AppErrorCode::InvalidInput);
  }

  for invalid_verses in [json!(0), json!(11), json!(1.5)] {
    let err = update_library_settings(
      &paths,
      &initial,
      &json!({ "versesPerSlide": invalid_verses }),
    )
    .unwrap_err();
    assert_eq!(err.code, AppErrorCode::InvalidInput);
  }

  for invalid_min_pt in [json!(7.9), json!(72.1)] {
    let err = update_library_settings(
      &paths,
      &initial,
      &json!({ "autoShrinkMinPt": invalid_min_pt }),
    )
    .unwrap_err();
    assert_eq!(err.code, AppErrorCode::InvalidInput);
  }

  for invalid_autosave in [json!(249), json!(60001), json!(1500.5)] {
    let err = update_library_settings(
      &paths,
      &initial,
      &json!({ "autosaveIntervalMs": invalid_autosave }),
    )
    .unwrap_err();
    assert_eq!(err.code, AppErrorCode::InvalidInput);
  }

  let boundary = update_library_settings(
    &paths,
    &initial,
    &json!({
      "maxLinesPerSlide": 16,
      "versesPerSlide": 10,
      "autoShrinkMinPt": 72,
      "autosaveIntervalMs": 60000,
      "defaultSongEmptySlide": "both",
      "mediaClickBehavior": "singleClickShow"
    }),
  )
  .unwrap();
  assert_eq!(boundary.max_lines_per_slide, 16);
  assert_eq!(boundary.verses_per_slide, 10);
  assert_eq!(boundary.auto_shrink_min_pt, 72);
  assert_eq!(boundary.autosave_interval_ms, 60000);
  assert_eq!(boundary.default_song_empty_slide, SongEmptySlideMode::Both);
  assert_eq!(
    boundary.media_click_behavior,
    MediaClickBehavior::SingleClickShow
  );

  let err = update_library_settings(
    &paths,
    &initial,
    &json!({ "defaultSongEmptySlide": "invalid-mode" }),
  )
  .unwrap_err();
  assert_eq!(err.code, AppErrorCode::InvalidInput);

  let err = update_library_settings(
    &paths,
    &initial,
    &json!({ "mediaClickBehavior": "invalid-click" }),
  )
  .unwrap_err();
  assert_eq!(err.code, AppErrorCode::InvalidInput);
}

#[test]
fn settings_patch_library_clicker_and_backup() {
  let dir = tempdir().unwrap();
  let lib_dir = dir.path().join("lib");
  let paths = resolve_data_paths(dir.path(), Some(&lib_dir.to_string_lossy())).unwrap();
  let initial = load_library_settings(&paths, false).unwrap();
  assert_eq!(
    initial.clicker_rejection,
    ClickerRejection {
      enabled: false,
      keys: vec![]
    }
  );

  let updated = update_library_settings(
    &paths,
    &initial,
    &json!({
      "clickerRejection": { "enabled": true, "keys": ["pagedown", "PageDown", "f5"] },
      "backupKeepN": 15
    }),
  )
  .unwrap();
  assert_eq!(
    updated.clicker_rejection,
    ClickerRejection {
      enabled: true,
      keys: vec!["PageDown".to_string(), "F5".to_string()]
    }
  );
  assert_eq!(updated.backup_keep_n, 15);

  let reloaded = load_library_settings(&paths, false).unwrap();
  assert_eq!(
    reloaded.clicker_rejection,
    ClickerRejection {
      enabled: true,
      keys: vec!["PageDown".to_string(), "F5".to_string()]
    }
  );

  let err = update_library_settings(&paths, &initial, &json!({ "backupKeepN": 0 })).unwrap_err();
  assert_eq!(err.code, AppErrorCode::InvalidInput);
}

#[test]
fn settings_patch_library_timer_names() {
  let dir = tempdir().unwrap();
  let lib_dir = dir.path().join("lib");
  let paths = resolve_data_paths(dir.path(), Some(&lib_dir.to_string_lossy())).unwrap();
  let initial = load_library_settings(&paths, false).unwrap();

  let long_name = "x".repeat(41);
  for invalid_name in ["", "   ", long_name.as_str()] {
    let err = update_library_settings(
      &paths,
      &initial,
      &json!({ "timerNames": { "timer-elapsed": invalid_name } }),
    )
    .unwrap_err();
    assert_eq!(err.code, AppErrorCode::InvalidInput);
  }

  let saved = update_library_settings(
    &paths,
    &initial,
    &json!({ "timerNames": { "timer-elapsed": "Message" } }),
  )
  .unwrap();
  let expected = BTreeMap::from([("timer-elapsed".to_string(), "Message".to_string())]);
  assert_eq!(saved.timer_names, expected);
  assert_eq!(
    load_library_settings(&paths, false).unwrap().timer_names,
    expected
  );
}

#[test]
fn settings_patch_screens_rejects_wrong_values() {
  let dir = tempdir().unwrap();
  let machine = load_machine_settings(dir.path()).unwrap();
  let good = json!({ "id": "output-2", "name": "Livestream", "enabled": true });
  let with = |key: &str, value: Value| {
    let mut screen = good.clone();
    screen[key] = value;
    json!([screen])
  };
  let name = "The name of an output must be 1 to 40 characters.";
  let id = "The outputs need ids of their own, from output-2 on.";
  let cases = [
    (with("id", json!("output-1")), id),
    (json!([good, good]), id),
    (with("name", json!("")), name),
    (with("name", json!(" Livestream")), name),
    (with("name", json!("x".repeat(400))), name),
    (
      with("safeAreaPct", json!(15.1)),
      "Safe area must be between 0% and 15%.",
    ),
    (
      with("safeAreaPct", json!(-1)),
      "Safe area must be between 0% and 15%.",
    ),
    (
      with("templateId", json!(" ")),
      "The template of an output must be a non-empty id.",
    ),
    (
      with(
        "background",
        json!({ "mode": "media", "media": { "kind": "image" } }),
      ),
      "The background of an output must be a picture or video.",
    ),
    (
      with(
        "background",
        json!({ "mode": "media", "media": { "kind": "image", "src": "" } }),
      ),
      "The background of an output must be a picture or video.",
    ),
    (
      with("background", json!({ "mode": "pink" })),
      "Invalid settings patch.",
    ),
    (json!("output-2"), "Invalid settings patch."),
  ];
  for (screens, message) in cases {
    let patch = json!({ "screens": screens });
    let err = update_machine_settings(dir.path(), &machine, &patch).unwrap_err();
    assert_eq!(err.code, AppErrorCode::InvalidInput, "{patch}");
    assert_eq!(err.message, message, "{patch}");
  }
  assert_eq!(load_machine_settings(dir.path()).unwrap(), machine);

  let full = json!([
    { "id": "output-2", "name": "Livestream", "enabled": true, "templateId": "lower-third", "safeAreaPct": 0,
      "background": { "mode": "green" } },
    { "id": "output-3", "name": "Hall", "enabled": false, "monitor": "HDMI-1", "background": { "mode": "black" } }
  ]);
  let saved = update_machine_settings(dir.path(), &machine, &json!({ "screens": full })).unwrap();
  assert_eq!(saved.machine.screens.len(), 2);
  assert_eq!(load_machine_settings(dir.path()).unwrap(), saved.machine);

  // Another setting leaves them alone; an empty list removes them.
  let other = json!({ "safeAreaPct": 3 });
  let other = update_machine_settings(dir.path(), &saved.machine, &other).unwrap();
  assert_eq!(other.machine.screens, saved.machine.screens);
  let none = json!({ "screens": [] });
  let none = update_machine_settings(dir.path(), &other.machine, &none).unwrap();
  assert_eq!(none.machine.screens, []);
  let text = fs::read_to_string(dir.path().join("settings.machine.json")).unwrap();
  assert!(!text.contains("screens"), "{text}");
}

#[test]
fn background_of_a_screen_moves_with_the_library() {
  let dir = tempdir().unwrap();
  let machine = load_machine_settings(dir.path()).unwrap();
  let url_in = |library: &Path| {
    let file = library.join("media").join("loop.mp4");
    path_to_media_url_str(&file.to_string_lossy())
  };
  let src_of = |machine: &MachineSettings| match &machine.screens[0].background {
    Some(ScreenBackground::Media { media }) => media["src"].as_str().unwrap().to_string(),
    other => panic!("{other:?}"),
  };
  let background =
    json!({ "mode": "media", "media": { "kind": "video", "src": url_in(dir.path()) } });
  let screen =
    json!({ "id": "output-2", "name": "Livestream", "enabled": true, "background": background });
  let patch = json!({ "screens": [screen] });

  let saved = update_machine_settings(dir.path(), &machine, &patch).unwrap();
  assert_eq!(src_of(&saved.machine), url_in(dir.path()));
  let on_disk = load_machine_settings(dir.path()).unwrap();
  assert_eq!(src_of(&on_disk), "media/loop.mp4");
  assert_eq!(
    hydrate_machine_settings(&saved.paths, on_disk),
    saved.machine
  );

  let library = dir.path().join("church");
  let patch = json!({ "libraryFolder": library.to_string_lossy() });
  let moved = update_machine_settings(dir.path(), &saved.machine, &patch).unwrap();
  assert_eq!(src_of(&moved.machine), url_in(&library));
  let on_disk = load_machine_settings(dir.path()).unwrap();
  assert_eq!(src_of(&on_disk), "media/loop.mp4");
}

#[test]
fn settings_patch_messages() {
  let dir = tempdir().unwrap();
  let machine = load_machine_settings(dir.path()).unwrap();
  let err = update_machine_settings(
    dir.path(),
    &machine,
    &json!({ "remote": { "enabled": true, "port": 0 } }),
  )
  .unwrap_err();
  assert_eq!(err.code, AppErrorCode::InvalidInput);
  assert_eq!(err.message, "Remote port must be between 1 and 65535.");

  let lib_dir = dir.path().join("lib");
  let paths = resolve_data_paths(dir.path(), Some(&lib_dir.to_string_lossy())).unwrap();
  let library = load_library_settings(&paths, false).unwrap();

  let err = update_library_settings(&paths, &library, &json!({ "backupKeepN": 0 })).unwrap_err();
  assert_eq!(err.code, AppErrorCode::InvalidInput);
  assert_eq!(
    err.message,
    "Backup retention count must be between 1 and 100."
  );

  let err = update_library_settings(
    &paths,
    &library,
    &json!({ "timerNames": { "timer-elapsed": "" } }),
  )
  .unwrap_err();
  assert_eq!(err.code, AppErrorCode::InvalidInput);
  assert_eq!(
    err.message,
    "Name for timer-elapsed must be 1 to 40 characters."
  );

  let err = update_library_settings(
    &paths,
    &library,
    &json!({ "defaultTemplates": { "song": " " } }),
  )
  .unwrap_err();
  assert_eq!(err.code, AppErrorCode::InvalidInput);
  assert_eq!(
    err.message,
    "Default template for song must be a non-empty id."
  );
}
