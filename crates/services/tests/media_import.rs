#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;
use std::path::{Path, PathBuf};

use presenting_core::AppErrorCode;
use presenting_infra::paths::resolve_data_paths;
use presenting_services::media::{
  copy_media_into_folder, import_media_files, list_media, remove_media_item,
};
use tempfile::TempDir;

const TINY_PNG_HEX: &str = "89504e470d0a1a0a0000000d4948445200000001000000010804000000b51c0c020000000b4944415478da63fcff1f0003030200efa2a75b0000000049454e44ae426082";

fn tiny_png() -> Vec<u8> {
  (0..TINY_PNG_HEX.len())
    .step_by(2)
    .map(|index| u8::from_str_radix(&TINY_PNG_HEX[index..index + 2], 16).unwrap())
    .collect()
}

fn absolute_path(path: &Path) -> PathBuf {
  std::path::absolute(path).unwrap()
}

#[test]
fn media_import_inside_outside() {
  let lib = TempDir::new().unwrap();
  let ext = TempDir::new().unwrap();
  let paths = resolve_data_paths(lib.path(), None).unwrap();
  fs::create_dir_all(&paths.media_dir).unwrap();
  let inside = paths.media_dir.join("inside.png");
  let outside = ext.path().join("outside.png");
  fs::write(&inside, tiny_png()).unwrap();
  fs::write(&outside, tiny_png()).unwrap();

  let result = import_media_files(
    &paths,
    &[
      inside.to_string_lossy().into_owned(),
      outside.to_string_lossy().into_owned(),
    ],
    None,
    Some("Stills"),
  )
  .unwrap();
  assert_eq!(result.imported.len(), 2);
  assert_eq!(result.snapshot.items.len(), 2);

  let inside_item = result
    .snapshot
    .items
    .iter()
    .find(|item| item.record.name == "inside.png")
    .unwrap();
  let outside_item = result
    .snapshot
    .items
    .iter()
    .find(|item| item.record.name == "outside.png")
    .unwrap();
  assert!(!inside_item.is_outside_media_folder);
  assert!(
    inside_item
      .record
      .collections
      .contains(&"Stills".to_string())
  );
  assert!(outside_item.is_outside_media_folder);
  assert!(outside_item.media_url.starts_with("media://local/"));
  assert!(inside_item.record.id.starts_with("media-"));
  assert_eq!(inside_item.record.id.len(), 14);
  assert!(outside_item.record.id.starts_with("media-"));
  assert_eq!(outside_item.record.id.len(), 14);
}

#[test]
fn media_import_copy_with_collision() {
  let lib = TempDir::new().unwrap();
  let ext = TempDir::new().unwrap();
  let paths = resolve_data_paths(lib.path(), None).unwrap();
  fs::create_dir_all(&paths.media_dir).unwrap();
  fs::write(paths.media_dir.join("backdrop.png"), tiny_png()).unwrap();
  let source = ext.path().join("backdrop.png");
  fs::write(&source, tiny_png()).unwrap();

  let imported = import_media_files(&paths, &[source.to_string_lossy().into_owned()], None, None)
    .unwrap()
    .imported;
  let outside_item = &imported[0];
  assert!(outside_item.is_outside_media_folder);
  let id = outside_item.record.id.clone();

  let snapshot = copy_media_into_folder(&paths, &id, None).unwrap();
  let updated = snapshot
    .items
    .iter()
    .find(|item| item.record.id == id)
    .unwrap();
  assert!(!updated.is_outside_media_folder);
  let copied = Path::new(&updated.record.file_path);
  assert_eq!(
    copied.parent(),
    Some(absolute_path(&paths.media_dir).as_path())
  );
  assert_eq!(copied.file_name().unwrap(), "backdrop-1.png");
  assert!(copied.is_file());
  assert!(source.is_file());
}

#[test]
fn media_import_dedup_and_defaults() {
  let lib = TempDir::new().unwrap();
  let ext = TempDir::new().unwrap();
  let paths = resolve_data_paths(lib.path(), None).unwrap();
  let dedup = ext.path().join("dedup.png");
  fs::write(&dedup, tiny_png()).unwrap();
  let dedup_arg = dedup.to_string_lossy().into_owned();

  let first = import_media_files(&paths, std::slice::from_ref(&dedup_arg), None, None).unwrap();
  assert_eq!(first.imported.len(), 1);
  assert_eq!(
    first.imported[0].record.collections,
    vec!["Stills".to_string()]
  );

  let second = import_media_files(
    &paths,
    std::slice::from_ref(&dedup_arg),
    None,
    Some("Easter"),
  )
  .unwrap();
  assert_eq!(second.snapshot.items.len(), 1);
  assert_eq!(
    second.snapshot.items[0].record.collections,
    vec!["Stills".to_string(), "Easter".to_string()]
  );
  assert!(second.snapshot.collections.contains(&"Easter".to_string()));

  let all = ext.path().join("all.png");
  fs::write(&all, tiny_png()).unwrap();
  let third = import_media_files(
    &paths,
    &[all.to_string_lossy().into_owned()],
    None,
    Some("All Media"),
  )
  .unwrap();
  assert!(
    !third
      .snapshot
      .collections
      .contains(&"All Media".to_string())
  );

  let blank = import_media_files(&paths, &["   ".to_string(), String::new()], None, None).unwrap();
  assert!(blank.imported.is_empty());
  assert_eq!(blank.snapshot.items.len(), 2);
}

#[test]
fn media_import_remove_keeps_file() {
  let lib = TempDir::new().unwrap();
  let ext = TempDir::new().unwrap();
  let paths = resolve_data_paths(lib.path(), None).unwrap();
  let cross = ext.path().join("cross.png");
  fs::write(&cross, tiny_png()).unwrap();

  let imported = import_media_files(&paths, &[cross.to_string_lossy().into_owned()], None, None)
    .unwrap()
    .imported;
  let id = imported[0].record.id.clone();

  let snapshot = remove_media_item(&paths, &id, None).unwrap();
  assert!(snapshot.items.is_empty());
  assert!(cross.is_file());

  let again = remove_media_item(&paths, &id, None).unwrap_err();
  assert_eq!(again.code, AppErrorCode::NotFound);
  assert_eq!(again.message, format!("Media item not found: \"{id}\""));
  assert!(list_media(&paths, None).unwrap().items.is_empty());
}

#[test]
fn media_import_copy_errors() {
  let lib = TempDir::new().unwrap();
  let ext = TempDir::new().unwrap();
  let paths = resolve_data_paths(lib.path(), None).unwrap();
  fs::create_dir_all(&paths.media_dir).unwrap();

  let unknown = copy_media_into_folder(&paths, "zz", None).unwrap_err();
  assert_eq!(unknown.code, AppErrorCode::NotFound);

  let gone = ext.path().join("gone.png");
  fs::write(&gone, tiny_png()).unwrap();
  let gone_item = import_media_files(&paths, &[gone.to_string_lossy().into_owned()], None, None)
    .unwrap()
    .imported[0]
    .record
    .id
    .clone();
  fs::remove_file(&gone).unwrap();
  let missing = copy_media_into_folder(&paths, &gone_item, None).unwrap_err();
  assert_eq!(missing.code, AppErrorCode::NotFound);
  assert!(
    missing
      .message
      .starts_with("Source media file is missing on disk: "),
    "unexpected message: {}",
    missing.message
  );

  let inside = paths.media_dir.join("inside.png");
  fs::write(&inside, tiny_png()).unwrap();
  let inside_item =
    import_media_files(&paths, &[inside.to_string_lossy().into_owned()], None, None)
      .unwrap()
      .imported[0]
      .record
      .id
      .clone();
  let before = list_media(&paths, None).unwrap();
  let after = copy_media_into_folder(&paths, &inside_item, None).unwrap();
  assert_eq!(after, before);
  assert_eq!(fs::read_dir(&paths.media_dir).unwrap().count(), 1);
}
