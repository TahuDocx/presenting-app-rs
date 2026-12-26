#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;
use std::path::{Path, PathBuf};

use presenting_infra::paths::{DataPaths, resolve_data_paths};
use presenting_services::bible::{
  get_bible_books, list_bible_translations, lookup_bible_reference,
};
use presenting_services::media::{
  create_media_collection, import_media_files, list_media, resolve_effective_media_folder,
  resolve_unique_destination_path, set_media_item_collections,
};
use tempfile::{TempDir, tempdir};

const B: &str = "\u{feff}";
const N: &str = "\u{85}";

/// Fresh media library; `collections` is a JSON array text, `with_item` adds `media-1` at `<dir>/x.png`.
fn media_lib(collections: &str, with_item: bool) -> (TempDir, DataPaths, String) {
  let dir = tempdir().unwrap();
  let paths = resolve_data_paths(dir.path(), None).unwrap();
  fs::create_dir_all(paths.media_file.parent().unwrap()).unwrap();
  let file = dir.path().join("x.png").to_string_lossy().into_owned();
  let items = if with_item {
    serde_json::json!([{
      "id": "media-1",
      "name": "media-1",
      "filePath": file,
      "kind": "image",
      "collections": [],
      "sizeBytes": 1,
      "codecStatus": "native",
      "addedAt": "2026-12-20T00:00:00.000Z"
    }])
  } else {
    serde_json::json!([])
  };
  let text = format!("{{\"schemaVersion\":1,\"collections\":{collections},\"items\":{items}}}");
  fs::write(&paths.media_file, text).unwrap();
  (dir, paths, file)
}

fn json_list(values: &[&str]) -> String {
  serde_json::to_string(values).unwrap()
}

fn strings(values: &[&str]) -> Vec<String> {
  values.iter().map(|value| (*value).to_string()).collect()
}

#[test]
fn trimm_media_folder_and_collections() {
  let (_dir, paths, _file) = media_lib("[]", false);
  let default_dir = resolve_effective_media_folder(&paths, None);
  assert_eq!(resolve_effective_media_folder(&paths, Some(B)), default_dir);
  assert_eq!(
    resolve_effective_media_folder(&paths, Some("  ")),
    default_dir
  );
  let with_nel = resolve_effective_media_folder(&paths, Some(N));
  assert_ne!(with_nel, default_dir);
  assert!(with_nel.to_string_lossy().ends_with(N));
  let wrapped = format!("{B}x{B}");
  let wrapped_dir = resolve_effective_media_folder(&paths, Some(&wrapped));
  assert!(wrapped_dir.to_string_lossy().ends_with('x'));

  let (_d1, paths, _f) = media_lib(
    &json_list(&["Stills", B, N, "a", &format!("{B}a"), "a"]),
    false,
  );
  let snapshot = list_media(&paths, None).unwrap();
  assert_eq!(
    snapshot.collections,
    strings(&["Stills", N, "a", &format!("{B}a")])
  );

  let (_d2, paths, _f) = media_lib(&json_list(&[B, " "]), false);
  assert!(list_media(&paths, None).unwrap().collections.is_empty());

  let (_d3, paths, _f) = media_lib(&json_list(&["Stills"]), false);
  for bad in [
    B.to_string(),
    format!("All Media{B}"),
    "Outside".to_string(),
  ] {
    let err = create_media_collection(&paths, &bad, None).unwrap_err();
    assert_eq!(err.message, "Media collection name is invalid or reserved.");
  }
  let (_d4, paths, _f) = media_lib(&json_list(&["Stills"]), false);
  let made = create_media_collection(&paths, N, None).unwrap();
  assert_eq!(made.collections, strings(&["Stills", N]));
  let (_d5, paths, _f) = media_lib(&json_list(&["Stills"]), false);
  let made = create_media_collection(&paths, &format!("{B}New{B}"), None).unwrap();
  assert_eq!(made.collections, strings(&["Stills", "New"]));
}

#[test]
fn trimm_media_items_and_paths() {
  let stills = json_list(&["Stills"]);
  let (_d1, paths, _f) = media_lib(&stills, true);
  let input = strings(&[&format!("{B}Praise{B}"), B, N, "Praise", "All Media"]);
  let snapshot = set_media_item_collections(&paths, "media-1", &input, None).unwrap();
  assert_eq!(snapshot.collections, strings(&["Stills", "Praise", N]));
  assert_eq!(
    snapshot.items[0].record.collections,
    strings(&["Praise", N])
  );

  let (_d2, paths, _f) = media_lib(&stills, true);
  let snapshot = set_media_item_collections(&paths, "media-1", &strings(&[B]), None).unwrap();
  assert_eq!(snapshot.collections, strings(&["Stills"]));
  assert!(snapshot.items[0].record.collections.is_empty());

  type ImportCase = (
    Option<String>,
    Vec<String>,
    Vec<&'static str>,
    Vec<&'static str>,
  );
  let cases: Vec<ImportCase> = vec![
    (
      Some(format!("{B}Praise{B}")),
      vec![format!("{B}%F{B}")],
      vec!["Stills", "Praise"],
      vec!["Praise"],
    ),
    (
      Some(B.to_string()),
      vec!["%F".to_string()],
      vec!["Stills"],
      vec![],
    ),
    (
      None,
      vec![B.to_string(), " ".to_string()],
      vec!["Stills"],
      vec![],
    ),
    (
      Some(N.to_string()),
      vec!["%F".to_string()],
      vec!["Stills", N],
      vec![N],
    ),
  ];
  for (collection, files, want_collections, want_item) in cases {
    let (_dir, paths, file) = media_lib(&stills, true);
    let files: Vec<String> = files.iter().map(|f| f.replace("%F", &file)).collect();
    let result = import_media_files(&paths, &files, None, collection.as_deref()).unwrap();
    assert_eq!(result.snapshot.collections, strings(&want_collections));
    assert_eq!(
      result.snapshot.items[0].record.collections,
      strings(&want_item)
    );
  }

  let dir = tempdir().unwrap();
  let name = |path: PathBuf| path.file_name().unwrap().to_string_lossy().into_owned();
  assert_eq!(
    name(resolve_unique_destination_path(dir.path(), B, ".png").unwrap()),
    "media.png"
  );
  assert_eq!(
    name(resolve_unique_destination_path(dir.path(), N, ".png").unwrap()),
    format!("{N}.png")
  );
  let wrapped = format!("{B}x{B}");
  assert_eq!(
    name(resolve_unique_destination_path(dir.path(), &wrapped, ".png").unwrap()),
    "x.png"
  );
}

/// Fresh library with the KJV database, `meta` keys replaced and optional book-1 aliases.
fn bible_lib(meta: &[(&str, Option<&str>)], aliases: Option<&str>) -> (TempDir, DataPaths) {
  let dir = tempdir().unwrap();
  let paths = resolve_data_paths(dir.path(), None).unwrap();
  fs::create_dir_all(&paths.bibles_dir).unwrap();
  let source = Path::new(env!("CARGO_MANIFEST_DIR"))
    .join("../../../presenting-app/resources/bibles/kjv.sqlite");
  let target = paths.bibles_dir.join("kjv.sqlite");
  fs::copy(source, &target).unwrap();
  let conn = rusqlite::Connection::open(&target).unwrap();
  for (key, value) in meta {
    conn
      .execute("DELETE FROM meta WHERE key = ?1", [key])
      .unwrap();
    if let Some(value) = value {
      conn
        .execute("INSERT INTO meta(key, value) VALUES (?1, ?2)", [key, value])
        .unwrap();
    }
  }
  if let Some(aliases) = aliases {
    conn
      .execute("UPDATE books SET aliases = ?1 WHERE id = 1", [aliases])
      .unwrap();
  }
  drop(conn);
  (dir, paths)
}

fn first_translation(paths: &DataPaths) -> (String, String, String, String) {
  let list = list_bible_translations(paths).unwrap();
  let t = &list[0];
  (
    t.id.clone(),
    t.abbreviation.clone(),
    t.name.clone(),
    t.language.clone(),
  )
}

#[test]
fn trimm_bible_ids_and_meta() {
  let (_d, paths) = bible_lib(&[], None);
  assert_eq!(
    get_bible_books(&paths, &format!("{B}KJV{B}"))
      .unwrap()
      .len(),
    66
  );
  for bad in [format!("{N}kjv"), format!("kjv{N}"), B.to_string()] {
    assert!(get_bible_books(&paths, &bad).is_err());
  }

  let abbr = format!("{B}KJX{B}");
  let (_d, paths) = bible_lib(
    &[
      ("abbreviation", Some(&abbr)),
      ("name", Some(N)),
      ("language", Some(B)),
    ],
    None,
  );
  assert_eq!(
    first_translation(&paths),
    (
      "kjv".to_string(),
      "KJX".to_string(),
      N.to_string(),
      "en".to_string()
    )
  );

  let (_d, paths) = bible_lib(
    &[
      ("abbreviation", Some(B)),
      ("name", Some(B)),
      ("language", Some(B)),
    ],
    None,
  );
  assert_eq!(
    first_translation(&paths),
    (
      "kjv".to_string(),
      "KJV".to_string(),
      "KJV".to_string(),
      "en".to_string()
    )
  );

  let a = format!("{N}A");
  let n = format!("N{N}");
  let l = format!("fr{B}");
  let (_d, paths) = bible_lib(
    &[
      ("abbreviation", Some(&a)),
      ("name", Some(&n)),
      ("language", Some(&l)),
    ],
    None,
  );
  assert_eq!(
    first_translation(&paths),
    ("kjv".to_string(), a.clone(), n.clone(), "fr".to_string())
  );

  let aliases = format!("{B}gen{B},{N},{B},x ");
  let (_d, paths) = bible_lib(&[], Some(&aliases));
  assert_eq!(
    get_bible_books(&paths, "kjv").unwrap()[0].aliases,
    strings(&["gen", N, "x"])
  );
  let (_d, paths) = bible_lib(&[], Some(B));
  assert!(
    get_bible_books(&paths, "kjv").unwrap()[0]
      .aliases
      .is_empty()
  );

  let lookup = |meta: &[(&str, Option<&str>)]| {
    let (_d, paths) = bible_lib(meta, None);
    lookup_bible_reference(&paths, "kjv", "John 3:16")
      .unwrap()
      .translation_abbreviation
  };
  assert_eq!(lookup(&[("abbreviation", Some(&abbr))]), "KJX");
  assert_eq!(lookup(&[("abbreviation", Some(B))]), "KJV");
  assert_eq!(lookup(&[("abbreviation", Some(N))]), N);
  assert_eq!(lookup(&[("abbreviation", None)]), "KJV");
}
