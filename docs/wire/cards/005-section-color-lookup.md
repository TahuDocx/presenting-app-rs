# Card 005: find a section type and its colour

Milestone: M2 (`core::group_colors` lookup)
Crate: presenting-core
Filter: group_colors::tests::lookup
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\core\src\group_colors.rs

Needs card 004 done (it creates group_colors.rs). Do not change anything card 004 wrote.

## Goal

`section_color("refrain", &registry)` returns the user's custom colour or the token, with React's
fallbacks.

## Read (React, read only, only these lines)

- C:\Users\yahuariel\Documents\Code\presenting-app\src\renderer\render\group-colors.ts lines 48-88:
  `resolveSectionType`, `getSectionColorVar`

## Rust shape (copy exactly; you write only the function bodies)

Add after `default_section_types`, before `#[cfg(test)]`:

    /// Type whose id or label equals `type_id` (trimmed, any case); else the registry's `other`;
    /// else the built-in `other`. An empty `registry` means the built-in list.
    #[must_use]
    pub fn resolve_section_type(type_id: &str, registry: &[SectionTypeDef]) -> SectionTypeDef

    /// Colour of the type `resolve_section_type` finds: `Custom` when its trimmed `custom_color` is
    /// not empty, else `Token(color_token)`.
    #[must_use]
    pub fn section_color(type_id: &str, registry: &[SectionTypeDef]) -> SectionColor

## Tests

Write first, inside the existing `mod tests` (do not touch card 004's tests). Every test name starts
with `lookup_`. Add this helper in the test module:
`fn def(id: &str, label: &str, token: &str, custom: Option<&str>) -> SectionTypeDef`
(struct literal with `.to_string()` / `.map(str::to_string)`).
Write `Token("--x")` as `SectionColor::Token("--x".to_string())`.

- `lookup_matches_id_or_label_any_case`: with `&[]` the id of `resolve_section_type(..)` for
  `"verse"` is verse; `"Chorus"` chorus; `"PRE-CHORUS"` pre-chorus; `" tag "` tag; `"Other"` other
- `lookup_unknown_falls_back_to_other`: with `&[]`: `"unknown"` -> other; `""` -> other
- `lookup_color_uses_token_by_default`: `section_color("verse", &[])` == `Token("--section-verse")`;
  `"Chorus"` -> `Token("--section-chorus")`; `"unknown"` -> `Token("--section-other")`
- `lookup_custom_registry`: registry = [def("verse","Verse","--section-verse",Some(" #ff0000 ")),
  def("chorus","Refrain","--section-chorus",Some("   ")), def("other","Other","--section-other",None)]:
  `"verse"` -> `Custom("#ff0000")`; `"refrain"` -> `Token("--section-chorus")`;
  `"bridge"` -> `Token("--section-other")`
- `lookup_registry_without_other_uses_builtin_other`: registry = [def("verse","Verse","--section-verse",None)]:
  `"verse"` -> `Token("--section-verse")`; `"bridge"` -> `Token("--section-other")`

Vectors verified: React `resolveSectionType` / `getSectionColorVar` bundled with esbuild and run on
node 26, 2026-12-18 (`var(--x)` mapped to `Token("--x")`).

## Port notes

- `registry.is_empty()` -> use `default_section_types()`.
- Compare `item.id.to_lowercase()` and `item.label.to_lowercase()` with `type_id.trim().to_lowercase()`.
- Find with `.iter().find(..)`, then `.or_else(|| find "other")`, then `.cloned()`, then
  `.unwrap_or_else(..)` with a built-in `other` struct literal (no `unwrap`).
- `custom_color.as_deref().map(str::trim)` non-empty -> `Custom(trimmed.to_string())`.

## Edits outside the new code

- None.

## Out of scope

- `sectiontypes.json` file IO, deck flattening (`buildFlatDeckSlides`), transport logic, Cargo.toml.
