//! `AppBackend` media library, transcode cancel and Bible lookups.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use presenting_app::backend::BackendEvent;
use presenting_core::error::AppErrorCode;
use presenting_core::ports::bible::BiblePort;
use presenting_core::ports::media::MediaPort;
use presenting_stage::media::PictureSource;
use support::{Fixture, assert_locked};

/// 1x1 PNG.
const PNG: [u8; 67] = [
  0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 0x0d, 0x49, 0x48, 0x44, 0x52, 0, 0, 0,
  1, 0, 0, 0, 1, 8, 6, 0, 0, 0, 0x1f, 0x15, 0xc4, 0x89, 0, 0, 0, 0x0a, 0x49, 0x44, 0x41, 0x54,
  0x78, 0x9c, 0x63, 0, 1, 0, 0, 5, 0, 1, 0x0d, 0x0a, 0x2d, 0xb4, 0, 0, 0, 0, 0x49, 0x45, 0x4e,
  0x44, 0xae, 0x42, 0x60, 0x82,
];

#[test]
fn appmedia_library_round_trip() {
  let fx = Fixture::new();
  let be = &*fx.backend;
  let source = tempfile::tempdir().unwrap();
  let file = source.path().join("cross.png");
  std::fs::write(&file, PNG).unwrap();
  *fx.shell.answer.lock().unwrap() = Some(file.clone());

  let picked = be.pick_media_files().unwrap();
  assert_eq!(picked, [file.display().to_string()]);
  assert_eq!(
    fx.take_calls(),
    [
      "pick_files Import Media Files None Media Files=png,jpg,jpeg,webp,gif,svg,bmp,mp4,webm,mov,\
       mkv,avi,wmv,m4v,mp3,wav,ogg,aac,m4a,flac;All Files=* true"
    ]
  );
  let imported = be.import_media_files(&picked, Some("Loops")).unwrap();
  let id = imported.imported[0].record.id.clone();
  assert!(imported.imported[0].is_outside_media_folder);
  let copied = be.copy_media_to_folder(&id).unwrap();
  assert!(!copied.items[0].is_outside_media_folder);
  let tagged = be
    .set_media_collections(&id, &["Stills".to_string()])
    .unwrap();
  assert_eq!(tagged.items[0].record.collections, ["Stills"]);
  let looped = be.set_media_loop(&id, true).unwrap();
  assert_eq!(looped.items[0].record.loop_playback, Some(true));
  let made = be.create_media_collection("New").unwrap();
  assert!(made.collections.contains(&"New".to_string()));
  be.reveal_media(&id).unwrap();
  assert_eq!(fx.take_calls(), ["reveal cross.png"]);
  assert!(be.remove_media(&id).unwrap().items.is_empty());
}

#[test]
fn appmedia_reads_stage_pictures_of_the_library_only() {
  let fx = Fixture::new();
  let be = &*fx.backend;
  let source = tempfile::tempdir().unwrap();
  let file = source.path().join("cross.png");
  std::fs::write(&file, PNG).unwrap();
  let url = presenting_services::media::path_to_media_url(&file);
  assert_eq!(be.read_stage_picture(&url, PictureSource::File), None);
  let imported = be.import_media_files(&[file.display().to_string()], None);
  let url = imported.unwrap().imported[0].media_url.clone();
  let bytes = be.read_stage_picture(&url, PictureSource::File);
  assert_eq!(bytes.as_deref(), Some(PNG.as_slice()));
}

#[test]
fn appmedia_transcode_errors_and_cancel() {
  let fx = Fixture::new();
  let be = &*fx.backend;
  let err = be.transcode_media("missing", None).unwrap_err();
  assert_eq!(err.code, AppErrorCode::NotFound);
  assert!(fx.take_events().is_empty());
  be.cancel_media_transcode("missing").unwrap();
}

#[test]
fn appmedia_locked_library_refuses_every_write() {
  let fx = Fixture::locked();
  let be = &*fx.backend;
  assert_locked(be.import_media_files(&[], None));
  assert_locked(be.copy_media_to_folder("a"));
  assert_locked(be.transcode_media("a", None));
  assert_locked(be.create_media_collection("a"));
  assert_locked(be.set_media_collections("a", &[]));
  assert_locked(be.set_media_loop("a", true));
  assert_locked(be.remove_media("a"));
  assert!(be.list_media().unwrap().items.is_empty());
}

#[test]
fn appmedia_bible_without_databases() {
  let fx = Fixture::new();
  let be = &*fx.backend;
  assert!(be.list_bible_translations().unwrap().is_empty());
  for code in [
    be.get_bible_books("kjv").unwrap_err().code,
    be.get_bible_chapter("kjv", 43, 3).unwrap_err().code,
    be.lookup_bible_reference("kjv", "John 3:16")
      .unwrap_err()
      .code,
  ] {
    assert_eq!(code, AppErrorCode::NotFound);
  }
}

#[test]
fn appmedia_imports_and_searches_a_bible() {
  const BIBLE: &str = "<XMLBIBLE biblename=\"Contoh\"><BIBLEBOOK bnumber=\"43\" bname=\"Yohanes\">\
    <CHAPTER cnumber=\"3\"><VERS vnumber=\"16\">Karena begitu besar kasih Allah</VERS></CHAPTER>\
    </BIBLEBOOK></XMLBIBLE>";
  let source = tempfile::tempdir().unwrap();
  let file = source.path().join("tb.xml");
  std::fs::write(&file, BIBLE).unwrap();
  let fx = Fixture::new();
  let be = &*fx.backend;
  assert_eq!(be.pick_bible_file().unwrap(), None);
  *fx.shell.answer.lock().unwrap() = Some(file.clone());
  let picked = be.pick_bible_file().unwrap().unwrap();
  fx.take_events();
  let info = be.import_bible_xml(&picked).unwrap();
  assert_eq!(be.list_bible_translations().unwrap(), [info.clone()]);
  assert_eq!(
    fx.take_events().last(),
    Some(&BackendEvent::BibleImportProgress(100))
  );
  let found = be.search_bible(&info.id, "kasih").unwrap();
  assert_eq!((found.total, found.verses[0].verse), (1, 16));

  let locked = Fixture::locked();
  assert_locked(locked.backend.import_bible_xml(&picked));
}
