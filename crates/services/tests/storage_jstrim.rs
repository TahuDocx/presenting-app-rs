//! Integration tests: `presenting_services::storage` trims like JS `String.prototype.trim`
//! (U+FEFF stripped, U+0085 kept).
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;

use presenting_core::AppErrorCode;
use presenting_core::content::SongMeta;
use presenting_core::library_types::{
  CreateSongInput, ImportSongInput, SaveSongInput, UpdateSongPropertiesInput,
};
use presenting_core::types::BackgroundSpec;
use presenting_infra::paths::{DataPaths, resolve_data_paths};
use presenting_services::storage::{
  assert_safe_slug, create_new_song, import_song, normalize_optional_string, normalize_tags,
  read_song, save_song, set_song_slide_background, update_song_arrangement, update_song_properties,
  update_song_section_type,
};
use serde_json::{Value, json};
use tempfile::{TempDir, tempdir};

const B: &str = "\u{feff}";
const N: &str = "\u{85}";

fn lib() -> (TempDir, DataPaths) {
  let dir = tempdir().unwrap();
  let paths = resolve_data_paths(dir.path(), None).unwrap();
  let song_dir = paths.songs_dir.join("grace");
  fs::create_dir_all(&song_dir).unwrap();
  fs::write(
    song_dir.join("song.json"),
    r#"{"schemaVersion":1,"slug":"grace","title":"Grace","tags":[],"collections":[]}"#,
  )
  .unwrap();
  fs::write(song_dir.join("lyrics.txt"), "[Verse 1]\nHello\n").unwrap();
  (dir, paths)
}

fn write_meta(paths: &DataPaths, meta: &Value) {
  fs::write(
    paths.songs_dir.join("grace").join("song.json"),
    serde_json::to_string(meta).unwrap(),
  )
  .unwrap();
}

fn bg(kind: &str, src: &str) -> BackgroundSpec {
  serde_json::from_value::<BackgroundSpec>(json!({"kind": kind, "src": src})).unwrap()
}

fn strs(items: &[&str]) -> Vec<String> {
  items.iter().map(|s| s.to_string()).collect()
}

#[test]
fn jstrim_storage_slug_and_strings() {
  let (_dir, paths) = lib();
  assert_eq!(assert_safe_slug(&format!("{B}grace")).unwrap(), "grace");
  assert!(assert_safe_slug(&format!("{N}grace")).is_err());
  assert!(assert_safe_slug(&format!("grace{N}")).is_err());
  assert_eq!(
    read_song(&paths, &format!("{B}grace")).unwrap().slug,
    "grace"
  );
  assert!(read_song(&paths, &format!("{N}grace")).is_err());

  assert_eq!(
    normalize_optional_string(Some(&format!("{B}x{B}"))),
    Some("x".to_string())
  );
  assert_eq!(normalize_optional_string(Some(N)), Some(N.to_string()));
  assert_eq!(normalize_optional_string(Some(B)), None);
  assert_eq!(
    normalize_tags(&[
      format!("{B}t"),
      "T".to_string(),
      N.to_string(),
      B.to_string()
    ]),
    vec!["t".to_string(), N.to_string()]
  );
}

#[test]
fn jstrim_storage_read_meta() {
  let (_dir, paths) = lib();
  write_meta(
    &paths,
    &json!({
      "schemaVersion": 1, "slug": "grace", "title": format!("{B}Grace{B}"),
      "tags": ["a"], "collections": [],
      "arrangement": [format!("{B}Verse 1"), N, B],
      "slideBackgrounds": {
        format!("{B}Verse 1#1"): {"kind": "image", "src": format!("{B}a.png")},
        format!("{N}k#1"): {"kind": "image", "src": format!("{N}b.png")},
        B: {"kind": "image", "src": "c.png"},
        "k2": {"kind": "image", "src": B}
      }
    }),
  );
  let song = read_song(&paths, "grace").unwrap();
  assert_eq!(song.title, "Grace");
  assert_eq!(song.arrangement, Some(strs(&["Verse 1", N])));
  assert_eq!(
    serde_json::to_value(&song.slide_backgrounds).unwrap(),
    json!({
      "Verse 1#1": {"kind": "image", "src": "a.png"},
      format!("{N}k#1"): {"kind": "image", "src": format!("{N}b.png")}
    })
  );

  let (_dir2, paths2) = lib();
  write_meta(
    &paths2,
    &json!({"schemaVersion": 1, "slug": "grace", "title": N, "tags": [], "collections": []}),
  );
  assert_eq!(read_song(&paths2, "grace").unwrap().title, N);
}

#[test]
fn jstrim_storage_create_import() {
  let (_dir, paths) = lib();
  let song = create_new_song(
    &paths,
    &CreateSongInput {
      title: Some(N.to_string()),
      ..CreateSongInput::default()
    },
    2,
  )
  .unwrap();
  assert_eq!(song.title, N);
  assert_eq!(song.slug, "untitled-song");

  let (_dir, paths) = lib();
  let err = create_new_song(
    &paths,
    &CreateSongInput {
      title: Some(B.to_string()),
      ..CreateSongInput::default()
    },
    2,
  )
  .unwrap_err();
  assert_eq!(err.code, AppErrorCode::InvalidInput);
  assert_eq!(err.message, "Song title or lyrics cannot be empty.");

  let err = create_new_song(
    &paths,
    &CreateSongInput {
      title: Some(B.to_string()),
      lyrics_text: Some(B.to_string()),
      ..CreateSongInput::default()
    },
    2,
  )
  .unwrap_err();
  assert_eq!(err.message, "Song title or lyrics cannot be empty.");

  let (_dir, paths) = lib();
  let song = create_new_song(
    &paths,
    &CreateSongInput {
      title: Some(format!("{B}Hi{B}")),
      author: Some(format!("{B}A{B}")),
      key: Some(N.to_string()),
      ccli: Some(B.to_string()),
      copyright: Some(format!("{N}c")),
      tags: Some(vec![format!("{B}t"), "T".to_string(), N.to_string()]),
      ..CreateSongInput::default()
    },
    2,
  )
  .unwrap();
  assert_eq!(song.title, "Hi");
  assert_eq!(song.slug, "hi");
  assert_eq!(song.author, Some("A".to_string()));
  assert_eq!(song.key, Some(N.to_string()));
  assert_eq!(song.ccli, None);
  assert_eq!(song.copyright, Some(format!("{N}c")));
  assert_eq!(song.tags, strs(&["t", N]));

  let err = import_song(
    &paths,
    &ImportSongInput {
      lyrics_text: B.to_string(),
      ..ImportSongInput::default()
    },
    2,
  )
  .unwrap_err();
  assert_eq!(err.message, "Lyrics text cannot be empty.");
}

#[test]
fn jstrim_storage_update_save() {
  let (_dir, paths) = lib();
  let song = update_song_properties(
    &paths,
    &UpdateSongPropertiesInput {
      slug: "grace".to_string(),
      title: N.to_string(),
      author: Some(format!("{B}A")),
      key: Some(N.to_string()),
      tags: vec![
        format!("{B}Hymn"),
        "hymn".to_string(),
        N.to_string(),
        B.to_string(),
      ],
      ..UpdateSongPropertiesInput::default()
    },
  )
  .unwrap();
  assert_eq!(song.title, N);
  assert_eq!(song.author, Some("A".to_string()));
  assert_eq!(song.key, Some(N.to_string()));
  assert_eq!(song.tags, strs(&["Hymn", N]));

  let (_dir, paths) = lib();
  let err = update_song_properties(
    &paths,
    &UpdateSongPropertiesInput {
      slug: "grace".to_string(),
      title: B.to_string(),
      ..UpdateSongPropertiesInput::default()
    },
  )
  .unwrap_err();
  assert_eq!(err.message, "Song title cannot be empty.");

  let song = update_song_properties(
    &paths,
    &UpdateSongPropertiesInput {
      slug: format!("{B}grace"),
      title: format!("{B}New{B}"),
      ..UpdateSongPropertiesInput::default()
    },
  )
  .unwrap();
  assert_eq!(song.title, "New");
  assert_eq!(song.slug, "grace");

  let meta_of = |title: &str, backgrounds: Value| -> SongMeta {
    serde_json::from_value(json!({
      "schemaVersion": 1, "slug": "grace", "title": title,
      "tags": [], "collections": [], "slideBackgrounds": backgrounds
    }))
    .unwrap()
  };
  let (_dir, paths) = lib();
  let err = save_song(
    &paths,
    &SaveSongInput {
      slug: "grace".to_string(),
      meta: meta_of(B, json!({})),
      lyrics_raw: "[Verse 1]\nHello\n".to_string(),
    },
  )
  .unwrap_err();
  assert_eq!(err.message, "Song title cannot be empty.");

  let song = save_song(
    &paths,
    &SaveSongInput {
      slug: "grace".to_string(),
      meta: meta_of(
        &format!("{B}X{B}"),
        json!({format!("{B}k#1"): {"kind": "image", "src": format!("{B}a.png")}}),
      ),
      lyrics_raw: "[Verse 1]\nHello\n".to_string(),
    },
  )
  .unwrap();
  assert_eq!(song.title, "X");
  assert_eq!(
    serde_json::to_value(&song.slide_backgrounds).unwrap(),
    json!({"k#1": {"kind": "image", "src": "a.png"}})
  );
}

#[test]
fn jstrim_storage_patch_ops() {
  let (_dir, paths) = lib();
  let song = update_song_section_type(
    &paths,
    "grace",
    &format!("{B}Verse 1{B}"),
    &format!("{B}verse{B}"),
  )
  .unwrap();
  assert_eq!(
    serde_json::to_value(&song.section_types).unwrap(),
    json!({"Verse 1": "verse"})
  );

  let (_dir, paths) = lib();
  let song = update_song_section_type(&paths, "grace", &format!("{N}V"), "verse").unwrap();
  assert_eq!(
    serde_json::to_value(&song.section_types).unwrap(),
    json!({format!("{N}V"): "verse"})
  );
  let msg = "Section label and section type must be non-empty.";
  assert_eq!(
    update_song_section_type(&paths, "grace", B, "verse")
      .unwrap_err()
      .message,
    msg
  );
  assert_eq!(
    update_song_section_type(&paths, "grace", "V", B)
      .unwrap_err()
      .message,
    msg
  );

  let (_dir, paths) = lib();
  let arr = vec![format!("{B}Verse 1"), N.to_string(), B.to_string()];
  let song = update_song_arrangement(&paths, "grace", Some(&arr)).unwrap();
  assert_eq!(song.arrangement, Some(strs(&["Verse 1", N])));
  let only_b = vec![B.to_string()];
  let song = update_song_arrangement(&paths, "grace", Some(&only_b)).unwrap();
  assert_eq!(song.arrangement, None);
  let song = update_song_arrangement(&paths, "grace", None).unwrap();
  assert_eq!(song.arrangement, None);

  let (_dir, paths) = lib();
  let song = set_song_slide_background(
    &paths,
    "grace",
    &format!("{B}Verse 1#1"),
    Some(&bg("image", &format!("{B}a.png"))),
  )
  .unwrap();
  assert_eq!(
    serde_json::to_value(&song.slide_backgrounds).unwrap(),
    json!({"Verse 1#1": {"kind": "image", "src": "a.png"}})
  );

  let (_dir, paths) = lib();
  let song = set_song_slide_background(
    &paths,
    "grace",
    &format!("{N}k"),
    Some(&bg("video", "v.mp4")),
  )
  .unwrap();
  assert_eq!(
    serde_json::to_value(&song.slide_backgrounds).unwrap(),
    json!({format!("{N}k"): {"kind": "video", "src": "v.mp4"}})
  );
  assert_eq!(
    set_song_slide_background(&paths, "grace", B, Some(&bg("image", "a.png")))
      .unwrap_err()
      .message,
    "Slide background key cannot be empty."
  );
  assert_eq!(
    set_song_slide_background(&paths, "grace", "k", Some(&bg("image", B)))
      .unwrap_err()
      .message,
    "Invalid slide background media spec."
  );
}
