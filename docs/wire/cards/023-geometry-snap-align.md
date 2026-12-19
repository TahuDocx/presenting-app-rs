# Card 023: snapping with guides, alignment, z-order
Milestone: M23 (per-slide element editor: snap, align, layer order)
Tier: small
Size: large
Crate: presenting-core
Filter: geometry::tests::layout_
Deps: 022 (`NormalizedRect`, `ResizeHandle`, `clamp_rect`, `compute_safe_area_rect`, `round4`, constants)
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\core\src\geometry.rs

## Goal

`snap_rect`, `align_rect` and `reorder_element_z` give the same results as React `geometry.ts`.

## Read (React, read only, only these lines)

- C:\Users\yahuariel\Documents\Code\presenting-app\src\renderer\render\geometry.ts lines 17-40,
  126-335: snap types, `collectSnapCandidates`, `findBestSnapDelta`, `snapRect`, `alignRect`, `reorderElementZ`
- C:\Users\yahuariel\Documents\Code\presenting-app\tests\renderer\render\geometry.test.ts lines 51-129
  (snap test, align and z-order part of the last test)

## Rust shape (copy exactly; you write only the function bodies)

Add `use crate::types::LayoutElement;` under the `//!` banner of geometry.rs. Add above `#[cfg(test)]`:

    /// Where a snap guide comes from (`SnapGuideKind` in React).
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum SnapGuideKind { Center, Quarter, Edge, SafeArea, Element }   // one `///` doc per variant

    /// Direction of a guide line.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum GuideOrientation { Vertical, Horizontal }                    // one `///` doc per variant

    /// One active snap guide line to draw.
    #[derive(Debug, Clone, Copy, PartialEq)]
    pub struct SnapGuide { pub orientation: GuideOrientation, pub position: f64, pub kind: SnapGuideKind }

    /// Result of `snap_rect`: the snapped rectangle and the guides that fired.
    #[derive(Debug, Clone, PartialEq)]
    pub struct SnapResult { pub rect: NormalizedRect, pub guides: Vec<SnapGuide> }

    /// Whether a drag moves or resizes (`SnapOptions.mode`).
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum SnapMode { Move, Resize }

    /// Options of `snap_rect`; `Default` = every field `None`.
    #[derive(Debug, Clone, Copy, Default, PartialEq)]
    pub struct SnapOptions {
      pub safe_area_pct: Option<f64>,   // None counts as 0
      pub threshold: Option<f64>,       // None means DEFAULT_SNAP_THRESHOLD
      pub enabled: Option<bool>,        // Some(false) turns snapping off
      pub mode: Option<SnapMode>,       // None behaves like Move
      pub handle: Option<ResizeHandle>, // used when mode is Resize
    }

    /// Alignment target (`AlignAction` in React: left, centerH, right, top, centerV, bottom).
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum AlignAction { Left, CenterH, Right, Top, CenterV, Bottom }

    /// Stacking move (`ZOrderDirection` in React).
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum ZOrderDirection { Up, Down, Front, Back }

(Write each struct field and enum variant on its own line with its own `///` doc, as CONVENTION.md
requires; the one-line forms above are only for brevity.)

    /// Snap to stage centre (0.5), edges (0, 1), quarters (0.25, 0.75), the safe-area lines (only
    /// when the safe inset is > 0) and sibling lines (left, centre, right / top, centre, bottom, each
    /// `round4`). Candidate order is exactly that, then the siblings in slice order. The input is
    /// clamped first; `enabled == Some(false)` returns it with no guides.
    #[must_use]
    pub fn snap_rect(rect: NormalizedRect, siblings: &[NormalizedRect], options: SnapOptions) -> SnapResult

    /// Align inside `compute_safe_area_rect(safe_area_pct)`, then `clamp_rect`.
    #[must_use]
    pub fn align_rect(rect: NormalizedRect, action: AlignAction, safe_area_pct: f64) -> NormalizedRect

    /// Sort by `z` (stable), move `element_id`, renumber `z` as 1, 2, 3, ... An unknown id returns
    /// the sorted clones with `z` unchanged.
    #[must_use]
    pub fn reorder_element_z(elements: &[LayoutElement], element_id: &str, direction: ZOrderDirection) -> Vec<LayoutElement>

## Tests

Write first, inside the existing `mod tests` of geometry.rs (uses `rect(x,y,w,h)` from card 022). Helpers:
`v(pos, kind)` / `h(pos, kind)` build a vertical / horizontal `SnapGuide`; `opts(safe_pct, threshold)`
builds `SnapOptions { safe_area_pct, threshold, ..Default::default() }`; `resizing(handle)` builds
`mode: Some(Resize), handle: Some(handle)`; `layers(&[("a",1.0),..])` builds `LayoutElement`s from
`json!({"id":id,"type":"shape","x":0,"y":0,"w":1,"h":1,"z":z,"style":{}})`; `stack(&els)` joins
`format!("{}:{}", id, z)` with commas. Use `use SnapGuideKind::*;` in the test bodies.

- `layout_snap_centre_safe_area_siblings_and_quarters` (compare `.rect.x` etc. exactly, guides with
  `contains`): `snap(r(0.256,0.2,0.5,0.2), [], opts(5,0.015))` x == 0.25, has `v(0.5,Center)`;
  `r(0.056,0.044,0.3,0.2)` same opts -> x 0.05, y 0.05, has `v(0.05,SafeArea)` and `h(0.05,SafeArea)`;
  sibling `r(0.12,0.7,0.4,0.15)`, rect `r(0.128,0.2,0.3,0.15)`, opts(None,0.015) -> x 0.12, has
  `v(0.12,Element)`; `enabled: Some(false)` on `r(0.256,0.2,0.5,0.2)` -> x 0.256, no guides; default
  options on `r(0.015,0.056,0.4,0.4)` -> x 0, y 0.05, has `v(0,Edge)` and `h(0.25,Quarter)`
- `layout_snap_exact_guides_and_zero_threshold` (guides compared as the whole vec, in order): default
  options `r(0.1,0.1,0.3,0.3)` -> same rect, `[v(0.25,Quarter), h(0.25,Quarter)]`; sibling
  `r(0.1,0.5,0.4,0.3)`, rect `r(0.3,0.62,0.2,0.1)` -> `r(0.3,0.6,0.2,0.1)`, `[v(0.3,Element),
  h(0.65,Element)]`; threshold `Some(0.0)` on `r(0.256,0.2,0.5,0.2)` -> unchanged, no guides
- `layout_snap_resize_moves_only_the_handle_edges`: `(E)` `r(0.2,0.2,0.545,0.4)` -> `r(0.2,0.2,0.55,0.4)`,
  `[v(0.75,Quarter)]`; `(Nw)` `r(0.255,0.745,0.3,0.2)` -> `r(0.25,0.75,0.305,0.195)`,
  `[v(0.25,Quarter), h(0.75,Quarter)]`; `(W)` `r(0.49,0.5,0.04,0.04)` -> unchanged, no guides (snap
  would make the width 0.03); `(S)` `r(0.1,0.1,0.3,0.39)` -> `r(0.1,0.1,0.3,0.4)`, `[h(0.5,Center)]`;
  `mode: Some(Resize)` with `handle: None` on `r(0.256,0.2,0.5,0.2)` -> moves like Move:
  `r(0.25,0.2,0.5,0.2)`, `[v(0.5,Center)]`
- `layout_align_inside_the_safe_area`: rect `r(0.2,0.2,0.4,0.2)`, pct 5: Left x 0.05, CenterH x 0.3, Right x
  0.55, Top y 0.05, CenterV y 0.4, Bottom y 0.75. Whole rect: pct 0 Left `r(0,0.2,0.4,0.2)`, Right
  `r(0.6,0.2,0.4,0.2)`, Bottom `r(0.2,0.8,0.4,0.2)`; pct 15 Left `r(0.15,0.2,0.4,0.2)`, Right
  `r(0.45,0.2,0.4,0.2)`, Top `r(0.2,0.15,0.4,0.2)`, Bottom `r(0.2,0.65,0.4,0.2)`; `r(0.2,0.2,0.95,0.2)`
  Right pct 10 -> `r(0,0.2,0.95,0.2)`
- `layout_zorder_moves_one_element_and_renumbers`: elements a:1, b:2, c:3; `stack` after each
  (id, dir): a Up `b:1,a:2,c:3`; a Down `a:1,b:2,c:3`; a Front `b:1,c:2,a:3`; a Back `a:1,b:2,c:3`;
  b Up `a:1,c:2,b:3`; b Down `b:1,a:2,c:3`; b Front `a:1,c:2,b:3`; b Back `b:1,a:2,c:3`;
  c Up `a:1,b:2,c:3`; c Down `a:1,c:2,b:3`; c Front `a:1,b:2,c:3`; c Back `c:1,a:2,b:3`; input slice unchanged
- `layout_zorder_unknown_id_keeps_z_and_sorts`: a:1,b:2,c:3 + `zz` Up -> `a:1,b:2,c:3`; input
  c:3,a:10,b:0.5 + `zz` Front -> `b:0.5,c:3,a:10`; same input + `a` Up -> `b:1,c:2,a:3`; all z 1: `zz` Up
  -> `a:1,b:1,c:1`, `a` Front -> `b:1,c:2,a:3`

Vectors verified: React test file green (`Tests  4 passed (4)`); extra values computed by bundling
geometry.ts with esbuild and running it on node 26 (script `...\scratchpad\writerB\snap_vec.ts`),
2026-12-18.
Dry run: shapes + tests compile (cargo test --no-run), 2026-12-18; reference bodies passed 6/6.

## Port notes

- Best snap: loop points then candidates, replace only when `abs <= threshold` and (no best yet or
  `abs < best.abs`) (strict `<`: the first candidate wins ties).
- Move mode points: `[x + w/2, x, x + w]` (centre first) for vertical, same for horizontal; at most one
  guide per axis. Resize mode (`mode == Some(Resize)` and a handle): W handles test `left`, else E handles
  `right`; N handles test `top`, else S handles `bottom`; a snap that would make the size < MIN is skipped.
- `options.threshold ?? DEFAULT` and `safeAreaPct ?? 0` -> `unwrap_or`; `enabled === false` ->
  `options.enabled == Some(false)`.
- `Array.sort` by `a.z - b.z` is stable: `sort_by` with `a.z.partial_cmp(&b.z).unwrap_or(Equal)` is too.
- `ordered.splice(Math.min(len, idx + 1), 0, item)` after removing the item: `insert((idx + 1).min(len), item)`;
  Down: `insert(idx.saturating_sub(1), item)`; Front: `push`; Back: `insert(0, item)`.
- New `z` = `f64::from(u32::try_from(order_idx + 1).unwrap_or(u32::MAX))` (no `as`).

## Edits outside the new code

- None.

## Out of scope

- The 022 functions, UI code, `LayoutElement` changes, serde derives.
