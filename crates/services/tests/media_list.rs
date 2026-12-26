#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;
use std::path::{Path, PathBuf};

use presenting_core::AppErrorCode;
use presenting_infra::paths::resolve_data_paths;
use presenting_services::media::{
  get_media_item_file_path, get_registered_media_file_paths, import_media_files,
  is_path_inside_dir, list_media, media_url_to_path, path_to_media_url, resolve_media_url,
};
use tempfile::TempDir;

fn absolute_string(path: &Path) -> String {
  std::path::absolute(path)
    .unwrap()
    .to_string_lossy()
    .into_owned()
}

#[test]
fn media_list_defaults() {
  let dir = TempDir::new().unwrap();
  let paths = resolve_data_paths(dir.path(), None).unwrap();

  let snap = list_media(&paths, None).unwrap();
  assert_eq!(
    snap.collections,
    vec!["Backgrounds", "Foregrounds", "Stills"]
  );
  assert!(snap.items.is_empty());

  assert!(paths.media_file.is_file());
  let raw: serde_json::Value =
    serde_json::from_str(&fs::read_to_string(&paths.media_file).unwrap()).unwrap();
  assert_eq!(raw["schemaVersion"], 1);

  assert_eq!(snap.media_folder, absolute_string(&paths.media_dir));
}

#[cfg(windows)]
#[test]
fn media_list_urls() {
  assert_eq!(
    path_to_media_url(Path::new(r"C:\Media Files\a b#c.png")),
    "media://local/C:/Media%20Files/a%20b%23c.png"
  );
  assert_eq!(
    path_to_media_url(Path::new(r"C:\m\ünï(1)!~*'.jpg")),
    "media://local/C:/m/%C3%BCn%C3%AF(1)!~*'.jpg"
  );
  assert_eq!(
    path_to_media_url(Path::new(r"D:\x\100%;?&=+,$@.mp4")),
    "media://local/D:/x/100%25%3B%3F%26%3D%2B%2C%24%40.mp4"
  );
  assert_eq!(
    path_to_media_url(Path::new(r"C:\m\中文.png")),
    "media://local/C:/m/%E4%B8%AD%E6%96%87.png"
  );
}

#[cfg(windows)]
#[test]
fn media_list_url_goes_back_to_the_path() {
  for path in [
    r"C:\Media Files\a b#c.png",
    r"C:\m\ünï(1)!~*'.jpg",
    r"D:\x\100%;?&=+,$@.mp4",
    r"C:\m\中文.png",
  ] {
    let back = media_url_to_path(&path_to_media_url(Path::new(path)));
    assert_eq!(back.unwrap(), PathBuf::from(path.replace('\\', "/")));
  }
  for bad in [
    "file:///C:/a.png",
    "media://other/C:/a.png",
    "media://local/",
    "media://local/C:/lib/../secret.png",
    "media://local/C:/lib/%2E%2E/secret.png",
    "media://local/C:/a%00.png",
    "media://local/C:/a%zz.png",
    "media://local/C:/a%F",
    "media://local/C:/a%FF.png",
  ] {
    assert_eq!(media_url_to_path(bad), None, "{bad}");
  }
}

#[test]
fn media_list_stage_reads_only_known_places() {
  let dir = TempDir::new().unwrap();
  let outside = TempDir::new().unwrap();
  let paths = resolve_data_paths(dir.path(), None).unwrap();
  let url = |path: &Path| path_to_media_url(path);
  let inside = paths.library_dir.join("songs").join("bg.png");
  assert!(resolve_media_url(&paths, None, &url(&inside)).is_some());

  let photo = outside.path().join("photo.png");
  assert_eq!(resolve_media_url(&paths, None, &url(&photo)), None);
  let folder = outside.path().to_string_lossy().into_owned();
  assert!(resolve_media_url(&paths, Some(&folder), &url(&photo)).is_some());

  fs::write(&photo, "x").unwrap();
  import_media_files(&paths, &[photo.to_string_lossy().into_owned()], None, None).unwrap();
  assert!(resolve_media_url(&paths, None, &url(&photo)).is_some());
  let other = outside.path().join("other.png");
  assert_eq!(resolve_media_url(&paths, None, &url(&other)), None);
}

#[cfg(windows)]
#[test]
fn media_list_inside_dir() {
  assert!(is_path_inside_dir(
    Path::new(r"C:\Lib\Media\a.png"),
    Path::new(r"c:\lib\media")
  ));
  assert!(is_path_inside_dir(
    Path::new(r"C:\Lib\Media"),
    Path::new(r"C:\Lib\Media")
  ));
  assert!(!is_path_inside_dir(
    Path::new(r"C:\Lib\Media2\a.png"),
    Path::new(r"C:\Lib\Media")
  ));
  assert!(!is_path_inside_dir(
    Path::new(r"C:\Other\a.png"),
    Path::new(r"C:\Lib\Media")
  ));
  assert!(!is_path_inside_dir(
    Path::new(r"C:\Lib\Media\..\a.png"),
    Path::new(r"C:\Lib\Media")
  ));
}

#[test]
fn media_list_snapshot_flags() {
  let dir = TempDir::new().unwrap();
  let paths = resolve_data_paths(dir.path(), None).unwrap();
  fs::create_dir_all(&paths.media_dir).unwrap();
  let in_path: PathBuf = paths.media_dir.join("in.png");
  fs::write(&in_path, b"png").unwrap();
  let gone_path: PathBuf = dir.path().join("out").join("gone.png");

  let library = serde_json::json!({
    "schemaVersion": 1,
    "collections": ["Stills"],
    "items": [
      {
        "id": "m1",
        "name": "in.png",
        "filePath": in_path.to_string_lossy(),
        "kind": "image",
        "collections": [],
        "sizeBytes": 3,
        "codecStatus": "native",
        "addedAt": "2026-12-14T00:00:00.000Z"
      },
      {
        "id": "m2",
        "name": "gone.png",
        "filePath": gone_path.to_string_lossy(),
        "kind": "image",
        "collections": [],
        "sizeBytes": 3,
        "codecStatus": "native",
        "addedAt": "2026-12-14T00:00:00.000Z"
      }
    ]
  });
  fs::write(&paths.media_file, library.to_string()).unwrap();

  let snap = list_media(&paths, None).unwrap();
  let m1 = snap
    .items
    .iter()
    .find(|item| item.record.id == "m1")
    .unwrap();
  let m2 = snap
    .items
    .iter()
    .find(|item| item.record.id == "m2")
    .unwrap();
  assert!(!m1.is_outside_media_folder);
  assert!(!m1.missing_on_disk);
  assert!(m1.media_url.starts_with("media://local/"));
  assert!(m2.is_outside_media_folder);
  assert!(m2.missing_on_disk);

  assert_eq!(
    get_registered_media_file_paths(&paths),
    vec![
      std::path::absolute(&in_path).unwrap(),
      std::path::absolute(&gone_path).unwrap(),
    ]
  );

  let found = get_media_item_file_path(&paths, "m1").unwrap();
  assert_eq!(found, std::path::absolute(&in_path).unwrap());
  let missing = get_media_item_file_path(&paths, "zz").unwrap_err();
  assert_eq!(missing.code, AppErrorCode::NotFound);
  assert_eq!(missing.message, r#"Media item not found: "zz""#);
}

#[test]
fn media_list_corrupt_and_migrate() {
  let dir = TempDir::new().unwrap();
  let paths = resolve_data_paths(dir.path(), None).unwrap();

  fs::write(&paths.media_file, "{corrupt json").unwrap();
  let corrupt = list_media(&paths, None).unwrap_err();
  assert_eq!(corrupt.code, AppErrorCode::CorruptData);

  fs::write(&paths.media_file, r#"{"schemaVersion":0}"#).unwrap();
  let migrated = list_media(&paths, None).unwrap();
  assert_eq!(
    migrated.collections,
    vec!["Backgrounds", "Foregrounds", "Stills"]
  );
  assert!(migrated.items.is_empty());
  let rewritten: serde_json::Value =
    serde_json::from_str(&fs::read_to_string(&paths.media_file).unwrap()).unwrap();
  assert_eq!(rewritten["schemaVersion"], 1);

  fs::write(
    &paths.media_file,
    r#"{"schemaVersion":1,"collections":["A","A"," ",""],"items":[]}"#,
  )
  .unwrap();
  let deduped = list_media(&paths, None).unwrap();
  assert_eq!(deduped.collections, vec!["A"]);

  fs::write(
    &paths.media_file,
    r#"{"schemaVersion":1,"collections":[],"items":[]}"#,
  )
  .unwrap();
  let empty = list_media(&paths, None).unwrap();
  assert_eq!(
    empty.collections,
    vec!["Backgrounds", "Foregrounds", "Stills"]
  );

  fs::write(
    &paths.media_file,
    r#"{"schemaVersion":1,"collections":[" "],"items":[]}"#,
  )
  .unwrap();
  let blank = list_media(&paths, None).unwrap();
  assert!(blank.collections.is_empty());
}
