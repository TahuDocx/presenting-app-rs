//! presenting_core::group_colors -- Section-type registry and colour lookup.
//! Layer: core  Rank: 0  (pure; zero fs, db, or ui deps)
//! Invariant: same lookup and fallbacks as presenting-app `render/group-colors.ts`.

use serde::{Deserialize, Serialize};

/// One section type of `sectiontypes.json` (same camelCase keys as presenting-app).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SectionTypeDef {
  /// Stable id, e.g. `verse`.
  pub id: String,
  /// Display label, e.g. `Verse`.
  pub label: String,
  /// Design token name, e.g. `--section-verse`.
  pub color_token: String,
  /// User colour such as `#ff0000`; blank or `None` means "use the token".
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub custom_color: Option<String>,
}

/// Colour of a section type.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SectionColor {
  /// The user's colour, trimmed (React returns it as is).
  Custom(String),
  /// The token name (React returns `var(<token>)`).
  Token(String),
}

/// The 8 built-in types in React's order: verse, chorus, bridge, pre-chorus, tag, intro, outro, other.
#[must_use]
pub fn default_section_types() -> Vec<SectionTypeDef> {
  const TYPES: &[(&str, &str)] = &[
    ("verse", "Verse"),
    ("chorus", "Chorus"),
    ("bridge", "Bridge"),
    ("pre-chorus", "Pre-Chorus"),
    ("tag", "Tag"),
    ("intro", "Intro"),
    ("outro", "Outro"),
    ("other", "Other"),
  ];

  TYPES
    .iter()
    .map(|(id, label)| SectionTypeDef {
      id: id.to_string(),
      label: label.to_string(),
      color_token: format!("--section-{id}"),
      custom_color: None,
    })
    .collect()
}

/// Type whose id or label equals `type_id` (trimmed, any case); else the registry's `other`;
/// else the built-in `other`. An empty `registry` means the built-in list.
#[must_use]
pub fn resolve_section_type(type_id: &str, registry: &[SectionTypeDef]) -> SectionTypeDef {
  let defaults = default_section_types();
  let source: &[SectionTypeDef] = if registry.is_empty() {
    &defaults
  } else {
    registry
  };
  let needle = type_id.trim().to_lowercase();
  let named = |item: &&SectionTypeDef, name: &str| {
    item.id.to_lowercase() == name || item.label.to_lowercase() == name
  };
  source
    .iter()
    .find(|item| named(item, &needle))
    .or_else(|| source.iter().find(|item| named(item, "other")))
    .cloned()
    .unwrap_or_else(|| SectionTypeDef {
      id: "other".to_string(),
      label: "Other".to_string(),
      color_token: "--section-other".to_string(),
      custom_color: None,
    })
}

/// Colour of the type `resolve_section_type` finds: `Custom` when its trimmed `custom_color` is
/// not empty, else `Token(color_token)`.
#[must_use]
pub fn section_color(type_id: &str, registry: &[SectionTypeDef]) -> SectionColor {
  let found = resolve_section_type(type_id, registry);
  match found.custom_color.as_deref().map(str::trim) {
    Some(custom) if !custom.is_empty() => SectionColor::Custom(custom.to_string()),
    _ => SectionColor::Token(found.color_token),
  }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
  use super::*;

  #[test]
  fn default_types_in_react_order() {
    let types = default_section_types();
    let ids = types.iter().map(|t| t.id.clone()).collect::<Vec<_>>();
    assert_eq!(
      ids,
      vec![
        "verse",
        "chorus",
        "bridge",
        "pre-chorus",
        "tag",
        "intro",
        "outro",
        "other"
      ]
    );
    let labels = types.iter().map(|t| t.label.clone()).collect::<Vec<_>>();
    assert_eq!(
      labels,
      vec![
        "Verse",
        "Chorus",
        "Bridge",
        "Pre-Chorus",
        "Tag",
        "Intro",
        "Outro",
        "Other"
      ]
    );
    for t in &types {
      assert_eq!(t.color_token, format!("--section-{}", t.id));
      assert!(t.custom_color.is_none());
    }
  }

  #[test]
  fn json_keys_are_camel_case() {
    let json = r#"{"id":"tag","label":"Tag","colorToken":"--section-tag"}"#;
    let obj: SectionTypeDef = serde_json::from_str(json).unwrap();
    assert!(obj.custom_color.is_none());
    let back = serde_json::to_string(&obj).expect("serialize failed");
    assert_eq!(back, json);

    let json_with_custom =
      r##"{"id":"tag","label":"Tag","colorToken":"--section-tag","customColor":"#fff"}"##;
    let obj2: SectionTypeDef = serde_json::from_str(json_with_custom).unwrap();
    assert_eq!(obj2.custom_color, Some("#fff".to_string()));
    let back2 = serde_json::to_string(&obj2).expect("serialize failed");
    assert_eq!(back2, json_with_custom);
  }

  fn def(id: &str, label: &str, token: &str, custom: Option<&str>) -> SectionTypeDef {
    SectionTypeDef {
      id: id.to_string(),
      label: label.to_string(),
      color_token: token.to_string(),
      custom_color: custom.map(str::to_string),
    }
  }

  fn token(name: &str) -> SectionColor {
    SectionColor::Token(name.to_string())
  }

  #[test]
  fn lookup_matches_id_or_label_any_case() {
    for (query, id) in [
      ("verse", "verse"),
      ("Chorus", "chorus"),
      ("PRE-CHORUS", "pre-chorus"),
      (" tag ", "tag"),
      ("Other", "other"),
    ] {
      assert_eq!(resolve_section_type(query, &[]).id, id);
    }
  }

  #[test]
  fn lookup_unknown_falls_back_to_other() {
    assert_eq!(resolve_section_type("unknown", &[]).id, "other");
    assert_eq!(resolve_section_type("", &[]).id, "other");
  }

  #[test]
  fn lookup_color_uses_token_by_default() {
    assert_eq!(section_color("verse", &[]), token("--section-verse"));
    assert_eq!(section_color("Chorus", &[]), token("--section-chorus"));
    assert_eq!(section_color("unknown", &[]), token("--section-other"));
  }

  #[test]
  fn lookup_custom_registry() {
    let registry = [
      def("verse", "Verse", "--section-verse", Some(" #ff0000 ")),
      def("chorus", "Refrain", "--section-chorus", Some("   ")),
      def("other", "Other", "--section-other", None),
    ];
    assert_eq!(
      section_color("verse", &registry),
      SectionColor::Custom("#ff0000".to_string())
    );
    assert_eq!(
      section_color("refrain", &registry),
      token("--section-chorus")
    );
    assert_eq!(section_color("bridge", &registry), token("--section-other"));
  }

  #[test]
  fn lookup_registry_without_other_uses_builtin_other() {
    let registry = [def("verse", "Verse", "--section-verse", None)];
    assert_eq!(section_color("verse", &registry), token("--section-verse"));
    assert_eq!(section_color("bridge", &registry), token("--section-other"));
  }
}
