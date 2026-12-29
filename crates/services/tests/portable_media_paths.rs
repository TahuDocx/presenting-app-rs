#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;
use std::path::Path;

use presenting_core::content::{Section, Slide};
use presenting_core::library_types::{
  CreatePresentationInput, CreateSongInput, SavePresentationInput,
};
use presenting_core::media::MediaKind;
use presenting_core::service::{ServiceItem, ServiceItemKind};
use presenting_core::settings::LibrarySettings;
use presenting_core::types::{
  BackgroundFit, BackgroundKind, BackgroundSpec, LayoutElement, LayoutElementType, TextStyle,
  default_template,
};
use presenting_infra::config::load_library_settings;
use presenting_infra::paths::resolve_data_paths;
use presenting_services::media::{
  copy_media_into_folder, import_media_files, list_media, path_to_media_url, resolve_media_url,
};
use presenting_services::playlists::{create_playlist, read_playlist};
use presenting_services::presentations::{
  create_presentation, read_presentation, save_presentation,
};
use presenting_services::settings::{hydrate_library_settings, update_library_settings};
use presenting_services::storage::{create_new_song, read_song, set_song_slide_background};
use presenting_services::templates::{read_template, save_template};
use serde_json::{Value, json};
use tempfile::TempDir;

const TINY_PNG_HEX: &str = "89504e470d0a1a0a0000000d4948445200000001000000010804000000b51c0c020000000b4944415478da63fcff1f0003030200efa2a75b0000000049454e44ae426082";

fn tiny_png() -> Vec<u8> {
  (0..TINY_PNG_HEX.len())
    .step_by(2)
    .map(|index| u8::from_str_radix(&TINY_PNG_HEX[index..index + 2], 16).unwrap())
    .collect()
}

fn copy_dir_recursive(src: &Path, dst: &Path) {
  fs::create_dir_all(dst).unwrap();
  for entry in fs::read_dir(src).unwrap() {
    let entry = entry.unwrap();
    let ty = entry.file_type().unwrap();
    let dest_path = dst.join(entry.file_name());
    if ty.is_dir() {
      copy_dir_recursive(&entry.path(), &dest_path);
    } else if ty.is_file() {
      fs::copy(entry.path(), dest_path).unwrap();
    }
  }
}

#[test]
fn in_folder_media_persists_relative_and_survives_library_relocation() {
  let dir_a = TempDir::new().unwrap();
  let dir_b = TempDir::new().unwrap();
  let ext = TempDir::new().unwrap();
  let paths_a = resolve_data_paths(dir_a.path(), None).unwrap();
  fs::create_dir_all(&paths_a.media_dir).unwrap();

  // 1. In-folder media import and copy-into-folder both write `"media/<rel>"` to `media.json`.
  let inside_file = paths_a.media_dir.join("hero.png");
  fs::write(&inside_file, tiny_png()).unwrap();
  let imported = import_media_files(
    &paths_a,
    &[inside_file.to_string_lossy().into_owned()],
    None,
    None,
  )
  .unwrap();
  let hero_item = &imported.imported[0];
  let hero_url_a = hero_item.media_url.clone();

  let ext_file = ext.path().join("logo.png");
  fs::write(&ext_file, tiny_png()).unwrap();
  let ext_imp = import_media_files(
    &paths_a,
    &[ext_file.to_string_lossy().into_owned()],
    None,
    None,
  )
  .unwrap();
  let logo_id = ext_imp.imported[0].record.id.clone();
  let after_copy = copy_media_into_folder(&paths_a, &logo_id, None).unwrap();
  let logo_item = after_copy
    .items
    .iter()
    .find(|item| item.record.id == logo_id)
    .unwrap();
  let logo_url_a = logo_item.media_url.clone();

  let media_raw: Value =
    serde_json::from_str(&fs::read_to_string(&paths_a.media_file).unwrap()).unwrap();
  let stored_paths: Vec<&str> = media_raw["items"]
    .as_array()
    .unwrap()
    .iter()
    .map(|item| item["filePath"].as_str().unwrap())
    .collect();
  assert!(stored_paths.contains(&"media/hero.png"), "{stored_paths:?}");
  assert!(stored_paths.contains(&"media/logo.png"), "{stored_paths:?}");

  // 2. Settings (`logoMedia`, `emptyBackground.media.src`) store `"media/<rel>"` on disk.
  update_library_settings(
    &paths_a,
    &LibrarySettings::default(),
    &json!({
      "logoMedia": logo_url_a,
      "emptyBackground": {
        "mode": "media",
        "media": { "kind": "image", "src": hero_url_a, "fit": "cover" }
      }
    }),
  )
  .unwrap();
  let settings_raw: Value =
    serde_json::from_str(&fs::read_to_string(&paths_a.settings_library).unwrap()).unwrap();
  assert_eq!(settings_raw["logoMedia"], "media/logo.png");
  assert_eq!(
    settings_raw["emptyBackground"]["media"]["src"],
    "media/hero.png"
  );

  // 3. Song (`slideBackgrounds`) stores `"media/<rel>"` on disk.
  let song = create_new_song(
    &paths_a,
    &CreateSongInput {
      title: Some("Grace".to_string()),
      lyrics_text: Some("[Verse 1]\nLine 1\n".to_string()),
      ..CreateSongInput::default()
    },
    2,
  )
  .unwrap();
  set_song_slide_background(
    &paths_a,
    &song.slug,
    "Verse 1#1",
    Some(&BackgroundSpec {
      kind: BackgroundKind::Image,
      src: hero_url_a.clone(),
      fit: Some(BackgroundFit::Cover),
      muted: None,
      loop_playback: None,
    }),
  )
  .unwrap();
  let song_raw: Value = serde_json::from_str(
    &fs::read_to_string(paths_a.songs_dir.join(&song.slug).join("song.json")).unwrap(),
  )
  .unwrap();
  assert_eq!(
    song_raw["slideBackgrounds"]["Verse 1#1"]["src"],
    "media/hero.png"
  );

  // 4. Presentation (`elements[*].src`) stores `"media/<rel>"` on disk.
  let pres = create_presentation(
    &paths_a,
    &CreatePresentationInput {
      title: "Welcome".to_string(),
      ..CreatePresentationInput::default()
    },
  )
  .unwrap();
  let img_el = LayoutElement {
    id: "el-img".to_string(),
    element_type: LayoutElementType::Image,
    x: 0.0,
    y: 0.0,
    w: 1.0,
    h: 1.0,
    z: 0.0,
    rotation: None,
    opacity: None,
    fill: None,
    stroke: None,
    shadow: None,
    radius: None,
    src: Some(hero_url_a.clone()),
    is_background: Some(true),
    locked: None,
    hidden: None,
    style: TextStyle::default(),
    text: None,
  };
  save_presentation(
    &paths_a,
    &SavePresentationInput {
      slug: pres.slug.clone(),
      title: pres.title.clone(),
      tags: vec![],
      collections: vec![],
      default_template: None,
      sections: vec![Section {
        id: "sec-1".to_string(),
        label: "Slide 1".to_string(),
        section_type: "intro".to_string(),
        slides: vec![Slide {
          id: "slide-1".to_string(),
          lines: vec!["Welcome".to_string()],
          elements: Some(vec![img_el.clone()]),
          ..Slide::default()
        }],
      }],
    },
  )
  .unwrap();
  let pres_raw: Value = serde_json::from_str(
    &fs::read_to_string(
      paths_a
        .presentations_dir
        .join(&pres.slug)
        .join("presentation.json"),
    )
    .unwrap(),
  )
  .unwrap();
  assert_eq!(
    pres_raw["sections"][0]["slides"][0]["elements"][0]["src"],
    "media/hero.png"
  );

  // 5. Template (`elements[*].src`) & Playlist (`items[*].mediaSrc`) store `"media/<rel>"` on disk.
  let mut tpl = default_template();
  tpl.id = "custom-bg".to_string();
  tpl.name = "Custom BG".to_string();
  tpl.elements.push(img_el);
  save_template(&paths_a.templates_dir, &tpl).unwrap();
  let tpl_raw: Value = serde_json::from_str(
    &fs::read_to_string(paths_a.templates_dir.join("custom-bg.json")).unwrap(),
  )
  .unwrap();
  assert_eq!(tpl_raw["elements"][1]["src"], "media/hero.png");

  let pl = create_playlist(
    &paths_a,
    "Sunday",
    &[ServiceItem {
      id: "svc-1".to_string(),
      kind: ServiceItemKind::Media,
      title: "hero.png".to_string(),
      media_id: Some(hero_item.record.id.clone()),
      media_kind: Some(MediaKind::Image),
      media_src: Some(hero_url_a),
      media_name: Some("hero.png".to_string()),
      ..ServiceItem::default()
    }],
  )
  .unwrap();
  let pl_raw: Value = serde_json::from_str(
    &fs::read_to_string(paths_a.playlists_dir.join(format!("{}.json", pl.id))).unwrap(),
  )
  .unwrap();
  assert_eq!(pl_raw["items"][0]["mediaSrc"], "media/hero.png");

  // 6. Simulate cloud sync / copy of the whole library folder to a brand-new location `dir_b`.
  copy_dir_recursive(dir_a.path(), dir_b.path());
  let paths_b = resolve_data_paths(dir_b.path(), None).unwrap();
  let expected_hero_url_b = path_to_media_url(&paths_b.media_dir.join("hero.png"));
  let expected_logo_url_b = path_to_media_url(&paths_b.media_dir.join("logo.png"));

  let snap_b = list_media(&paths_b, None).unwrap();
  assert_eq!(snap_b.items.len(), 2);
  assert!(snap_b.items.iter().all(|item| !item.missing_on_disk));
  assert!(
    snap_b
      .items
      .iter()
      .all(|item| !item.is_outside_media_folder)
  );

  let song_b = read_song(&paths_b, &song.slug).unwrap();
  assert_eq!(
    song_b.slide_backgrounds.as_ref().unwrap()["Verse 1#1"].src,
    expected_hero_url_b
  );

  let pres_b = read_presentation(&paths_b, &pres.slug).unwrap();
  assert_eq!(
    pres_b.sections[0].slides[0].elements.as_ref().unwrap()[0]
      .src
      .as_deref(),
    Some(expected_hero_url_b.as_str())
  );

  let tpl_b = read_template(&paths_b.templates_dir, "custom-bg").unwrap();
  assert_eq!(
    tpl_b.elements[1].src.as_deref(),
    Some(expected_hero_url_b.as_str())
  );

  let pl_b = read_playlist(&paths_b, &pl.id).unwrap();
  assert_eq!(
    pl_b.items[0].media_src.as_deref(),
    Some(expected_hero_url_b.as_str())
  );

  let lib_settings_b =
    hydrate_library_settings(&paths_b, load_library_settings(&paths_b, true).unwrap());
  assert_eq!(
    lib_settings_b.logo_media.as_deref(),
    Some(expected_logo_url_b.as_str())
  );
  if let presenting_core::settings::EmptyBackground::Media { media } =
    &lib_settings_b.empty_background
  {
    assert_eq!(media["src"], expected_hero_url_b);
  } else {
    panic!("expected EmptyBackground::Media");
  }

  // `resolve_media_url` also accepts portable `media/<rel>` directly and blocks traversal.
  assert_eq!(
    resolve_media_url(&paths_b, None, "media/hero.png"),
    Some(std::path::absolute(paths_b.media_dir.join("hero.png")).unwrap())
  );
  assert_eq!(
    resolve_media_url(&paths_b, None, "media/../songs/a.txt"),
    None
  );
}
