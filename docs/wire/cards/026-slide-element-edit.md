# Card 026: create, duplicate, lock and hide slide elements
Milestone: M23 (per-slide element editor)
Tier: small
Size: large
Crate: presenting-core
Filter: slide_elements::tests::element_
Deps: 025 (module, test helpers `parse`-style fixtures), 022 (`geometry::{clamp, round4}` are `pub(crate)`)
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\core\src\slide_elements.rs

## Goal

`create_slide_element`, `duplicate_slide_element`, `toggle_element_lock` and
`toggle_element_visibility` return exactly what React `slide-elements.ts` returns.

## Read (React, read only, only these lines)

- C:\Users\yahuariel\Documents\Code\presenting-app\src\renderer\render\slide-elements.ts lines 15-24,
  46-60, 100-307: options, `round4`, `clamp`, `allocateUniqueId`, `createSlideElement`,
  `duplicateSlideElement`, `toggleElementLock`, `toggleElementVisibility`
- C:\Users\yahuariel\Documents\Code\presenting-app\tests\renderer\render\slide-elements.test.ts lines
  93-150

## Rust shape (copy exactly; you write only the function bodies)

Imports at the top of slide_elements.rs become:

    use std::collections::BTreeSet;
    use crate::content::{Presentation, Slide};
    use crate::geometry::{clamp, round4};
    use crate::types::{FontWeight, LayoutElement, LayoutElementType, Template, TextAlign, TextStyle};

(Drop `Presentation` if card 027 is not done and the compiler warns it unused.) Add above `#[cfg(test)]`:

    /// Options of `create_slide_element` (`CreateSlideElementOptions` in React).
    #[derive(Debug, Clone, Default, PartialEq, Eq)]
    pub struct CreateSlideElementOptions {
      /// Media source for image and media elements; an empty string counts as missing.
      pub src: Option<String>,
      /// Text for text and copyright elements (an empty string is kept).
      pub text: Option<String>,
      /// Create a full-stage background element (image and media only).
      pub is_background: bool,
    }

    /// Result of `duplicate_slide_element` (`DuplicateElementResult` in React).
    #[derive(Debug, Clone, PartialEq)]
    pub struct DuplicateElementResult {
      /// All elements including the copy (last), or a plain clone when the id was not found.
      pub elements: Vec<LayoutElement>,
      /// Id of the copy, `None` when the id was not found.
      pub duplicated_id: Option<String>,
    }

    /// `<prefix>-1`, `<prefix>-2`, ... : the first one not in `existing_ids` (`allocateUniqueId`).
    fn allocate_unique_id(prefix: &str, existing_ids: &BTreeSet<String>) -> String

    /// TS name of an element type: content, text, copyright, image, shape, media, timer.
    fn type_name(element_type: LayoutElementType) -> &'static str

    /// Element with every optional field `None`; `rect` is `[x, y, w, h]`.
    fn blank_element(id: String, element_type: LayoutElementType, rect: [f64; 4], z: f64, style: TextStyle) -> LayoutElement

    /// New element with id `el-<type>-N` (first free N) and the defaults of React `createSlideElement`:
    /// `z` = highest existing `z` (0 when none or all lower) + 1, except background image/media
    /// (z 0, x 0, y 0, w 1, h 1, radius 0, `is_background` Some(true)). `src` is set only when not
    /// empty. Every value is the one in the JSON of `element_create_defaults_for_each_type` below.
    #[must_use]
    pub fn create_slide_element(element_type: LayoutElementType, existing: &[LayoutElement],
      options: &CreateSlideElementOptions) -> LayoutElement

    /// Copy of `element_id` appended last: id `<id>-copy-N` (first free N), `x` and `y` + 0.02 then clamped
    /// to `0..max(0, 1 - w|h)` and `round4`, `z` = highest `z` + 1 (0 when none), `locked` = `Some(false)`.
    /// Unknown id: plain clone and `duplicated_id: None`.
    #[must_use]
    pub fn duplicate_slide_element(elements: &[LayoutElement], element_id: &str) -> DuplicateElementResult

    /// Clones with `locked` flipped on the matching element (a missing flag counts as false).
    #[must_use]
    pub fn toggle_element_lock(elements: &[LayoutElement], element_id: &str) -> Vec<LayoutElement>

    /// Clones with `hidden` flipped on the matching element (a missing flag counts as false).
    #[must_use]
    pub fn toggle_element_visibility(elements: &[LayoutElement], element_id: &str) -> Vec<LayoutElement>

## Tests

Write first, inside the existing `mod tests`. Helper:
`fn parse(json: &str) -> LayoutElement { serde_json::from_str(json).unwrap() }` and
`fn create(t) -> LayoutElement` = `create_slide_element(t, &[], &Default::default())`. Compare whole
elements with `assert_eq!(created, parse(JSON))` (parsing turns `1` into `1.0` for you). The JSON
contains `"#`, so write every literal as `r##"..."##`.

- `element_create_defaults_for_each_type` (`create(T)` == `parse(...)`):
  content `{"id":"el-content-1","type":"content","x":0.08,"y":0.14,"w":0.84,"h":0.72,"z":1,"style":{"fontFamily":"Inter, sans-serif","fontSize":64,"fontWeight":600,"color":"#FFFFFF","align":"center","lineHeight":1.25,"shadow":"0 4px 20px rgba(0, 0, 0, 0.75)","autoShrink":true,"minSize":16}}`
  text `{"id":"el-text-1","type":"text","x":0.15,"y":0.1,"w":0.7,"h":0.14,"z":1,"text":"Heading Text","style":{"fontFamily":"Inter, sans-serif","fontSize":48,"fontWeight":700,"color":"#FFFFFF","align":"center","lineHeight":1.2,"autoShrink":true,"minSize":16}}`
  shape `{"id":"el-shape-1","type":"shape","x":0.1,"y":0.2,"w":0.8,"h":0.56,"z":1,"fill":"rgba(13, 11, 8, 0.68)","stroke":"rgba(255, 255, 255, 0.18)","shadow":"0 12px 32px rgba(0, 0, 0, 0.45)","radius":16,"style":{}}`
  image `{"id":"el-image-1","type":"image","x":0.2,"y":0.18,"w":0.6,"h":0.54,"z":1,"radius":10,"style":{}}`
  media `{"id":"el-media-1","type":"media","x":0.18,"y":0.18,"w":0.64,"h":0.56,"z":1,"radius":10,"style":{}}`
  timer `{"id":"el-timer-1","type":"timer","x":0.72,"y":0.06,"w":0.22,"h":0.1,"z":1,"style":{"fontFamily":"JetBrains Mono, monospace","fontSize":44,"fontWeight":700,"color":"#F2BB2D","align":"right","lineHeight":1.1}}`
  copyright `{"id":"el-copyright-1","type":"copyright","x":0.06,"y":0.88,"w":0.88,"h":0.08,"z":1,"text":"CCLI Song #22025 · Public Domain","style":{"fontFamily":"Inter, sans-serif","fontSize":22,"fontWeight":500,"color":"rgba(255, 255, 255, 0.72)","align":"left","lineHeight":1.2,"autoShrink":true,"minSize":12}}`
- `element_create_with_src_background_and_text_options` (existing `[]`; options `src`, `text`, `is_background`):
  image + src `media:///photo.png` -> image JSON above plus `"src":"media:///photo.png"` (after `"z":1,`);
  image + src + background -> `{"id":"el-image-1","type":"image","x":0,"y":0,"w":1,"h":1,"z":0,"src":"media:///photo.png","isBackground":true,"radius":0,"style":{}}`;
  image + background, no src -> same without the `src` key; media + `media:///clip.mp4` + background ->
  `{"id":"el-media-1","type":"media","x":0,"y":0,"w":1,"h":1,"z":0,"src":"media:///clip.mp4","isBackground":true,"radius":0,"style":{}}`;
  media with `src: Some("")` -> the plain media JSON above; text with `Some("Hi")` -> text `"Hi"`;
  text with `Some("")` -> text `""`; copyright with `Some("X")` -> text `"X"`
- `element_create_unique_ids_and_next_z`: creating the 7 types one after another into a growing list gives 7
  distinct ids, `w >= 0.04`, `h >= 0.04`, z `[1,2,3,4,5,6,7]`. Existing `el-text-1` (z 5) and `el-text-2` (z 2)
  (minimal JSON with `"style":{}`): new text has id `el-text-3` and z 6; background image has z 0; one
  existing element with z -3: new shape z 1
- `element_duplicate_offsets_clamps_and_unlocks`: base `{"id":"el-1","type":"text","x":0.2,"y":0.2,"w":0.5,"h":0.2,"z":1,"locked":true,"text":"Title","style":{"fontSize":48}}`
  -> `duplicated_id` `el-1-copy-1`, 2 elements, the first equals the base, the second `{"id":"el-1-copy-1","type":"text","x":0.22,"y":0.22,"w":0.5,"h":0.2,"z":2,"locked":false,"text":"Title","style":{"fontSize":48}}`,
  base still `locked == Some(true)`. Edge: `a` (x 0.95, y 0.95, w 0.1, h 0.1, z 3, shape, style `{}`) next to `a-copy-1`
  (x 0, y 0, w 0.1, h 0.1, z 1) -> id `a-copy-2`, copy `{"id":"a-copy-2","type":"shape","x":0.9,"y":0.9,"w":0.1,"h":0.1,"z":4,"style":{},"locked":false}`
  at index 2. Wide `w` (x 0.5, y 0.5, w 1.2, h 1.5, z 1) -> copy x 0, y 0, z 2, id `w-copy-1`. Unknown id ->
  `duplicated_id` `None`, elements equal the input
- `element_toggle_lock_and_visibility_flip_one_element`: plain text `p` (no flags): lock -> `Some(true)`, again ->
  `Some(false)`; visibility -> `hidden Some(true)`, again -> `Some(false)`; the input is unchanged (`None`);
  unknown id returns an equal copy

Vectors verified: React test file green (`Tests  5 passed (5)`); every JSON value above computed by
bundling slide-elements.ts with esbuild and running it on node 26 (script
`...\scratchpad\writerB\el_vec.ts`, output `el_vec.txt`), 2026-12-18.
Dry run: shapes + tests compile (cargo test --no-run), 2026-12-18; reference bodies passed 5/5.

## Port notes

- `options.text ?? 'Heading Text'` -> `options.text.clone().unwrap_or_else(...)` (only `None` falls back);
  `options.src ? {src}` -> `.filter(|s| !s.is_empty())`. Copyright default text uses `\u{b7}`.
- `fontWeight` values are `Some(FontWeight::Number(serde_json::Number::from(700)))`; `align` uses `TextAlign`;
  start style fields from `TextStyle::default()` and set only the listed ones.
- `reduce((acc, el) => Math.max(acc, el.z), 0)` -> `fold(0.0_f64, |acc, el| acc.max(el.z))`.
- Image/media: background -> x 0, y 0, w 1, h 1, z 0, radius 0; else image `0.2/0.18/0.6/0.54`, media
  `0.18/0.18/0.64/0.56`, z = next z, radius 10; `is_background` is `Some(true)` or `None`.
- `!cloned.locked` on a missing flag is `true`: `Some(!el.locked.unwrap_or(false))`.

## Edits outside the new code

- None (module and `pub mod slide_elements;` exist after card 025).

## Out of scope

- Presentation slide functions (card 027), UI code, changes to `types.rs`.
