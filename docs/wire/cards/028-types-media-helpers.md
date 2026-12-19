# Card 028: media loop, logo and empty background, slide background
Milestone: M5 (backgrounds: logo, empty background, slide-owned background)
Tier: small
Size: large
Crate: presenting-core
Filter: types::tests::media_
Deps: card 151 (`crate::media::MediaKind`) done. `crate::settings::EmptyBackground` (exists) is reused, not redefined.
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\core\src\types.rs

## Goal

`resolve_media_loop`, `resolve_logo_media`, `resolve_empty_background` and `extract_slide_background` return
what the React functions in `shared/types.ts` return.

## Read (React, read only, only these lines)

- C:\Users\yahuariel\Documents\Code\presenting-app\src\shared\types.ts lines 397 (`MediaKind`), 421-432
  (`resolveMediaLoop`), 977-1064 (`isVideoMediaSrc`, `resolveLogoMedia`, `resolveEmptyBackground`,
  `extractSlideBackground`)

No React test file covers these four functions; every value below was computed by running the React code.

## Rust shape (copy exactly; you write only the function bodies)

`MediaKind` already exists in `crate::media` (card 151); do not define it again. In types.rs add
`use crate::media::MediaKind;` on a new line after `use serde::{Deserialize, Deserializer, Serialize};`
(blank line between). Add the items below after `create_initial_output_state` and above `#[cfg(test)]`
(the settings type is written with its full path inside the function):

    /// Effective loop setting of a media item: video loops unless `loop_pref` is `Some(false)`; audio
    /// loops only when `loop_pref` is `Some(true)`; an image never loops.
    #[must_use]
    pub fn resolve_media_loop(kind: MediaKind, loop_pref: Option<bool>) -> bool

    /// True when the text before the first `?` and then the first `#`, lower-cased, ends with `.mp4`,
    /// `.webm`, `.mov`, `.mkv`, `.avi` or `.m4v`.
    fn is_video_media_src(media_src: &str) -> bool

    /// Background for the logo screen: `None` for a missing or blank value, else `kind` video or image
    /// by `is_video_media_src`, `src` = the trimmed value, `fit` contain, `muted` true, `loop_playback` true.
    #[must_use]
    pub fn resolve_logo_media(logo_media: Option<&str>) -> Option<BackgroundSpec>

    /// Render-ready empty background: `Black` -> `None`; `Logo` -> `resolve_logo_media(logo_media)`;
    /// `Media` -> its `media` JSON read as a `BackgroundSpec` (`None` when it is not one).
    #[must_use]
    pub fn resolve_empty_background(spec: &crate::settings::EmptyBackground, logo_media: Option<&str>)
      -> Option<BackgroundSpec>

    /// Primary slide-owned or template-owned background as a `BackgroundSpec`.
    /// 1. `content.background` with a non-empty `src` wins and is returned as it is.
    /// 2. Else take `content.elements` (when `Some`, even empty) or `template.elements`, keep elements with
    ///    `is_background == Some(true)`, `hidden != Some(true)`, type image or media and a non-empty `src`,
    ///    and pick the one with the highest `z` (the first one on a tie).
    /// 3. A media element gives video / cover / muted true / loop true; an image gives image / cover
    ///    (`muted` and `loop_playback` `None`). No candidate gives `None`.
    #[must_use]
    pub fn extract_slide_background(content: &SlideContent, template: &Template) -> Option<BackgroundSpec>

## Tests

Write first, inside the existing `mod tests` of types.rs (it has `use serde_json::{Value, json};` and
`use super::*;`). Helpers:

    fn as_json(spec: &Option<BackgroundSpec>) -> Value { serde_json::to_value(spec).unwrap() }   // None -> null
    fn logo_json(kind: &str, src: &str) -> Value {
      json!({ "kind": kind, "src": src, "fit": "contain", "muted": true, "loop": true })
    }
    fn image_json(src: &str) -> Value { json!({ "kind": "image", "src": src, "fit": "cover" }) }
    fn el(id: &str, ty: &str, z: f64, extra: Value) -> LayoutElement {   // x 0, y 0, w 1, h 1, style {} + extra keys
      let mut v = json!({ "id": id, "type": ty, "x": 0, "y": 0, "w": 1, "h": 1, "z": z, "style": {} });
      v.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
      serde_json::from_value(v).unwrap()
    }
    fn content(extra: Value) -> SlideContent {   // {"id":"s","lines":[]} + extra keys, same way
    }
    fn template_with_bg() -> Template {   // default_template() with elements = [el("c","content",1,{}),
                                          //   el("i1","image",0,{"isBackground":true,"src":"media:///t1.png"})]
    }

- `media_loop_defaults_per_kind`: Video `None` true; Video `Some(true)` true; Video `Some(false)` false; Audio
  `None` false; Audio `Some(true)` true; Audio `Some(false)` false; Image `Some(true)` false; Image `None` false
- `media_logo_picks_video_or_image_by_extension`: `as_json(&resolve_logo_media(Some(input)))` ==
  `logo_json(kind, src)` for (input, src, kind): `media:///logo.png` same, image; `media:///intro.MP4` same,
  video; `media:///clip.webm` with 2 spaces on each side (input) -> `media:///clip.webm` (trimmed), video; `media:///a.mov?x=1` same, video;
  `media:///a.mkv#t=5` same, video; `media:///a.mp4.png` same, image; `media:///a.avi?y.png` same, video;
  `media:///a.m4v` same, video; `media:///song.mp3` same, image; `x.mp4?a#b` same, video
- `media_logo_blank_or_missing_is_none`: `None`, `Some("")`, `Some("   ")` -> `None`
- `media_empty_background_by_mode`: Black (logo given) -> `None`; Logo + `Some("media:///logo.png")` ->
  `logo_json("image","media:///logo.png")`; Logo + `None` -> `None`; Media with JSON
  `{"kind":"image","src":"media:///bg.png","fit":"cover"}` -> that same JSON; Media with `{"nope":1}` -> `None`
  (Rust-only edge, not from React)
- `media_extract_prefers_slide_background_then_template`: with `template_with_bg()`: `content` having
  background `{"kind":"image","src":"media:///bg.png","fit":"cover"}` -> that JSON; background with `"src":""` ->
  `image_json("media:///t1.png")`; content `{}` -> `image_json("media:///t1.png")`
- `media_extract_picks_highest_z_visible_background_element`: elements (all `isBackground: true` with a `src`):
  image `a` z 1, `b` z 3, `c` z 2 -> `image_json("media:///b.png")`; `a` z 2, `b` z 2 -> `media:///a.png`;
  `a` z 9 with `hidden: true` and `b` z 1 with `hidden: false` -> `media:///b.png`; one `media` element z 0
  `media:///v.mp4` -> `{"kind":"video","src":"media:///v.mp4","fit":"cover","muted":true,"loop":true}`
- `media_extract_none_without_a_usable_element`: image with a `src` but no `isBackground` -> `None`; type
  `shape` with `isBackground` and `src` -> `None`; `isBackground` image without `src` -> `None`; with `"src":""`
  -> `None`; `content({"elements": []})` with `template_with_bg()` -> `None` (the template is not consulted);
  `content({})` with a template whose `elements` is empty -> `None`

Vectors verified: no React test covers them; computed by bundling `shared/types.ts` with esbuild and running it on
node 26 (script `...\scratchpad\writerB\media_vec.ts`, output `media_vec.txt`: 8 loop, 14 logo, 4 empty-background,
14 extract values), 2026-12-18.
Dry run: shapes + tests compile (cargo test --no-run), 2026-12-18; reference bodies passed 7/7.

## Port notes

- `media.loop !== false` -> `loop_pref != Some(false)` (missing counts as true); `Boolean(media.loop)` ->
  `loop_pref == Some(true)`.
- `logo_media?.trim()` then falsy check -> `logo_media?.trim()` and `is_empty()`; JS `toLowerCase` ->
  `to_lowercase()` on the part before `?`/`#`.
- `content.elements ?? template.elements` -> `content.elements.as_ref().unwrap_or(&template.elements)`
  (`Some(vec![])` is kept, so no fallback).
- `.sort((a, b) => b.z - a.z)[0]` -> keep the first element with the strictly greatest `z` (`el.z > best.z`).
- `BackgroundSpec.loop_playback` is the field for JSON key `loop`; `BackgroundFit::Contain` / `Cover`.
- The existing `EmptyBackground::Media` holds raw JSON: read it with `serde_json::from_value(media.clone()).ok()`
  and do not change `settings.rs`.

## Edits outside the new code

- types.rs: the `use crate::media::MediaKind;` line above (tests see it through `use super::*;`).

## Out of scope

- Defining `MediaKind` (card 151 owns it), `MediaRecord` / `MediaItem` structs, changing `settings::EmptyBackground`, UI code, `Cargo.toml`.
