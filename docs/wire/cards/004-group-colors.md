# Card 004: section type data and the 8 built-in types

Milestone: M2 (`core::group_colors`; `sectiontypes.json` file format, no file IO yet)
Crate: presenting-core
Filter: group_colors::
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\core\src\group_colors.rs (new)
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\core\src\lib.rs

## Goal

`SectionTypeDef` reads and writes the same JSON keys as React, and `default_section_types()` returns
React's 8 built-in types in order.

## Read (React, read only, only these lines)

- C:\Users\yahuariel\Documents\Code\presenting-app\src\shared\types.ts lines 544-549: `SectionTypeDef`
- C:\Users\yahuariel\Documents\Code\presenting-app\src\renderer\render\group-colors.ts lines 20-29:
  `DEFAULT_SECTION_TYPES`

## Rust shape (copy exactly; you write only the function body)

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
    pub fn default_section_types() -> Vec<SectionTypeDef>

## Tests

Write first, at the end of group_colors.rs, inside `#[cfg(test)] mod tests` with
`#[allow(clippy::unwrap_used, clippy::expect_used)]` once on the module (not on each test) and
`use super::*;` inside it.

- `default_types_in_react_order`: ids of `default_section_types()` ==
  `["verse", "chorus", "bridge", "pre-chorus", "tag", "intro", "outro", "other"]`; labels ==
  `["Verse", "Chorus", "Bridge", "Pre-Chorus", "Tag", "Intro", "Outro", "Other"]`; token of each ==
  `"--section-" + id`; every `custom_color` is `None`
- `json_keys_are_camel_case`: `serde_json::from_str::<SectionTypeDef>(r#"{"id":"tag","label":"Tag","colorToken":"--section-tag"}"#)`
  has `custom_color == None`, and `serde_json::to_string` of it gives back exactly that string.
  `r##"{"id":"tag","label":"Tag","colorToken":"--section-tag","customColor":"#fff"}"##` also round-trips
  to the same string (use `r##"..."##` here: `"#fff"` would end an `r#"..."#` string early)

Vectors verified: `DEFAULT_SECTION_TYPES` read from `group-colors.ts` 20-29 and run on node 26,
2026-12-18. JSON keys from `shared/types.ts` 544-549.

## Port notes

- Build each type with a struct literal; `color_token: format!("--section-{id}")`, `custom_color: None`.
- A `const` array of `(id, label)` pairs plus `.iter().map(..).collect()` is the shortest body.

## Edits outside the new code

- lib.rs: add `pub mod group_colors;` after the line `pub mod error;`

## Out of scope

- Lookup functions (card 005), `sectiontypes.json` file IO, Cargo.toml.
