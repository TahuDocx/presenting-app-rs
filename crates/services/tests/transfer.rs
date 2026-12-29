#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;
use std::path::Path;

use presenting_core::AppErrorCode;
use presenting_core::content::{Section, Slide};
use presenting_core::library_types::{
  CreatePresentationInput, CreateSongInput, SavePresentationInput,
};
use presenting_core::media::MediaKind;
use presenting_core::service::{ServiceItem, ServiceItemKind};
use presenting_core::settings::{LibrarySettings, MachineSettings};
use presenting_core::transfer::{
  ExportLibraryTransferOptions, ExportServiceBundleOptions, ImportTransferOptions,
  TRANSFER_MANIFEST_FILE, TransferArchiveKind, TransferConflictPolicy,
};
use presenting_core::types::{
  BackgroundFit, BackgroundKind, BackgroundSpec, LayoutElement, LayoutElementType, TextStyle,
  default_stage_layout, default_template,
};
use presenting_infra::archive::{ZipEntry, ZipTime, create_zip_buffer, extract_zip_entries};
use presenting_infra::config::{
  load_library_settings, load_machine_settings, save_machine_settings,
};
use presenting_infra::paths::resolve_data_paths;
use presenting_services::backup::BackupClock;
use presenting_services::media::{import_media_files, list_media, path_to_media_url};
use presenting_services::playlists::{create_playlist, list_playlists, read_playlist};
use presenting_services::presentations::{
  create_presentation, list_presentations, read_presentation, save_presentation,
};
use presenting_services::search::query_search_index;
use presenting_services::settings::{hydrate_library_settings, update_library_settings};
use presenting_services::stage_layouts::{list_stage_layouts, save_stage_layout};
use presenting_services::storage::{
  create_new_song, list_songs, patch_song_meta, read_song, set_song_slide_background,
};
use presenting_services::templates::{list_templates, save_template};
use presenting_services::transfer::{
  export_library_transfer, export_service_bundle, import_transfer_archive, inspect_transfer_archive,
};
use serde_json::{Value, json};
use tempfile::TempDir;

const TINY_PNG_HEX: &str = "89504e470d0a1a0a0000000d4948445200000001000000010804000000b51c0c020000000b4944415478da63fcff1f0003030200efa2a75b0000000049454e44ae426082";

fn tiny_png() -> Vec<u8> {
  (0..TINY_PNG_HEX.len())
    .step_by(2)
    .map(|index| u8::from_str_radix(&TINY_PNG_HEX[index..index + 2], 16).unwrap())
    .collect()
}

fn image_element(id: &str, src: &str, is_bg: bool) -> LayoutElement {
  LayoutElement {
    id: id.to_string(),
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
    src: Some(src.to_string()),
    is_background: Some(is_bg),
    locked: None,
    hidden: None,
    style: TextStyle::default(),
    text: None,
  }
}

#[test]
fn full_library_transfer_bundles_external_media_preserves_machine_settings_and_imports_cleanly() {
  let profile_a = TempDir::new().unwrap();
  let profile_b = TempDir::new().unwrap();
  let ext_dir = TempDir::new().unwrap();
  let out_dir = TempDir::new().unwrap();

  let paths_a = resolve_data_paths(profile_a.path(), None).unwrap();
  fs::create_dir_all(&paths_a.media_dir).unwrap();
  fs::create_dir_all(&paths_a.bibles_dir).unwrap();

  // Seed custom machine settings on A (must NOT leak into archive) and B (must NOT be overwritten).
  let machine_a = MachineSettings {
    output_monitor: Some("DISPLAY-A".to_string()),
    ..MachineSettings::default()
  };
  save_machine_settings(profile_a.path(), &machine_a).unwrap();

  let machine_b = MachineSettings {
    output_monitor: Some("DISPLAY-B".to_string()),
    ..MachineSettings::default()
  };
  save_machine_settings(profile_b.path(), &machine_b).unwrap();

  // Seed bundled + custom Bibles on A.
  fs::write(paths_a.bibles_dir.join("kjv.sqlite"), b"bundled-kjv").unwrap();
  fs::write(
    paths_a.bibles_dir.join("tb_id.sqlite"),
    b"custom-bible-bytes",
  )
  .unwrap();

  // Seed in-folder media + outside-folder media on A.
  let in_file = paths_a.media_dir.join("in_bg.png");
  fs::write(&in_file, tiny_png()).unwrap();
  let out_file = ext_dir.path().join("outside_clip.png");
  fs::write(&out_file, tiny_png()).unwrap();
  let imported_media = import_media_files(
    &paths_a,
    &[
      in_file.to_string_lossy().into_owned(),
      out_file.to_string_lossy().into_owned(),
    ],
    None,
    None,
  )
  .unwrap();
  let outside_item = imported_media
    .imported
    .iter()
    .find(|item| item.record.name == "outside_clip.png")
    .unwrap();
  let outside_url = outside_item.media_url.clone();
  let inside_item = imported_media
    .imported
    .iter()
    .find(|item| item.record.name == "in_bg.png")
    .unwrap();
  let inside_url = inside_item.media_url.clone();

  // Configure library settings with custom mediaFolder + logoMedia pointing to outside file.
  update_library_settings(
    &paths_a,
    &LibrarySettings::default(),
    &json!({
      "mediaFolder": ext_dir.path().to_string_lossy(),
      "logoMedia": outside_url,
      "emptyBackground": {
        "mode": "media",
        "media": { "kind": "image", "src": inside_url, "fit": "cover" }
      }
    }),
  )
  .unwrap();

  // Song referencing outside media as slide background.
  let song = create_new_song(
    &paths_a,
    &CreateSongInput {
      title: Some("Kasih Setia".to_string()),
      lyrics_text: Some("[Verse 1]\nKasih setia-Mu nyata\n".to_string()),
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
      src: outside_url.clone(),
      fit: Some(BackgroundFit::Cover),
      muted: None,
      loop_playback: None,
    }),
  )
  .unwrap();

  // Presentation referencing outside media in slide element.
  let pres = create_presentation(
    &paths_a,
    &CreatePresentationInput {
      title: "Sunday Welcome".to_string(),
      ..CreatePresentationInput::default()
    },
  )
  .unwrap();
  save_presentation(
    &paths_a,
    &SavePresentationInput {
      slug: pres.slug.clone(),
      title: pres.title.clone(),
      tags: vec!["sunday".to_string()],
      collections: vec![],
      default_template: None,
      sections: vec![Section {
        id: "sec-1".to_string(),
        label: "Slide 1".to_string(),
        section_type: "intro".to_string(),
        slides: vec![Slide {
          id: "slide-1".to_string(),
          lines: vec!["Welcome Home".to_string()],
          elements: Some(vec![image_element("el-1", &outside_url, true)]),
          ..Slide::default()
        }],
      }],
    },
  )
  .unwrap();

  // Playlist referencing song, presentation, and outside media item.
  let playlist = create_playlist(
    &paths_a,
    "Sunday Morning",
    &[
      ServiceItem {
        id: "svc-1".to_string(),
        kind: ServiceItemKind::Song,
        title: song.title.clone(),
        song_slug: Some(song.slug.clone()),
        ..ServiceItem::default()
      },
      ServiceItem {
        id: "svc-2".to_string(),
        kind: ServiceItemKind::Presentation,
        title: pres.title.clone(),
        presentation_slug: Some(pres.slug.clone()),
        ..ServiceItem::default()
      },
      ServiceItem {
        id: "svc-3".to_string(),
        kind: ServiceItemKind::Media,
        title: outside_item.record.name.clone(),
        media_id: Some(outside_item.record.id.clone()),
        media_kind: Some(MediaKind::Image),
        media_src: Some(outside_url),
        media_name: Some(outside_item.record.name.clone()),
        ..ServiceItem::default()
      },
    ],
  )
  .unwrap();

  // Export full transfer archive with custom Bibles included.
  let zip_path = out_dir.path().join("full-transfer.zip");
  let exported = export_library_transfer(
    &paths_a,
    None,
    &ExportLibraryTransferOptions {
      destination_path: zip_path.to_string_lossy().into_owned(),
      include_custom_bibles: true,
    },
    BackupClock::utc(1_798_000_000_000),
  )
  .unwrap();
  assert_eq!(exported.kind, TransferArchiveKind::FullLibrary);
  assert_eq!(exported.missing_media_count, 0);
  assert_eq!(exported.counts.songs, 1);
  assert_eq!(exported.counts.presentations, 1);
  assert_eq!(exported.counts.playlists, 1);
  assert_eq!(exported.counts.media_files, 2);
  assert_eq!(exported.counts.custom_bibles, 1);

  // Verify archive never includes settings.machine.json or bundled kjv.sqlite, and includes manifest.
  let entries = extract_zip_entries(&fs::read(&zip_path).unwrap()).unwrap();
  assert!(entries.iter().any(|e| e.name == TRANSFER_MANIFEST_FILE));
  assert!(!entries.iter().any(|e| e.name == "settings.machine.json"));
  assert!(!entries.iter().any(|e| e.name == "bibles/kjv.sqlite"));
  assert!(entries.iter().any(|e| e.name == "bibles/tb_id.sqlite"));

  // Delete outside source folder to prove Computer B doesn't depend on Computer A's disk!
  drop(ext_dir);

  // Inspect & import into clean Profile B.
  let paths_b = resolve_data_paths(profile_b.path(), None).unwrap();
  let preview = inspect_transfer_archive(&paths_b, &zip_path).unwrap();
  assert_eq!(preview.manifest.kind, TransferArchiveKind::FullLibrary);
  assert!(preview.can_replace_library);
  assert_eq!(preview.conflicts.total, 0);

  let imported = import_transfer_archive(
    &paths_b,
    &ImportTransferOptions {
      zip_path: zip_path.to_string_lossy().into_owned(),
      conflict_policy: TransferConflictPolicy::MergeKeepNewer,
    },
  )
  .unwrap();
  assert_eq!(imported.kind, TransferArchiveKind::FullLibrary);
  assert!(imported.imported_files > 0);

  // Target machine settings preserved untouched!
  assert_eq!(
    load_machine_settings(profile_b.path())
      .unwrap()
      .output_monitor
      .as_deref(),
    Some("DISPLAY-B")
  );

  // Target library settings reset mediaFolder to null and hydrate logo/emptyBackground cleanly!
  let lib_b = hydrate_library_settings(&paths_b, load_library_settings(&paths_b, true).unwrap());
  assert_eq!(lib_b.media_folder, None);
  let expected_out_b = path_to_media_url(&paths_b.media_dir.join("outside_clip.png"));
  assert_eq!(lib_b.logo_media.as_deref(), Some(expected_out_b.as_str()));

  // Media snapshot on B has zero missingOnDisk and zero outside folder!
  let media_b = list_media(&paths_b, None).unwrap();
  assert_eq!(media_b.items.len(), 2);
  assert!(media_b.items.iter().all(|item| !item.missing_on_disk));
  assert!(
    media_b
      .items
      .iter()
      .all(|item| !item.is_outside_media_folder)
  );

  // Song, presentation, playlist, custom Bible, and FTS5 index all work on B!
  let song_b = read_song(&paths_b, &song.slug).unwrap();
  assert_eq!(
    song_b.slide_backgrounds.as_ref().unwrap()["Verse 1#1"].src,
    expected_out_b
  );
  let pres_b = read_presentation(&paths_b, &pres.slug).unwrap();
  assert_eq!(
    pres_b.sections[0].slides[0].elements.as_ref().unwrap()[0]
      .src
      .as_deref(),
    Some(expected_out_b.as_str())
  );
  let pl_b = read_playlist(&paths_b, &playlist.id).unwrap();
  assert_eq!(
    pl_b.items[2].media_src.as_deref(),
    Some(expected_out_b.as_str())
  );
  assert!(paths_b.bibles_dir.join("tb_id.sqlite").is_file());
  let search_b = query_search_index(&paths_b, "nyata", None).unwrap();
  assert_eq!(search_b.hits.len(), 1);
  assert_eq!(search_b.hits[0].slug, song.slug);
}

#[test]
fn single_service_bundle_exports_only_referenced_dependencies_and_merges_into_target() {
  let prep_dir = TempDir::new().unwrap();
  let booth_dir = TempDir::new().unwrap();
  let out_dir = TempDir::new().unwrap();

  let prep_paths = resolve_data_paths(prep_dir.path(), None).unwrap();
  let booth_paths = resolve_data_paths(booth_dir.path(), None).unwrap();
  fs::create_dir_all(&prep_paths.media_dir).unwrap();

  // Prep laptop has 2 songs, 2 presentations, 2 media files, custom template, stage layout — only 1 of each in service.
  let used_img = prep_paths.media_dir.join("used.png");
  let unused_img = prep_paths.media_dir.join("unused.png");
  fs::write(&used_img, tiny_png()).unwrap();
  fs::write(&unused_img, tiny_png()).unwrap();
  let media = import_media_files(
    &prep_paths,
    &[
      used_img.to_string_lossy().into_owned(),
      unused_img.to_string_lossy().into_owned(),
    ],
    None,
    None,
  )
  .unwrap();
  let used_media = media
    .imported
    .iter()
    .find(|m| m.record.name == "used.png")
    .unwrap();

  let mut used_tpl = default_template();
  used_tpl.id = "service-tpl".to_string();
  used_tpl.name = "Service Tpl".to_string();
  save_template(&prep_paths.templates_dir, &used_tpl).unwrap();

  let mut unused_tpl = default_template();
  unused_tpl.id = "unused-tpl".to_string();
  unused_tpl.name = "Unused Tpl".to_string();
  save_template(&prep_paths.templates_dir, &unused_tpl).unwrap();

  let mut stage_layout = default_stage_layout();
  stage_layout.id = "custom-stage".to_string();
  stage_layout.name = "Custom Stage".to_string();
  save_stage_layout(&prep_paths, &stage_layout).unwrap();

  let used_song = create_new_song(
    &prep_paths,
    &CreateSongInput {
      title: Some("Used Song".to_string()),
      lyrics_text: Some("[Verse 1]\nUsed lyric\n".to_string()),
      ..CreateSongInput::default()
    },
    2,
  )
  .unwrap();
  patch_song_meta(&prep_paths, &used_song.slug, |meta| {
    meta.default_template = Some("service-tpl".to_string());
  })
  .unwrap();
  set_song_slide_background(
    &prep_paths,
    &used_song.slug,
    "Verse 1#1",
    Some(&BackgroundSpec {
      kind: BackgroundKind::Image,
      src: used_media.media_url.clone(),
      fit: Some(BackgroundFit::Cover),
      muted: None,
      loop_playback: None,
    }),
  )
  .unwrap();

  create_new_song(
    &prep_paths,
    &CreateSongInput {
      title: Some("Unused Song".to_string()),
      lyrics_text: Some("[Verse 1]\nNever bundled\n".to_string()),
      ..CreateSongInput::default()
    },
    2,
  )
  .unwrap();

  let used_pres = create_presentation(
    &prep_paths,
    &CreatePresentationInput {
      title: "Used Sermon".to_string(),
      ..CreatePresentationInput::default()
    },
  )
  .unwrap();
  create_presentation(
    &prep_paths,
    &CreatePresentationInput {
      title: "Unused Deck".to_string(),
      ..CreatePresentationInput::default()
    },
  )
  .unwrap();

  let pl = create_playlist(
    &prep_paths,
    "Easter Service",
    &[
      ServiceItem {
        id: "i-1".to_string(),
        kind: ServiceItemKind::Song,
        title: used_song.title.clone(),
        song_slug: Some(used_song.slug.clone()),
        ..ServiceItem::default()
      },
      ServiceItem {
        id: "i-2".to_string(),
        kind: ServiceItemKind::Presentation,
        title: used_pres.title.clone(),
        presentation_slug: Some(used_pres.slug.clone()),
        ..ServiceItem::default()
      },
    ],
  )
  .unwrap();

  // Booth PC already has its own song that must remain untouched after importing the service bundle.
  create_new_song(
    &booth_paths,
    &CreateSongInput {
      title: Some("Booth Existing Song".to_string()),
      lyrics_text: Some("[Verse 1]\nStay safe\n".to_string()),
      ..CreateSongInput::default()
    },
    2,
  )
  .unwrap();

  let bundle_zip = out_dir.path().join("easter-bundle.zip");
  let exported = export_service_bundle(
    &prep_paths,
    None,
    &ExportServiceBundleOptions {
      playlist_id: pl.id.clone(),
      destination_path: bundle_zip.to_string_lossy().into_owned(),
    },
    BackupClock::utc(1_798_000_000_000),
  )
  .unwrap();
  assert_eq!(exported.kind, TransferArchiveKind::ServiceBundle);
  assert_eq!(exported.counts.songs, 1);
  assert_eq!(exported.counts.presentations, 1);
  assert_eq!(exported.counts.playlists, 1);
  assert_eq!(exported.counts.templates, 1);
  assert_eq!(exported.counts.media_files, 1);
  assert!(exported.counts.stage_layouts >= 1);

  // Inspect rejects ReplaceLibrary for ServiceBundle.
  let inspected = inspect_transfer_archive(&booth_paths, &bundle_zip).unwrap();
  assert!(!inspected.can_replace_library);
  let replace_err = import_transfer_archive(
    &booth_paths,
    &ImportTransferOptions {
      zip_path: bundle_zip.to_string_lossy().into_owned(),
      conflict_policy: TransferConflictPolicy::ReplaceLibrary,
    },
  )
  .unwrap_err();
  assert_eq!(replace_err.code, AppErrorCode::InvalidInput);

  // Merge bundle onto booth PC.
  let imported = import_transfer_archive(
    &booth_paths,
    &ImportTransferOptions {
      zip_path: bundle_zip.to_string_lossy().into_owned(),
      conflict_policy: TransferConflictPolicy::MergeKeepNewer,
    },
  )
  .unwrap();
  assert_eq!(
    imported.imported_playlist_id.as_deref(),
    Some(pl.id.as_str())
  );

  let booth_songs = list_songs(&booth_paths).unwrap();
  let slugs: Vec<&str> = booth_songs.songs.iter().map(|s| s.slug.as_str()).collect();
  assert!(slugs.contains(&"booth-existing-song"));
  assert!(slugs.contains(&"used-song"));
  assert!(!slugs.contains(&"unused-song"));

  let booth_pres = list_presentations(&booth_paths).unwrap();
  assert_eq!(booth_pres.presentations.len(), 1);
  assert_eq!(booth_pres.presentations[0].slug, used_pres.slug);

  let booth_tpls = list_templates(&booth_paths.templates_dir).unwrap();
  assert!(booth_tpls.templates.iter().any(|t| t.id == "service-tpl"));
  assert!(!booth_tpls.templates.iter().any(|t| t.id == "unused-tpl"));

  let booth_media = list_media(&booth_paths, None).unwrap();
  assert_eq!(booth_media.items.len(), 1);
  assert!(!booth_media.items[0].missing_on_disk);

  let booth_stage = list_stage_layouts(&booth_paths, true).unwrap();
  assert!(booth_stage.layouts.iter().any(|l| l.id == "custom-stage"));

  let booth_playlists = list_playlists(&booth_paths).unwrap();
  assert!(booth_playlists.playlists.iter().any(|p| p.id == pl.id));
}

#[test]
fn conflict_policies_merge_keep_newer_overwrite_and_replace_library() {
  let src_dir = TempDir::new().unwrap();
  let dst_dir = TempDir::new().unwrap();
  let out_dir = TempDir::new().unwrap();
  let src_paths = resolve_data_paths(src_dir.path(), None).unwrap();
  let dst_paths = resolve_data_paths(dst_dir.path(), None).unwrap();

  create_new_song(
    &src_paths,
    &CreateSongInput {
      title: Some("Shared Song".to_string()),
      lyrics_text: Some("[Verse 1]\nFrom archive\n".to_string()),
      ..CreateSongInput::default()
    },
    2,
  )
  .unwrap();
  create_new_song(
    &src_paths,
    &CreateSongInput {
      title: Some("Archive Only".to_string()),
      lyrics_text: Some("[Verse 1]\nOnly in archive\n".to_string()),
      ..CreateSongInput::default()
    },
    2,
  )
  .unwrap();

  // Export with an OLD timestamp (year 2020) so MergeKeepNewer keeps target's newer file.
  let zip_path = out_dir.path().join("old-archive.zip");
  export_library_transfer(
    &src_paths,
    None,
    &ExportLibraryTransferOptions {
      destination_path: zip_path.to_string_lossy().into_owned(),
      include_custom_bibles: false,
    },
    BackupClock::utc(1_577_836_800_000),
  )
  .unwrap();

  // Target has newer Shared Song + Target Only song.
  create_new_song(
    &dst_paths,
    &CreateSongInput {
      title: Some("Shared Song".to_string()),
      lyrics_text: Some("[Verse 1]\nFrom target newer\n".to_string()),
      ..CreateSongInput::default()
    },
    2,
  )
  .unwrap();
  create_new_song(
    &dst_paths,
    &CreateSongInput {
      title: Some("Target Only".to_string()),
      lyrics_text: Some("[Verse 1]\nOnly on target\n".to_string()),
      ..CreateSongInput::default()
    },
    2,
  )
  .unwrap();

  // Dry-run detects 1 song conflict.
  let inspect = inspect_transfer_archive(&dst_paths, &zip_path).unwrap();
  assert_eq!(inspect.conflicts.songs, 1);

  // 1. MergeKeepNewer: keeps target's newer Shared Song, adds Archive Only, preserves Target Only.
  let merged = import_transfer_archive(
    &dst_paths,
    &ImportTransferOptions {
      zip_path: zip_path.to_string_lossy().into_owned(),
      conflict_policy: TransferConflictPolicy::MergeKeepNewer,
    },
  )
  .unwrap();
  assert!(merged.skipped_conflicts >= 1);
  assert!(
    read_song(&dst_paths, "shared-song")
      .unwrap()
      .lyrics_raw
      .contains("From target newer")
  );
  assert!(read_song(&dst_paths, "archive-only").is_ok());
  assert!(read_song(&dst_paths, "target-only").is_ok());

  // 2. OverwriteConflicts: overwrites Shared Song with archive version, still preserves Target Only.
  let overwritten = import_transfer_archive(
    &dst_paths,
    &ImportTransferOptions {
      zip_path: zip_path.to_string_lossy().into_owned(),
      conflict_policy: TransferConflictPolicy::OverwriteConflicts,
    },
  )
  .unwrap();
  assert!(overwritten.overwritten_conflicts >= 1);
  assert!(
    read_song(&dst_paths, "shared-song")
      .unwrap()
      .lyrics_raw
      .contains("From archive")
  );
  assert!(read_song(&dst_paths, "target-only").is_ok());

  // 3. ReplaceLibrary: removes Target Only, keeps only archive songs.
  import_transfer_archive(
    &dst_paths,
    &ImportTransferOptions {
      zip_path: zip_path.to_string_lossy().into_owned(),
      conflict_policy: TransferConflictPolicy::ReplaceLibrary,
    },
  )
  .unwrap();
  assert!(read_song(&dst_paths, "target-only").is_err());
  assert!(read_song(&dst_paths, "shared-song").is_ok());
  assert!(read_song(&dst_paths, "archive-only").is_ok());
}

#[test]
fn import_remaps_legacy_presenting_app_media_urls_and_rejects_zip_slip() {
  let dst_dir = TempDir::new().unwrap();
  let zip_dir = TempDir::new().unwrap();
  let dst_paths = resolve_data_paths(dst_dir.path(), None).unwrap();

  // Hand-crafted legacy archive containing Windows absolute path and React `media://local/...` URLs.
  let manifest = json!({
    "schemaVersion": 1,
    "kind": "fullLibrary",
    "exportedAt": "2026-12-20T00:00:00.000Z",
    "appVersion": "0.1.0",
    "sourcePlatform": "win32",
    "includeCustomBibles": false,
    "counts": {
      "songs": 1, "presentations": 0, "playlists": 0, "templates": 0,
      "stageLayouts": 0, "confidenceLayouts": 0, "mediaFiles": 1, "customBibles": 0
    }
  });
  let entries = vec![
    ZipEntry {
      name: TRANSFER_MANIFEST_FILE.to_string(),
      data: serde_json::to_vec(&manifest).unwrap(),
    },
    ZipEntry {
      name: "media/sky.png".to_string(),
      data: tiny_png(),
    },
    ZipEntry {
      name: "media.json".to_string(),
      data: serde_json::to_vec(&json!({
        "schemaVersion": 1,
        "collections": ["Stills"],
        "items": [{
          "id": "media-legacy01",
          "name": "sky.png",
          "filePath": r"C:\Users\OldPc\AppData\Roaming\presenting-app\media\sky.png",
          "kind": "image",
          "collections": ["Stills"],
          "sizeBytes": 67,
          "codecStatus": "native",
          "addedAt": "2026-12-10T00:00:00.000Z"
        }]
      }))
      .unwrap(),
    },
    ZipEntry {
      name: "settings.library.json".to_string(),
      data: serde_json::to_vec(&json!({
        "schemaVersion": 1,
        "mediaFolder": r"D:\OldMediaFolder",
        "logoMedia": "media://local/C:/Users/OldPc/AppData/Roaming/presenting-app/media/sky.png"
      }))
      .unwrap(),
    },
    ZipEntry {
      name: "songs/legacy-song/lyrics.txt".to_string(),
      data: b"[Verse 1]\nLegacy lyrics\n".to_vec(),
    },
    ZipEntry {
      name: "songs/legacy-song/song.json".to_string(),
      data: serde_json::to_vec(&json!({
        "schemaVersion": 1,
        "slug": "legacy-song",
        "title": "Legacy Song",
        "tags": [],
        "collections": [],
        "slideBackgrounds": {
          "Verse 1#1": {
            "kind": "image",
            "src": "media://local/Users/oldmac/Library/Application%20Support/presenting-app/media/sky.png"
          }
        }
      }))
      .unwrap(),
    },
  ];
  let legacy_zip = zip_dir.path().join("legacy.zip");
  fs::write(
    &legacy_zip,
    create_zip_buffer(&entries, ZipTime::default()).unwrap(),
  )
  .unwrap();

  let result = import_transfer_archive(
    &dst_paths,
    &ImportTransferOptions {
      zip_path: legacy_zip.to_string_lossy().into_owned(),
      conflict_policy: TransferConflictPolicy::OverwriteConflicts,
    },
  )
  .unwrap();
  assert!(
    result.remapped_media_refs >= 3,
    "got {}",
    result.remapped_media_refs
  );

  let expected_url = path_to_media_url(&dst_paths.media_dir.join("sky.png"));
  let media_snap = list_media(&dst_paths, None).unwrap();
  assert_eq!(media_snap.items.len(), 1);
  assert!(!media_snap.items[0].missing_on_disk);
  assert_eq!(media_snap.items[0].media_url, expected_url);

  let song = read_song(&dst_paths, "legacy-song").unwrap();
  assert_eq!(
    song.slide_backgrounds.as_ref().unwrap()["Verse 1#1"].src,
    expected_url
  );
  let settings_raw: Value =
    serde_json::from_str(&fs::read_to_string(&dst_paths.settings_library).unwrap()).unwrap();
  assert!(settings_raw["mediaFolder"].is_null());
  assert_eq!(settings_raw["logoMedia"], "media/sky.png");

  // Zip-slip rejection test (tamper entry name to `../evil.txt` inside raw zip bytes).
  let good = create_zip_buffer(
    &[ZipEntry {
      name: "aaaaa.txt".to_string(),
      data: b"x".to_vec(),
    }],
    ZipTime::default(),
  )
  .unwrap();
  let mut bad_bytes = good;
  let needle = b"aaaaa.txt";
  let repl = b"../ev.txt";
  let mut idx = 0;
  while idx + needle.len() <= bad_bytes.len() {
    if &bad_bytes[idx..idx + needle.len()] == needle {
      bad_bytes[idx..idx + needle.len()].copy_from_slice(repl);
      idx += needle.len();
    } else {
      idx += 1;
    }
  }
  let evil_zip = zip_dir.path().join("evil.zip");
  fs::write(&evil_zip, bad_bytes).unwrap();
  let err = inspect_transfer_archive(&dst_paths, Path::new(&evil_zip)).unwrap_err();
  assert_eq!(err.code, AppErrorCode::InvalidInput);
}
