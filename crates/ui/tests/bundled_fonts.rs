//! tests/bundled_fonts.rs -- every bundled font file resolves under its plain family name.
//! Layer: ui tests  Role: guard for resources/fonts/*
//! Invariant: Slint looks fonts up by family + weight. A 500/600 file whose family name is
//! "Inter Medium" / "Inter SemiBold" is never found for family "Inter", so weight 500 falls back
//! to the 400 face and 600 to the 700 face (found 2026-12-17 by comparing text ink with React).

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::{Path, PathBuf};

use ttf_parser::{Face, name_id};

/// Family a font matcher sees: the typographic family (name ID 16) if present, else name ID 1.
fn matched_family(face: &Face) -> Option<String> {
  let names = face.names();
  let by_id = |id: u16| {
    names
      .into_iter()
      .filter(|n| n.name_id == id && n.is_unicode())
      .find_map(|n| n.to_string())
  };
  by_id(name_id::TYPOGRAPHIC_FAMILY).or_else(|| by_id(name_id::FAMILY))
}

fn font_files() -> Vec<PathBuf> {
  let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../resources/fonts");
  let mut files: Vec<PathBuf> = std::fs::read_dir(&root)
    .expect("resources/fonts exists")
    .flat_map(|dir| std::fs::read_dir(dir.unwrap().path()).unwrap())
    .map(|f| f.unwrap().path())
    .filter(|p| p.extension().is_some_and(|e| e == "ttf"))
    .collect();
  files.sort();
  files
}

#[test]
fn every_weight_of_a_family_shares_one_family_name() {
  let files = font_files();
  assert!(
    files.len() >= 20,
    "expected the bundled font set, found {}",
    files.len()
  );
  let mut wrong = Vec::new();
  for file in &files {
    let data = std::fs::read(file).unwrap();
    let face = Face::parse(&data, 0).unwrap();
    // The weight-400 file of the same folder carries the plain family name.
    let folder = file.parent().unwrap();
    let regular = std::fs::read_dir(folder)
      .unwrap()
      .map(|f| f.unwrap().path())
      .find(|p| p.to_string_lossy().contains("-400-normal"))
      .unwrap();
    let regular_data = std::fs::read(&regular).unwrap();
    let expected = matched_family(&Face::parse(&regular_data, 0).unwrap());
    let got = matched_family(&face);
    if got != expected {
      wrong.push(format!(
        "{}: {got:?} (want {expected:?})",
        file.file_name().unwrap().to_string_lossy()
      ));
    }
  }
  assert!(
    wrong.is_empty(),
    "fonts with a split family name:\n{}",
    wrong.join("\n")
  );
}
