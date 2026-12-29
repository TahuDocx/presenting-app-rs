//! End-to-end Profile A -> Profile B/C Full Library Transfer & Single Service Bundle verification (M33.4).
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::fs;

use presenting_core::content::{Section, Slide};
use presenting_core::library_types::{
  CreatePresentationInput, CreateSongInput, SavePresentationInput,
};
use presenting_core::media::MediaKind;
use presenting_core::ports::Backend;
use presenting_core::ports::app::AppPort;
use presenting_core::service::{ServiceItem, ServiceItemKind};
use presenting_core::transfer::{
  ExportLibraryTransferOptions, ExportServiceBundleOptions, ImportTransferOptions,
  TransferConflictPolicy,
};
use presenting_core::types::{
  BackgroundFit, BackgroundKind, BackgroundSpec, LayoutElement, LayoutElementType, TextStyle,
};
use presenting_stage::media::PictureSource;
use presenting_ui::state::control::ControlState;
use serde_json::json;
use support::Fixture;
use tempfile::TempDir;

const TINY_PNG_HEX: &str = "89504e470d0a1a0a0000000d4948445200000001000000010804000000b51c0c020000000b4944415478da63fcff1f0003030200efa2a75b0000000049454e44ae426082";

fn tiny_png() -> Vec<u8> {
  (0..TINY_PNG_HEX.len())
    .step_by(2)
    .map(|index| u8::from_str_radix(&TINY_PNG_HEX[index..index + 2], 16).unwrap())
    .collect()
}

#[test]
fn e2e_transfer_full_library_and_service_bundle_across_clean_profiles() {
  let profile_a = Fixture::new();
  let profile_b = Fixture::new();
  let profile_c = Fixture::new();
  let external_dir = TempDir::new().unwrap();
  let archive_dir = TempDir::new().unwrap();

  let be_a: &dyn Backend = &*profile_a.backend;
  let mut ctrl_a = ControlState::new();
  ctrl_a.initialize_studio(be_a);

  // Set distinct machine monitors so we can assert transfer never touches target settings.machine.json.
  be_a.set_output_display(Some("MON-A")).unwrap();
  profile_b.backend.set_output_display(Some("MON-B")).unwrap();

  // Seed external media file + in-folder media file on Profile A.
  let ext_img = external_dir.path().join("worship_bg.png");
  fs::write(&ext_img, tiny_png()).unwrap();
  let imported_media = be_a
    .import_media_files(&[ext_img.to_string_lossy().into_owned()], Some("Stills"))
    .unwrap();
  let media_item = &imported_media.imported[0];
  let media_url_a = media_item.media_url.clone();

  // Seed song + slide background + presentation + playlist on Profile A.
  let song = be_a
    .create_song(&CreateSongInput {
      title: Some("How Great".to_string()),
      lyrics_text: Some("[Verse 1]\nHow great is our God\n".to_string()),
      ..CreateSongInput::default()
    })
    .unwrap();
  be_a
    .set_song_slide_background(
      &song.slug,
      "Verse 1#1",
      Some(&BackgroundSpec {
        kind: BackgroundKind::Image,
        src: media_url_a.clone(),
        fit: Some(BackgroundFit::Cover),
        muted: None,
        loop_playback: None,
      }),
    )
    .unwrap();

  let pres = be_a
    .create_presentation(&CreatePresentationInput {
      title: "Sermon Deck".to_string(),
      ..CreatePresentationInput::default()
    })
    .unwrap();
  be_a
    .save_presentation(&SavePresentationInput {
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
          lines: vec!["Faith Moves Mountains".to_string()],
          elements: Some(vec![LayoutElement {
            id: "el-bg".to_string(),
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
            src: Some(media_url_a.clone()),
            is_background: Some(true),
            locked: None,
            hidden: None,
            style: TextStyle::default(),
            text: None,
          }]),
          ..Slide::default()
        }],
      }],
    })
    .unwrap();

  be_a
    .save_library_settings(&json!({ "logoMedia": media_url_a }))
    .unwrap();

  let playlist = be_a
    .create_playlist(
      "Sunday 9AM",
      Some(&[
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
          title: media_item.record.name.clone(),
          media_id: Some(media_item.record.id.clone()),
          media_kind: Some(MediaKind::Image),
          media_src: Some(media_url_a),
          media_name: Some(media_item.record.name.clone()),
          ..ServiceItem::default()
        },
      ]),
    )
    .unwrap();

  // Export Full Library Transfer + Single Service Bundle from Profile A via ControlState.
  let full_zip = archive_dir.path().join("library-transfer.zip");
  let full_res = ctrl_a
    .export_library_transfer(
      be_a,
      &ExportLibraryTransferOptions {
        destination_path: full_zip.to_string_lossy().into_owned(),
        include_custom_bibles: false,
      },
    )
    .unwrap();
  assert_eq!(full_res.missing_media_count, 0);

  let bundle_zip = archive_dir.path().join("sunday-bundle.zip");
  let bundle_res = ctrl_a
    .export_service_bundle(
      be_a,
      &ExportServiceBundleOptions {
        playlist_id: playlist.id.clone(),
        destination_path: bundle_zip.to_string_lossy().into_owned(),
      },
    )
    .unwrap();
  assert_eq!(bundle_res.missing_media_count, 0);

  // Destroy external media folder from Computer A!
  drop(external_dir);

  // Import Full Library Transfer into clean Profile B via ControlState.
  let be_b: &dyn Backend = &*profile_b.backend;
  let mut ctrl_b = ControlState::new();
  ctrl_b.initialize_studio(be_b);
  let preview_b = ctrl_b
    .inspect_transfer_archive(be_b, &full_zip.to_string_lossy())
    .unwrap();
  assert!(preview_b.can_replace_library);
  assert!(ctrl_b.import_transfer_archive(
    be_b,
    &ImportTransferOptions {
      zip_path: full_zip.to_string_lossy().into_owned(),
      conflict_policy: TransferConflictPolicy::MergeKeepNewer,
    },
  ));

  // Verify Profile B has zero missingOnDisk, readable stage picture bytes, and preserved machine monitor.
  assert_eq!(
    ctrl_b.settings.machine.output_monitor.as_deref(),
    Some("MON-B")
  );
  assert_eq!(ctrl_b.songs.len(), 1);
  assert_eq!(ctrl_b.presentations.len(), 1);
  assert_eq!(ctrl_b.playlists.len(), 1);
  assert_eq!(ctrl_b.media_items.len(), 1);
  assert!(!ctrl_b.media_items[0].missing_on_disk);
  assert!(!ctrl_b.media_items[0].is_outside_media_folder);
  let stage_bytes = profile_b
    .backend
    .read_stage_picture(&ctrl_b.media_items[0].media_url, PictureSource::File);
  assert_eq!(stage_bytes.as_deref(), Some(tiny_png().as_slice()));

  // Import Single Service Bundle into Profile C (which already has its own song).
  let be_c: &dyn Backend = &*profile_c.backend;
  let mut ctrl_c = ControlState::new();
  ctrl_c.initialize_studio(be_c);
  be_c
    .create_song(&CreateSongInput {
      title: Some("Local Booth Song".to_string()),
      lyrics_text: Some("[Verse 1]\nStay intact\n".to_string()),
      ..CreateSongInput::default()
    })
    .unwrap();

  let preview_c = ctrl_c
    .inspect_transfer_archive(be_c, &bundle_zip.to_string_lossy())
    .unwrap();
  assert!(!preview_c.can_replace_library);
  assert!(ctrl_c.import_transfer_archive(
    be_c,
    &ImportTransferOptions {
      zip_path: bundle_zip.to_string_lossy().into_owned(),
      conflict_policy: TransferConflictPolicy::MergeKeepNewer,
    },
  ));

  // Profile C keeps its own song, adds the bundled song/presentation/media/playlist, and auto-opens the playlist!
  assert_eq!(ctrl_c.songs.len(), 2);
  assert_eq!(ctrl_c.presentations.len(), 1);
  assert_eq!(ctrl_c.media_items.len(), 1);
  assert!(!ctrl_c.media_items[0].missing_on_disk);
  assert_eq!(
    ctrl_c.active_playlist.as_ref().map(|p| p.id.as_str()),
    Some(playlist.id.as_str())
  );
  let stage_bytes_c = profile_c
    .backend
    .read_stage_picture(&ctrl_c.media_items[0].media_url, PictureSource::File);
  assert_eq!(stage_bytes_c.as_deref(), Some(tiny_png().as_slice()));
}
