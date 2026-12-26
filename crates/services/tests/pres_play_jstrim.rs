//! Integration tests: `presenting_services::presentations` and `playlists` trim like JS
//! `String.prototype.trim` (U+FEFF stripped, U+0085 kept).
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;

use presenting_core::content::Presentation;
use presenting_core::library_types::{
  CreatePresentationInput, CreatePresentationSlideInput, SavePresentationInput,
};
use presenting_core::service::ServicePlaylist;
use presenting_infra::paths::{DataPaths, resolve_data_paths};
use presenting_services::playlists::{create_playlist, read_playlist, save_playlist};
use presenting_services::presentations::{
  assert_safe_presentation_slug, create_presentation, normalize_string_list, read_presentation,
  save_presentation,
};
use serde_json::{Value, json};
use tempfile::{TempDir, tempdir};

const B: &str = "\u{feff}";
const N: &str = "\u{85}";

fn pres_lib(extra: Value) -> (TempDir, DataPaths) {
  let dir = tempdir().unwrap();
  let paths = resolve_data_paths(dir.path(), None).unwrap();
  let mut base = json!({
    "schemaVersion": 1,
    "slug": "welcome",
    "title": "Welcome",
    "tags": [],
    "collections": [],
    "sections": [{"id": "sec-1", "label": "Main", "type": "other",
      "slides": [{"id": "p1", "lines": ["Hello"]}]}],
    "createdAt": "2026-12-20T00:00:00.000Z",
    "updatedAt": "2026-12-20T00:00:00.000Z"
  });
  if let (Some(obj), Some(over)) = (base.as_object_mut(), extra.as_object()) {
    for (k, v) in over {
      obj.insert(k.clone(), v.clone());
    }
  }
  let deck_dir = paths.presentations_dir.join("welcome");
  fs::create_dir_all(&deck_dir).unwrap();
  fs::write(
    deck_dir.join("presentation.json"),
    serde_json::to_string(&base).unwrap(),
  )
  .unwrap();
  (dir, paths)
}

fn strip(p: &Presentation) -> Value {
  let mut obj = json!({
    "slug": p.slug,
    "title": p.title,
    "tags": p.tags,
    "collections": p.collections,
  });
  if let Some(t) = &p.default_template {
    obj["defaultTemplate"] = json!(t);
  }
  obj["sections"] = serde_json::to_value(&p.sections).unwrap();
  obj
}

#[test]
fn jstrim_pres_slug_and_list() {
  let (_dir, paths) = pres_lib(json!({}));
  assert_eq!(
    assert_safe_presentation_slug(&format!("{B}welcome")).unwrap(),
    "welcome"
  );
  assert!(assert_safe_presentation_slug(&format!("{N}welcome")).is_err());
  assert_eq!(
    normalize_string_list(&[
      json!(format!("{B}Tag")),
      json!("tag"),
      json!(N),
      json!(B),
      json!("x"),
      json!(5)
    ]),
    vec!["Tag".to_string(), N.to_string(), "x".to_string()]
  );
  assert_eq!(
    read_presentation(&paths, &format!("{B}welcome"))
      .unwrap()
      .slug,
    "welcome"
  );
  assert!(read_presentation(&paths, &format!("{N}welcome")).is_err());
}

#[test]
fn jstrim_pres_read() {
  let extra = json!({
    "title": format!("{B}Hi{B}"),
    "defaultTemplate": format!("{B}lower{B}"),
    "tags": [format!("{B}Tag"), "tag", N, B, "x"],
    "collections": [format!("{N}c"), format!("{B}c")],
    "sections": [
      {"id": format!("{B}s1{B}"), "label": N, "type": format!("{B}verse{B}"),
        "slides": [{"id": format!("{B}p{B}"), "lines": ["x"]}]},
      {"id": B, "label": B, "type": B, "slides": [{"id": B, "lines": []}]}
    ]
  });
  let (_dir, paths) = pres_lib(extra);
  let got = strip(&read_presentation(&paths, "welcome").unwrap());
  assert_eq!(
    got,
    json!({
      "slug": "welcome",
      "title": "Hi",
      "tags": ["Tag", N, "x"],
      "collections": [format!("{N}c"), "c"],
      "defaultTemplate": "lower",
      "sections": [
        {"id": "s1", "label": N, "type": "verse",
          "slides": [{"id": "p", "lines": ["x"]}]},
        {"id": "sec-2", "label": "Slide 2", "type": "other",
          "slides": [{"id": "slide-2-1", "lines": []}]}
      ]
    })
  );

  let (_dir2, paths2) = pres_lib(json!({"title": N, "defaultTemplate": N}));
  let p = read_presentation(&paths2, "welcome").unwrap();
  assert_eq!(p.title, N);
  assert_eq!(p.default_template.as_deref(), Some(N));
}

#[test]
fn jstrim_pres_create_save() {
  let dir = tempdir().unwrap();
  let paths = resolve_data_paths(dir.path(), None).unwrap();

  let created = create_presentation(
    &paths,
    &CreatePresentationInput {
      title: N.to_string(),
      ..CreatePresentationInput::default()
    },
  )
  .unwrap();
  assert_eq!(created.title, N);
  assert_eq!(created.sections[0].slides[0].lines, vec![N.to_string()]);

  let err = create_presentation(
    &paths,
    &CreatePresentationInput {
      title: B.to_string(),
      ..CreatePresentationInput::default()
    },
  )
  .unwrap_err();
  assert_eq!(err.message, "Presentation title is required.");

  let dir2 = tempdir().unwrap();
  let paths2 = resolve_data_paths(dir2.path(), None).unwrap();
  let full = create_presentation(
    &paths2,
    &CreatePresentationInput {
      title: format!("{B}T{B}"),
      tags: Some(vec![format!("{B}a"), "A".to_string()]),
      collections: Some(vec![N.to_string()]),
      default_template: Some(format!("{B}d{B}")),
      slides: Some(vec![
        CreatePresentationSlideInput {
          section_label: Some(format!("{B}L{B}")),
          title: Some(format!("{B}ST{B}")),
          body: Some(format!("{B}\n{N}\n{B}a{B}\r\n  b  \n")),
        },
        CreatePresentationSlideInput {
          section_label: None,
          title: Some(N.to_string()),
          body: Some(B.to_string()),
        },
      ]),
    },
  )
  .unwrap();
  assert_eq!(
    strip(&full),
    json!({
      "slug": "t",
      "title": "T",
      "tags": ["a"],
      "collections": [N],
      "defaultTemplate": "d",
      "sections": [
        {"id": "sec-1", "label": "L", "type": "intro",
          "slides": [{"id": "slide-1", "lines": ["ST", N, "a", "b"]}]},
        {"id": "sec-2", "label": "Slide 2", "type": "other",
          "slides": [{"id": "slide-2", "lines": [N]}]}
      ]
    })
  );

  let (_dir3, paths3) = pres_lib(json!({}));
  let err = save_presentation(
    &paths3,
    &SavePresentationInput {
      slug: "welcome".to_string(),
      title: B.to_string(),
      ..SavePresentationInput::default()
    },
  )
  .unwrap_err();
  assert_eq!(err.message, "Presentation title is required.");

  let sections = serde_json::from_value(json!([
    {"id": format!("{B}x"), "label": format!("{B}y"), "type": format!("{B}z"),
      "slides": [{"id": format!("{B}s"), "lines": ["l"]}]}
  ]))
  .unwrap();
  let saved = save_presentation(
    &paths3,
    &SavePresentationInput {
      slug: format!("{B}welcome"),
      title: format!("{B}New{B}"),
      tags: vec![format!("{B}a")],
      collections: vec![],
      default_template: Some(format!("{B}d")),
      sections,
    },
  )
  .unwrap();
  assert_eq!(
    strip(&saved),
    json!({
      "slug": "welcome",
      "title": "New",
      "tags": ["a"],
      "collections": [],
      "defaultTemplate": "d",
      "sections": [
        {"id": "x", "label": "y", "type": "z",
          "slides": [{"id": "s", "lines": ["l"]}]}
      ]
    })
  );
}

#[test]
fn jstrim_pres_playlists() {
  let cases: [(String, String, &str); 5] = [
    ("Sun".to_string(), "Sun".to_string(), "sun"),
    (
      B.to_string(),
      "Sunday Service".to_string(),
      "sunday-service",
    ),
    (N.to_string(), N.to_string(), "service"),
    (format!("{B}Sun{B}"), "Sun".to_string(), "sun"),
    (
      String::new(),
      "Sunday Service".to_string(),
      "sunday-service",
    ),
  ];
  for (raw, name, id_head) in cases {
    let dir = tempdir().unwrap();
    let paths = resolve_data_paths(dir.path(), None).unwrap();
    let pl = create_playlist(&paths, &raw, &[]).unwrap();
    assert_eq!(pl.name, name, "name for {raw:?}");
    let head = pl.id.rsplit_once('-').map_or(pl.id.as_str(), |(h, _)| h);
    assert_eq!(head, id_head, "id for {raw:?}");
  }

  let raws: [(String, String); 3] = [
    (B.to_string(), "Untitled Service".to_string()),
    (N.to_string(), N.to_string()),
    (format!("{B}X{B}"), "X".to_string()),
  ];
  for (raw, expected) in raws {
    let dir = tempdir().unwrap();
    let paths = resolve_data_paths(dir.path(), None).unwrap();
    fs::create_dir_all(&paths.playlists_dir).unwrap();
    let created = create_playlist(&paths, "Seed", &[]).unwrap();
    let playlist: ServicePlaylist = ServicePlaylist {
      name: raw.clone(),
      ..created
    };
    let saved = save_playlist(&paths, &playlist).unwrap();
    assert_eq!(saved.name, expected, "save for {raw:?}");

    fs::write(
      paths.playlists_dir.join("abc.json"),
      serde_json::to_string(&json!({
        "schemaVersion": 1,
        "id": "abc",
        "name": raw,
        "createdAt": "2026-12-20T00:00:00.000Z",
        "updatedAt": "2026-12-20T00:00:00.000Z",
        "items": []
      }))
      .unwrap(),
    )
    .unwrap();
    assert_eq!(
      read_playlist(&paths, "abc").unwrap().name,
      expected,
      "read for {raw:?}"
    );
  }
}
