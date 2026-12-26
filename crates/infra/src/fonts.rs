//! System font discovery and cached font catalog.
//! Layer: infra  Rank: 1 (depends only on core)
//! Invariant: Missing font directories and failed OS font queries are skipped without panicking.

use std::fs;
use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};

use presenting_core::fonts::{
  BUNDLED_FONT_FAMILIES, FontCatalog, clean_font_family_name, merge_font_families,
};
use presenting_core::js_text::js_trim;

const FONT_EXTENSIONS: [&str; 5] = ["ttf", "otf", "ttc", "woff", "woff2"];

static FONT_CATALOG_CACHE: Mutex<Option<FontCatalog>> = Mutex::new(None);

fn has_font_extension(ext: &str) -> bool {
  FONT_EXTENSIONS
    .iter()
    .any(|allowed| ext.eq_ignore_ascii_case(allowed))
}

/// Family names from `fc-list : family` stdout: comma separated per line, trimmed, blanks dropped.
#[must_use]
pub fn parse_fc_list_output(stdout: &str) -> Vec<String> {
  stdout
    .lines()
    .flat_map(|line| line.split(','))
    .map(js_trim)
    .filter(|name| !name.is_empty())
    .map(str::to_string)
    .collect()
}

fn normalize_font_stem(raw_stem: &str) -> String {
  let mut out = String::with_capacity(raw_stem.len());
  let mut prev_sep = false;
  for ch in raw_stem.chars() {
    if ch == '-' || ch == '_' {
      if !prev_sep {
        out.push(' ');
        prev_sep = true;
      }
    } else {
      out.push(ch);
      prev_sep = false;
    }
  }
  out
}

#[cfg(windows)]
fn discover_system_fonts() -> Vec<String> {
  use presenting_core::fonts::parse_windows_font_registry_output;
  use std::os::windows::process::CommandExt;
  use std::process::Command;

  const CREATE_NO_WINDOW: u32 = 0x0800_0000;
  let keys = [
    r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Fonts",
    r"HKCU\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Fonts",
  ];
  let mut collected = Vec::new();
  for key in keys {
    let Ok(output) = Command::new("reg")
      .args(["query", key])
      .creation_flags(CREATE_NO_WINDOW)
      .output()
    else {
      continue;
    };
    if !output.status.success() {
      continue;
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    collected.extend(parse_windows_font_registry_output(&stdout));
  }
  collected
}

#[cfg(target_os = "macos")]
fn discover_system_fonts() -> Vec<String> {
  let mut dirs = vec![
    PathBuf::from("/System/Library/Fonts"),
    PathBuf::from("/Library/Fonts"),
  ];
  if let Some(home) = std::env::var_os("HOME") {
    dirs.push(PathBuf::from(home).join("Library").join("Fonts"));
  }
  discover_dir_fonts(&dirs)
}

#[cfg(all(not(windows), not(target_os = "macos")))]
fn discover_system_fonts() -> Vec<String> {
  use std::process::Command;

  if let Ok(output) = Command::new("fc-list").args([":", "family"]).output()
    && output.status.success()
  {
    let stdout = String::from_utf8_lossy(&output.stdout);
    return parse_fc_list_output(&stdout);
  }

  let mut dirs = vec![
    PathBuf::from("/usr/share/fonts"),
    PathBuf::from("/usr/local/share/fonts"),
  ];
  if let Some(home) = std::env::var_os("HOME") {
    dirs.push(
      PathBuf::from(home)
        .join(".local")
        .join("share")
        .join("fonts"),
    );
  }
  discover_dir_fonts(&dirs)
}

/// Families from font file names in `dirs` (React `discoverPosixDirFonts`); missing dirs skipped.
#[must_use]
pub fn discover_dir_fonts(dirs: &[PathBuf]) -> Vec<String> {
  let mut collected = Vec::new();
  for dir in dirs {
    let Ok(entries) = fs::read_dir(dir) else {
      continue;
    };
    for entry in entries.flatten() {
      let is_file = entry.file_type().is_ok_and(|ft| ft.is_file());
      if !is_file {
        continue;
      }
      let file_name = entry.file_name();
      let name = file_name.to_string_lossy();
      let Some((raw_stem, ext)) = name.rsplit_once('.') else {
        continue;
      };
      if !has_font_extension(ext) {
        continue;
      }
      let stem = normalize_font_stem(raw_stem);
      let cleaned = clean_font_family_name(&stem);
      if !cleaned.is_empty() {
        collected.push(cleaned);
      }
    }
  }
  collected
}

/// Bundled + OS fonts; cached in a `static Mutex<Option<FontCatalog>>` unless `force_refresh`.
#[must_use]
pub fn list_font_catalog(force_refresh: bool) -> FontCatalog {
  if !force_refresh {
    let guard = FONT_CATALOG_CACHE
      .lock()
      .unwrap_or_else(PoisonError::into_inner);
    if let Some(cached) = guard.as_ref() {
      return cached.clone();
    }
  }

  let system = discover_system_fonts();
  let catalog = merge_font_families(&BUNDLED_FONT_FAMILIES, &system);
  let mut guard = FONT_CATALOG_CACHE
    .lock()
    .unwrap_or_else(PoisonError::into_inner);
  *guard = Some(catalog.clone());
  catalog
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
  use super::*;
  use presenting_core::fonts::BUNDLED_FONT_FAMILIES;
  use std::fs;

  #[test]
  fn font_io_dir_scan() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("JetBrainsMono-Bold.ttf"), b"").unwrap();
    fs::write(dir.path().join("Open_Sans-Regular.otf"), b"").unwrap();
    fs::write(dir.path().join("readme.txt"), b"").unwrap();
    fs::write(dir.path().join("x.WOFF2"), b"").unwrap();
    fs::create_dir(dir.path().join("sub.ttf")).unwrap();

    let missing = dir.path().join("does-not-exist");
    let mut found = discover_dir_fonts(&[dir.path().to_path_buf(), missing]);
    found.sort();
    assert_eq!(found, vec!["JetBrainsMono", "Open Sans", "x"]);
  }

  #[test]
  fn font_io_catalog_has_bundled_first() {
    let expected_bundled: Vec<String> = BUNDLED_FONT_FAMILIES
      .iter()
      .map(|name| (*name).to_string())
      .collect();
    let fresh = list_font_catalog(true);
    assert_eq!(fresh.bundled, expected_bundled);
    let cached = list_font_catalog(false);
    assert_eq!(cached, fresh);
  }

  #[test]
  fn fclist_parse_output() {
    assert_eq!(
      parse_fc_list_output(
        "DejaVu Sans,DejaVu Sans Light\r\n\u{feff}Lato\u{feff}\n\n , \n\u{85}Ubuntu\n"
      ),
      vec!["DejaVu Sans", "DejaVu Sans Light", "Lato", "\u{85}Ubuntu"]
    );
    assert!(parse_fc_list_output("").is_empty());
  }

  #[test]
  #[cfg(windows)]
  fn font_io_windows_finds_arial() {
    let catalog = list_font_catalog(true);
    assert!(catalog.system.iter().any(|name| name == "Arial"));
  }
}
