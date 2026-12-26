//! Font catalog type, Windows registry output parser, and bundled+system merge.
//! Layer: core  Rank: 0 (depends only on std, regex, serde)
//! Invariant: Pure functions; no filesystem, subprocess, or cache side effects.

use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::sync::LazyLock;

use crate::js_text::js_trim;

static WEIGHT_STYLE_SUFFIX_RE: LazyLock<Option<Regex>> = LazyLock::new(|| {
  Regex::new(
    r"(?i)(?:[\s\x{feff}&&[^\x{85}]]+(?:Regular|Bold|Italic|Oblique|Light|Semilight|SemiLight|Medium|Semibold|SemiBold|Demibold|DemiBold|ExtraBold|UltraBold|ExtraLight|UltraLight|Thin|Black|Heavy|Condensed|Expanded|Narrow|Book|Roman|Display|Text))+$",
  )
  .ok()
});

static FORMAT_PARENS_RE: LazyLock<Option<Regex>> = LazyLock::new(|| {
  Regex::new(
    r"(?i)[\s\x{feff}&&[^\x{85}]]*\((?:TrueType|OpenType|All res|VGA res|8514 res|Plotter)\)[\s\x{feff}&&[^\x{85}]]*$",
  )
  .ok()
});

static REGISTRY_LINE_RE: LazyLock<Option<Regex>> = LazyLock::new(|| {
  Regex::new(
    r"(?i)^[\s\x{feff}&&[^\x{85}]]+(.+?)[\s\x{feff}&&[^\x{85}]]+REG_SZ[\s\x{feff}&&[^\x{85}]]+",
  )
  .ok()
});

/// Offline presentation font families bundled in `resources/fonts/`.
pub const BUNDLED_FONT_FAMILIES: [&str; 7] = [
  "Inter",
  "Noto Sans",
  "Lora",
  "Playfair Display",
  "Montserrat",
  "Bebas Neue",
  "JetBrains Mono",
];

/// Available font families grouped into bundled offline fonts and OS system fonts.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FontCatalog {
  /// Bundled offline font families, preserved in caller order.
  pub bundled: Vec<String>,
  /// Discovered OS system font families, trimmed, deduplicated, and sorted.
  pub system: Vec<String>,
}

/// Normalize a raw Windows font registry value name into a clean font family name.
#[must_use]
pub fn clean_font_family_name(raw_name: &str) -> String {
  let without_format = FORMAT_PARENS_RE
    .as_ref()
    .map_or(raw_name.to_string(), |re| {
      re.replace(raw_name, "").into_owned()
    });
  let base_name = js_trim(&without_format)
    .split('&')
    .next()
    .map(js_trim)
    .unwrap_or_default();
  if base_name.is_empty() {
    return String::new();
  }
  let stripped = WEIGHT_STYLE_SUFFIX_RE
    .as_ref()
    .map_or(base_name.to_string(), |re| {
      re.replace(base_name, "").into_owned()
    });
  let stripped_trimmed = js_trim(&stripped);
  if stripped_trimmed.is_empty() {
    base_name.to_string()
  } else {
    stripped_trimmed.to_string()
  }
}

/// Parse `reg query ...\Fonts` stdout into sorted unique Windows font family names.
#[must_use]
pub fn parse_windows_font_registry_output(stdout: &str) -> Vec<String> {
  let Some(line_re) = REGISTRY_LINE_RE.as_ref() else {
    return Vec::new();
  };
  let mut seen = HashSet::new();
  let mut families = Vec::new();

  let normalized = stdout.replace("\r\n", "\n").replace('\r', "\n");
  for raw_line in normalized.split('\n') {
    let Some(caps) = line_re.captures(raw_line) else {
      continue;
    };
    let Some(raw_name) = caps.get(1) else {
      continue;
    };
    let family = clean_font_family_name(raw_name.as_str());
    if family.is_empty() {
      continue;
    }
    let key = family.to_lowercase();
    if seen.insert(key) {
      families.push(family);
    }
  }

  families.sort_by_key(|s| s.to_lowercase());
  families
}

/// Merge bundled offline fonts (pinned first) with discovered OS fonts, deduplicating case-insensitively.
#[must_use]
pub fn merge_font_families(bundled: &[&str], system_raw: &[String]) -> FontCatalog {
  let bundled_list: Vec<String> = bundled.iter().map(|name| (*name).to_string()).collect();
  let mut seen: HashSet<String> = bundled_list
    .iter()
    .map(|name| js_trim(name).to_lowercase())
    .collect();
  let mut system = Vec::new();

  for raw_name in system_raw {
    let trimmed = js_trim(raw_name);
    if trimmed.is_empty() {
      continue;
    }
    let key = trimmed.to_lowercase();
    if seen.insert(key) {
      system.push(trimmed.to_string());
    }
  }

  system.sort_by_key(|s| s.to_lowercase());
  FontCatalog {
    bundled: bundled_list,
    system,
  }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
  use super::*;

  #[test]
  fn font_parse_react_sample() {
    let sample_stdout = [
      "HKEY_LOCAL_MACHINE\\SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\\Fonts",
      "    Arial (TrueType)    REG_SZ    arial.ttf",
      "    Arial Bold (TrueType)    REG_SZ    arialbd.ttf",
      "    Arial Bold Italic (TrueType)    REG_SZ    arialbi.ttf",
      "    Segoe UI Semibold (TrueType)    REG_SZ    seguisb.ttf",
      "    Georgia Italic (TrueType)    REG_SZ    georgiai.ttf",
      "    Cascadia Mono Regular (OpenType)    REG_SZ    CascadiaMono.otf",
    ]
    .join("\r\n");

    assert_eq!(
      parse_windows_font_registry_output(&sample_stdout),
      vec!["Arial", "Cascadia Mono", "Georgia", "Segoe UI"]
    );
  }

  #[test]
  fn font_parse_extra_lines() {
    let stdout = [
      "    Cambria & Cambria Math (TrueType)    REG_SZ    cambria.ttc",
      "    Bold (TrueType)    REG_SZ    x.ttf",
      "    Segoe UI Black Italic (TrueType)    REG_SZ    seguibli.ttf",
      "    Courier 10,12,15    REG_SZ    COURE.FON",
      "    Modern (Plotter)    REG_SZ    MODERN.FON",
      "    arial (TrueType)    REG_SZ    arial2.ttf",
      "    Noto Sans Display Condensed Light (TrueType)    REG_SZ    n.ttf",
      "    Zebra-Text (OpenType)    REG_SZ    z.otf",
      "    zeta    REG_SZ    z2.ttf",
      "nope REG_SZ x",
    ]
    .join("\n");

    assert_eq!(
      parse_windows_font_registry_output(&stdout),
      vec![
        "arial",
        "Bold",
        "Cambria",
        "Courier 10,12,15",
        "Modern",
        "Noto Sans",
        "Segoe UI",
        "Zebra-Text",
        "zeta",
      ]
    );
  }

  #[test]
  fn font_merge_react_sample() {
    let system_raw: Vec<String> = [
      "inter", "Segoe UI", "Georgia", "segoe ui", "  ", "Arial", "Lora",
    ]
    .into_iter()
    .map(String::from)
    .collect();

    let catalog = merge_font_families(&BUNDLED_FONT_FAMILIES, &system_raw);

    assert_eq!(
      catalog.bundled,
      BUNDLED_FONT_FAMILIES
        .iter()
        .map(|s| (*s).to_string())
        .collect::<Vec<_>>()
    );
    assert_eq!(catalog.system, vec!["Arial", "Georgia", "Segoe UI"]);
  }

  #[test]
  fn font_merge_keeps_bundled_raw() {
    let bundled = ["Inter", " Lora "];
    let system_raw: Vec<String> = ["b", "A", "lora", "inter ", "10x", "2x"]
      .into_iter()
      .map(String::from)
      .collect();

    let catalog = merge_font_families(&bundled, &system_raw);

    assert_eq!(catalog.bundled, vec!["Inter", " Lora "]);
    assert_eq!(catalog.system, vec!["10x", "2x", "A", "b"]);
  }

  #[test]
  fn jswsb_fonts_registry() {
    let cases: [(&str, Vec<&str>); 6] = [
      ("    Foo\u{85}Bold (TrueType)", vec!["Foo\u{85}Bold"]),
      ("    Foo\u{feff}Bold (TrueType)", vec!["Foo"]),
      ("    Foo\u{feff}(TrueType)", vec!["Foo"]),
      ("    Foo\u{85}(TrueType)", vec!["Foo\u{85}"]),
      ("\u{85}Foo", vec![]),
      ("\u{feff}Foo", vec!["Foo"]),
    ];
    for (name, expected) in cases {
      let out = parse_windows_font_registry_output(&format!("{name}    REG_SZ    a.ttf"));
      assert_eq!(out, expected, "{name:?}");
    }
  }
}
