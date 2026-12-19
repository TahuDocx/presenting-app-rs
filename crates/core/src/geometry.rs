//! presenting_core::geometry -- Normalized (0..1) rectangle math for the layout editor.
//! Layer: core  Rank: 0  (pure; zero fs, db, or ui deps)
//! Invariant: rectangles returned stay inside [0, 1] with w >= MIN_ELEMENT_WIDTH, h >= MIN_ELEMENT_HEIGHT.

use crate::types::LayoutElement;

/// Smallest allowed element width (fraction of the stage).
pub const MIN_ELEMENT_WIDTH: f64 = 0.04;
/// Smallest allowed element height (fraction of the stage).
pub const MIN_ELEMENT_HEIGHT: f64 = 0.04;
/// Default snap distance (fraction of the stage); used by card 023.
pub const DEFAULT_SNAP_THRESHOLD: f64 = 0.022;

/// A rectangle in stage fractions: every value is 0..1 of the stage width or height.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NormalizedRect {
  /// Left edge.
  pub x: f64,
  /// Top edge.
  pub y: f64,
  /// Width.
  pub w: f64,
  /// Height.
  pub h: f64,
}

/// One of the 8 resize handles (`'nw' | 'n' | 'ne' | 'e' | 'se' | 's' | 'sw' | 'w'` in React).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResizeHandle {
  /// Top left corner.
  Nw,
  /// Top edge.
  N,
  /// Top right corner.
  Ne,
  /// Right edge.
  E,
  /// Bottom right corner.
  Se,
  /// Bottom edge.
  S,
  /// Bottom left corner.
  Sw,
  /// Left edge.
  W,
}

/// Round to 4 decimals like React `Math.round(v * 10000) / 10000` (ties go up).
/// `pub(crate)` because `slide_elements` (card 026) reuses it.
pub(crate) fn round4(value: f64) -> f64 {
  (value * 10000.0 + 0.5).floor() / 10000.0
}

/// `min(max, max(min, value))` for finite inputs. `pub(crate)` for card 026.
pub(crate) fn clamp(value: f64, min: f64, max: f64) -> f64 {
  value.max(min).min(max)
}

/// Clamp into [0, 1]: `w`/`h` into `[MIN, 1]` first, then `x`/`y` into `[0, max(0, 1 - w|h)]`,
/// every result rounded with `round4`.
#[must_use]
pub fn clamp_rect(rect: NormalizedRect) -> NormalizedRect {
  let w = round4(clamp(rect.w, MIN_ELEMENT_WIDTH, 1.0));
  let h = round4(clamp(rect.h, MIN_ELEMENT_HEIGHT, 1.0));
  let x = round4(clamp(rect.x, 0.0, (1.0 - w).max(0.0)));
  let y = round4(clamp(rect.y, 0.0, (1.0 - h).max(0.0)));
  NormalizedRect { x, y, w, h }
}

/// Title-safe rectangle: `inset = round4(pct / 100)` with `pct` clamped to 0..15 (a non-finite
/// `safe_area_pct` counts as 0); `x = y = inset`; `w = h = round4(1 - inset * 2)`.
#[must_use]
pub fn compute_safe_area_rect(safe_area_pct: f64) -> NormalizedRect {
  let safe_pct = clamp(
    if safe_area_pct.is_finite() {
      safe_area_pct
    } else {
      0.0
    },
    0.0,
    15.0,
  );
  let inset = round4(safe_pct / 100.0);
  NormalizedRect {
    x: inset,
    y: inset,
    w: round4(1.0 - inset * 2.0),
    h: round4(1.0 - inset * 2.0),
  }
}

/// Move by `(dx, dy)` then `clamp_rect`; `w` and `h` unchanged before clamping.
#[must_use]
pub fn move_rect(start: NormalizedRect, dx: f64, dy: f64) -> NormalizedRect {
  clamp_rect(NormalizedRect {
    x: start.x + dx,
    y: start.y + dy,
    w: start.w,
    h: start.h,
  })
}

/// Resize from one handle keeping the opposite edges fixed, then `clamp_rect`. Handles with W
/// move `left` (clamped to `0..right - MIN_W`), with E move `right` (`left + MIN_W..1`), with N
/// move `top` (`0..bottom - MIN_H`), with S move `bottom` (`top + MIN_H..1`); apply in the order
/// left, right, top, bottom, each using the already updated values.
#[must_use]
pub fn resize_rect(
  start: NormalizedRect,
  handle: ResizeHandle,
  dx: f64,
  dy: f64,
) -> NormalizedRect {
  use ResizeHandle::*;
  let mut left = start.x;
  let mut right = start.x + start.w;
  let mut top = start.y;
  let mut bottom = start.y + start.h;

  if matches!(handle, Nw | W | Sw) {
    left = clamp(start.x + dx, 0.0, right - MIN_ELEMENT_WIDTH);
  }
  if matches!(handle, Ne | E | Se) {
    right = clamp(start.x + start.w + dx, left + MIN_ELEMENT_WIDTH, 1.0);
  }
  if matches!(handle, Nw | N | Ne) {
    top = clamp(start.y + dy, 0.0, bottom - MIN_ELEMENT_HEIGHT);
  }
  if matches!(handle, Sw | S | Se) {
    bottom = clamp(start.y + start.h + dy, top + MIN_ELEMENT_HEIGHT, 1.0);
  }

  clamp_rect(NormalizedRect {
    x: left,
    y: top,
    w: right - left,
    h: bottom - top,
  })
}

/// Where a snap guide comes from (`SnapGuideKind` in React).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SnapGuideKind {
  /// Stage centre line (0.5).
  Center,
  /// Quarter line (0.25 or 0.75).
  Quarter,
  /// Stage edge (0 or 1).
  Edge,
  /// Title-safe inset line.
  SafeArea,
  /// Edge or centre line of a sibling element.
  Element,
}

/// Direction of a guide line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuideOrientation {
  /// Vertical line (constant x).
  Vertical,
  /// Horizontal line (constant y).
  Horizontal,
}

/// One active snap guide line to draw.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SnapGuide {
  /// Direction of the line.
  pub orientation: GuideOrientation,
  /// Position of the line in stage fractions.
  pub position: f64,
  /// Which candidate produced the line.
  pub kind: SnapGuideKind,
}

/// Result of `snap_rect`: the snapped rectangle and the guides that fired.
#[derive(Debug, Clone, PartialEq)]
pub struct SnapResult {
  /// Snapped, clamped rectangle.
  pub rect: NormalizedRect,
  /// Guides that fired, in the order they were found.
  pub guides: Vec<SnapGuide>,
}

/// Whether a drag moves or resizes (`SnapOptions.mode`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SnapMode {
  /// Drag the whole rectangle.
  Move,
  /// Drag one resize handle.
  Resize,
}

/// Options of `snap_rect`; `Default` = every field `None`.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct SnapOptions {
  /// Safe-area percentage; `None` counts as 0.
  pub safe_area_pct: Option<f64>,
  /// Snap distance; `None` means `DEFAULT_SNAP_THRESHOLD`.
  pub threshold: Option<f64>,
  /// `Some(false)` turns snapping off.
  pub enabled: Option<bool>,
  /// Move or resize; `None` behaves like `Move`.
  pub mode: Option<SnapMode>,
  /// Handle used when `mode` is `Resize`.
  pub handle: Option<ResizeHandle>,
}

/// Alignment target (`AlignAction` in React: left, centerH, right, top, centerV, bottom).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlignAction {
  /// Align to the safe-area left edge.
  Left,
  /// Centre horizontally in the safe area.
  CenterH,
  /// Align to the safe-area right edge.
  Right,
  /// Align to the safe-area top edge.
  Top,
  /// Centre vertically in the safe area.
  CenterV,
  /// Align to the safe-area bottom edge.
  Bottom,
}

/// Stacking move (`ZOrderDirection` in React).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ZOrderDirection {
  /// Move one step towards the front.
  Up,
  /// Move one step towards the back.
  Down,
  /// Move to the front.
  Front,
  /// Move to the back.
  Back,
}

/// One snap target line: a position on one axis and what produced it.
#[derive(Debug, Clone, Copy)]
struct SnapCandidate {
  /// Position of the line in stage fractions.
  position: f64,
  /// Which candidate produced the line.
  kind: SnapGuideKind,
}

/// Best match of one snap search: the shift needed and the line it lands on.
#[derive(Debug, Clone, Copy)]
struct SnapHit {
  /// Shift to add to the moved edge so it lands on the candidate.
  delta: f64,
  /// Line the edge snaps to.
  candidate: SnapCandidate,
}

/// Build the vertical and horizontal candidate lines for `snap_rect`, in React's order.
fn collect_snap_candidates(
  siblings: &[NormalizedRect],
  safe_area_pct: f64,
) -> (Vec<SnapCandidate>, Vec<SnapCandidate>) {
  let base = [
    SnapCandidate {
      position: 0.5,
      kind: SnapGuideKind::Center,
    },
    SnapCandidate {
      position: 0.0,
      kind: SnapGuideKind::Edge,
    },
    SnapCandidate {
      position: 1.0,
      kind: SnapGuideKind::Edge,
    },
    SnapCandidate {
      position: 0.25,
      kind: SnapGuideKind::Quarter,
    },
    SnapCandidate {
      position: 0.75,
      kind: SnapGuideKind::Quarter,
    },
  ];
  let mut vertical = base.to_vec();
  let mut horizontal = base.to_vec();

  let safe = compute_safe_area_rect(safe_area_pct);
  if safe.x > 0.0 {
    vertical.push(SnapCandidate {
      position: safe.x,
      kind: SnapGuideKind::SafeArea,
    });
    vertical.push(SnapCandidate {
      position: round4(safe.x + safe.w),
      kind: SnapGuideKind::SafeArea,
    });
    horizontal.push(SnapCandidate {
      position: safe.y,
      kind: SnapGuideKind::SafeArea,
    });
    horizontal.push(SnapCandidate {
      position: round4(safe.y + safe.h),
      kind: SnapGuideKind::SafeArea,
    });
  }

  for sib in siblings {
    vertical.push(SnapCandidate {
      position: round4(sib.x),
      kind: SnapGuideKind::Element,
    });
    vertical.push(SnapCandidate {
      position: round4(sib.x + sib.w / 2.0),
      kind: SnapGuideKind::Element,
    });
    vertical.push(SnapCandidate {
      position: round4(sib.x + sib.w),
      kind: SnapGuideKind::Element,
    });
    horizontal.push(SnapCandidate {
      position: round4(sib.y),
      kind: SnapGuideKind::Element,
    });
    horizontal.push(SnapCandidate {
      position: round4(sib.y + sib.h / 2.0),
      kind: SnapGuideKind::Element,
    });
    horizontal.push(SnapCandidate {
      position: round4(sib.y + sib.h),
      kind: SnapGuideKind::Element,
    });
  }

  (vertical, horizontal)
}

/// Find the candidate closest to any point within `threshold`. Ties keep the first found (strict `<`).
fn find_best_snap_delta(
  points: &[f64],
  candidates: &[SnapCandidate],
  threshold: f64,
) -> Option<SnapHit> {
  let mut best: Option<(f64, SnapHit)> = None;
  for &pt in points {
    for &candidate in candidates {
      let delta = candidate.position - pt;
      let abs = delta.abs();
      let better = match best {
        None => true,
        Some((best_abs, _)) => abs < best_abs,
      };
      if abs <= threshold && better {
        best = Some((abs, SnapHit { delta, candidate }));
      }
    }
  }
  best.map(|(_, hit)| hit)
}

/// Turn a snap hit into the guide line it draws.
fn snap_guide(orientation: GuideOrientation, hit: SnapHit) -> SnapGuide {
  SnapGuide {
    orientation,
    position: hit.candidate.position,
    kind: hit.candidate.kind,
  }
}

/// Snap to stage centre (0.5), edges (0, 1), quarters (0.25, 0.75), the safe-area lines (only
/// when the safe inset is > 0) and sibling lines (left, centre, right / top, centre, bottom, each
/// `round4`). Candidate order is exactly that, then the siblings in slice order. The input is
/// clamped first; `enabled == Some(false)` returns it with no guides.
#[must_use]
pub fn snap_rect(
  rect: NormalizedRect,
  siblings: &[NormalizedRect],
  options: SnapOptions,
) -> SnapResult {
  let clamped = clamp_rect(rect);
  if options.enabled == Some(false) {
    return SnapResult {
      rect: clamped,
      guides: Vec::new(),
    };
  }

  let threshold = options.threshold.unwrap_or(DEFAULT_SNAP_THRESHOLD);
  let safe_area_pct = options.safe_area_pct.unwrap_or(0.0);
  let (vertical, horizontal) = collect_snap_candidates(siblings, safe_area_pct);
  let mut guides = Vec::new();

  if let (Some(SnapMode::Resize), Some(handle)) = (options.mode, options.handle) {
    use ResizeHandle::*;
    let mut left = clamped.x;
    let mut right = clamped.x + clamped.w;
    let mut top = clamped.y;
    let mut bottom = clamped.y + clamped.h;

    if matches!(handle, Nw | W | Sw) {
      let hit = find_best_snap_delta(&[left], &vertical, threshold)
        .filter(|hit| right - (left + hit.delta) >= MIN_ELEMENT_WIDTH);
      if let Some(hit) = hit {
        left += hit.delta;
        guides.push(snap_guide(GuideOrientation::Vertical, hit));
      }
    } else if matches!(handle, Ne | E | Se) {
      let hit = find_best_snap_delta(&[right], &vertical, threshold)
        .filter(|hit| right + hit.delta - left >= MIN_ELEMENT_WIDTH);
      if let Some(hit) = hit {
        right += hit.delta;
        guides.push(snap_guide(GuideOrientation::Vertical, hit));
      }
    }

    if matches!(handle, Nw | N | Ne) {
      let hit = find_best_snap_delta(&[top], &horizontal, threshold)
        .filter(|hit| bottom - (top + hit.delta) >= MIN_ELEMENT_HEIGHT);
      if let Some(hit) = hit {
        top += hit.delta;
        guides.push(snap_guide(GuideOrientation::Horizontal, hit));
      }
    } else if matches!(handle, Sw | S | Se) {
      let hit = find_best_snap_delta(&[bottom], &horizontal, threshold)
        .filter(|hit| bottom + hit.delta - top >= MIN_ELEMENT_HEIGHT);
      if let Some(hit) = hit {
        bottom += hit.delta;
        guides.push(snap_guide(GuideOrientation::Horizontal, hit));
      }
    }

    return SnapResult {
      rect: clamp_rect(NormalizedRect {
        x: left,
        y: top,
        w: right - left,
        h: bottom - top,
      }),
      guides,
    };
  }

  let mut next_x = clamped.x;
  let mut next_y = clamped.y;

  let v_points = [
    clamped.x + clamped.w / 2.0,
    clamped.x,
    clamped.x + clamped.w,
  ];
  if let Some(hit) = find_best_snap_delta(&v_points, &vertical, threshold) {
    next_x += hit.delta;
    guides.push(SnapGuide {
      orientation: GuideOrientation::Vertical,
      position: hit.candidate.position,
      kind: hit.candidate.kind,
    });
  }

  let h_points = [
    clamped.y + clamped.h / 2.0,
    clamped.y,
    clamped.y + clamped.h,
  ];
  if let Some(hit) = find_best_snap_delta(&h_points, &horizontal, threshold) {
    next_y += hit.delta;
    guides.push(SnapGuide {
      orientation: GuideOrientation::Horizontal,
      position: hit.candidate.position,
      kind: hit.candidate.kind,
    });
  }

  SnapResult {
    rect: clamp_rect(NormalizedRect {
      x: next_x,
      y: next_y,
      w: clamped.w,
      h: clamped.h,
    }),
    guides,
  }
}

/// Align inside `compute_safe_area_rect(safe_area_pct)`, then `clamp_rect`.
#[must_use]
pub fn align_rect(rect: NormalizedRect, action: AlignAction, safe_area_pct: f64) -> NormalizedRect {
  let safe = compute_safe_area_rect(safe_area_pct);
  let placed = match action {
    AlignAction::Left => NormalizedRect { x: safe.x, ..rect },
    AlignAction::CenterH => NormalizedRect {
      x: safe.x + (safe.w - rect.w) / 2.0,
      ..rect
    },
    AlignAction::Right => NormalizedRect {
      x: safe.x + safe.w - rect.w,
      ..rect
    },
    AlignAction::Top => NormalizedRect { y: safe.y, ..rect },
    AlignAction::CenterV => NormalizedRect {
      y: safe.y + (safe.h - rect.h) / 2.0,
      ..rect
    },
    AlignAction::Bottom => NormalizedRect {
      y: safe.y + safe.h - rect.h,
      ..rect
    },
  };
  clamp_rect(placed)
}

/// Sort by `z` (stable), move `element_id`, renumber `z` as 1, 2, 3, ... An unknown id returns
/// the sorted clones with `z` unchanged.
#[must_use]
pub fn reorder_element_z(
  elements: &[LayoutElement],
  element_id: &str,
  direction: ZOrderDirection,
) -> Vec<LayoutElement> {
  let mut ordered: Vec<LayoutElement> = elements.to_vec();
  ordered.sort_by(|a, b| a.z.partial_cmp(&b.z).unwrap_or(std::cmp::Ordering::Equal));

  let Some(idx) = ordered.iter().position(|el| el.id == element_id) else {
    return ordered;
  };

  let item = ordered.remove(idx);
  match direction {
    ZOrderDirection::Up => {
      let at = (idx + 1).min(ordered.len());
      ordered.insert(at, item);
    }
    ZOrderDirection::Down => ordered.insert(idx.saturating_sub(1), item),
    ZOrderDirection::Front => ordered.push(item),
    ZOrderDirection::Back => ordered.insert(0, item),
  }

  ordered
    .into_iter()
    .enumerate()
    .map(|(order_idx, mut el)| {
      el.z = f64::from(u32::try_from(order_idx + 1).unwrap_or(u32::MAX));
      el
    })
    .collect()
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
  use super::*;
  use serde_json::json;

  fn v(position: f64, kind: SnapGuideKind) -> SnapGuide {
    SnapGuide {
      orientation: GuideOrientation::Vertical,
      position,
      kind,
    }
  }

  fn h(position: f64, kind: SnapGuideKind) -> SnapGuide {
    SnapGuide {
      orientation: GuideOrientation::Horizontal,
      position,
      kind,
    }
  }

  fn opts(safe_pct: f64, threshold: f64) -> SnapOptions {
    SnapOptions {
      safe_area_pct: Some(safe_pct),
      threshold: Some(threshold),
      ..Default::default()
    }
  }

  fn resizing(handle: ResizeHandle) -> SnapOptions {
    SnapOptions {
      mode: Some(SnapMode::Resize),
      handle: Some(handle),
      ..Default::default()
    }
  }

  fn layers(items: &[(&str, f64)]) -> Vec<LayoutElement> {
    items
      .iter()
      .map(|(id, z)| {
        serde_json::from_value(json!({
          "id": id, "type": "shape", "x": 0, "y": 0, "w": 1, "h": 1, "z": z, "style": {}
        }))
        .unwrap()
      })
      .collect()
  }

  fn snap(rect: NormalizedRect, siblings: &[NormalizedRect], options: SnapOptions) -> SnapResult {
    snap_rect(rect, siblings, options)
  }

  fn stack(els: &[LayoutElement]) -> String {
    els
      .iter()
      .map(|e| format!("{}:{}", e.id, e.z))
      .collect::<Vec<_>>()
      .join(",")
  }

  fn rect(x: f64, y: f64, w: f64, h: f64) -> NormalizedRect {
    NormalizedRect { x, y, w, h }
  }

  fn r(x: f64, y: f64, w: f64, h: f64) -> NormalizedRect {
    rect(x, y, w, h)
  }

  #[test]
  fn rects_clamp_inside_the_stage_with_min_size() {
    assert_eq!(clamp_rect(r(-1.0, 2.0, 0.01, 5.0)), r(0.0, 0.0, 0.04, 1.0));
    assert_eq!(
      clamp_rect(r(0.123456, 0.987654, 0.5, 0.5)),
      r(0.1235, 0.5, 0.5, 0.5)
    );
    assert_eq!(clamp_rect(r(0.5, 0.5, 1.5, 0.04)), r(0.0, 0.5, 1.0, 0.04));
  }

  #[test]
  fn rects_safe_area_inset_and_limits() {
    assert_eq!(compute_safe_area_rect(5.0), r(0.05, 0.05, 0.9, 0.9));
    assert_eq!(compute_safe_area_rect(25.0), r(0.15, 0.15, 0.7, 0.7));
    assert_eq!(compute_safe_area_rect(15.0), r(0.15, 0.15, 0.7, 0.7));
    assert_eq!(compute_safe_area_rect(7.5), r(0.075, 0.075, 0.85, 0.85));
    assert_eq!(compute_safe_area_rect(-3.0), r(0.0, 0.0, 1.0, 1.0));
    assert_eq!(compute_safe_area_rect(f64::NAN), r(0.0, 0.0, 1.0, 1.0));
    assert_eq!(compute_safe_area_rect(f64::INFINITY), r(0.0, 0.0, 1.0, 1.0));
  }

  #[test]
  fn rects_move_and_clamp() {
    let start = r(0.2, 0.3, 0.5, 0.4);
    assert_eq!(move_rect(start, 0.1, -0.1), r(0.3, 0.2, 0.5, 0.4));
    assert_eq!(move_rect(start, -0.9, -0.9), r(0.0, 0.0, 0.5, 0.4));
    assert_eq!(move_rect(start, 0.9, 0.9), r(0.5, 0.6, 0.5, 0.4));
    let tie = r(0.1, 0.1, 0.2, 0.2);
    assert_eq!(move_rect(tie, 0.00004, 0.00005), r(0.1, 0.1001, 0.2, 0.2));
  }

  #[test]
  fn rects_resize_from_all_8_handles() {
    use ResizeHandle::*;
    let start = r(0.2, 0.2, 0.4, 0.4);
    assert_eq!(resize_rect(start, E, 0.1, 0.0), r(0.2, 0.2, 0.5, 0.4));
    assert_eq!(resize_rect(start, W, -0.1, 0.0), r(0.1, 0.2, 0.5, 0.4));
    assert_eq!(resize_rect(start, S, 0.0, 0.15), r(0.2, 0.2, 0.4, 0.55));
    assert_eq!(resize_rect(start, N, 0.0, -0.05), r(0.2, 0.15, 0.4, 0.45));
    assert_eq!(resize_rect(start, Nw, 0.1, 0.1), r(0.3, 0.3, 0.3, 0.3));
    assert_eq!(resize_rect(start, Se, -0.1, -0.1), r(0.2, 0.2, 0.3, 0.3));
    assert_eq!(resize_rect(start, Ne, 0.1, -0.1), r(0.2, 0.1, 0.5, 0.5));
    assert_eq!(resize_rect(start, Sw, -0.1, 0.1), r(0.1, 0.2, 0.5, 0.5));
  }

  #[test]
  fn rects_resize_stops_at_min_size_and_stage_edges() {
    use ResizeHandle::*;
    let start = r(0.2, 0.2, 0.4, 0.4);
    assert_eq!(resize_rect(start, W, 0.9, 0.0), r(0.56, 0.2, 0.04, 0.4));
    assert_eq!(resize_rect(start, N, 0.0, 0.9), r(0.2, 0.56, 0.4, 0.04));
    assert_eq!(resize_rect(start, E, -0.9, 0.0), r(0.2, 0.2, 0.04, 0.4));
    assert_eq!(resize_rect(start, S, 0.0, -0.9), r(0.2, 0.2, 0.4, 0.04));
    assert_eq!(resize_rect(start, Nw, 0.9, 0.9), r(0.56, 0.56, 0.04, 0.04));
    assert_eq!(resize_rect(start, Nw, -0.9, -0.9), r(0.0, 0.0, 0.6, 0.6));
    assert_eq!(resize_rect(start, Ne, 0.9, 0.9), r(0.2, 0.56, 0.8, 0.04));
    assert_eq!(resize_rect(start, Se, 0.9, 0.9), r(0.2, 0.2, 0.8, 0.8));
    assert_eq!(resize_rect(start, Sw, 0.9, 0.9), r(0.56, 0.2, 0.04, 0.8));
    assert_eq!(resize_rect(start, Sw, -0.9, -0.9), r(0.0, 0.2, 0.6, 0.04));
  }

  #[test]
  fn layout_snap_centre_safe_area_siblings_and_quarters() {
    use SnapGuideKind::*;
    let s = snap(r(0.256, 0.2, 0.5, 0.2), &[], opts(5.0, 0.015));
    assert_eq!(s.rect.x, 0.25);
    assert!(s.guides.contains(&v(0.5, Center)));

    let s = snap(r(0.056, 0.044, 0.3, 0.2), &[], opts(5.0, 0.015));
    assert_eq!(s.rect.x, 0.05);
    assert_eq!(s.rect.y, 0.05);
    assert!(s.guides.contains(&v(0.05, SafeArea)));
    assert!(s.guides.contains(&h(0.05, SafeArea)));

    let sibling = r(0.12, 0.7, 0.4, 0.15);
    let s = snap(
      r(0.128, 0.2, 0.3, 0.15),
      &[sibling],
      SnapOptions {
        threshold: Some(0.015),
        ..Default::default()
      },
    );
    assert_eq!(s.rect.x, 0.12);
    assert!(s.guides.contains(&v(0.12, Element)));

    let s = snap(
      r(0.256, 0.2, 0.5, 0.2),
      &[],
      SnapOptions {
        enabled: Some(false),
        ..Default::default()
      },
    );
    assert_eq!(s.rect.x, 0.256);
    assert!(s.guides.is_empty());

    let s = snap(r(0.015, 0.056, 0.4, 0.4), &[], SnapOptions::default());
    assert_eq!(s.rect.x, 0.0);
    assert_eq!(s.rect.y, 0.05);
    assert!(s.guides.contains(&v(0.0, Edge)));
    assert!(s.guides.contains(&h(0.25, Quarter)));
  }

  #[test]
  fn layout_snap_exact_guides_and_zero_threshold() {
    use SnapGuideKind::*;
    let s = snap(r(0.1, 0.1, 0.3, 0.3), &[], SnapOptions::default());
    assert_eq!(s.rect, r(0.1, 0.1, 0.3, 0.3));
    assert_eq!(s.guides, vec![v(0.25, Quarter), h(0.25, Quarter)]);

    let sibling = r(0.1, 0.5, 0.4, 0.3);
    let s = snap(r(0.3, 0.62, 0.2, 0.1), &[sibling], SnapOptions::default());
    assert_eq!(s.rect, r(0.3, 0.6, 0.2, 0.1));
    assert_eq!(s.guides, vec![v(0.3, Element), h(0.65, Element)]);

    let s = snap(
      r(0.256, 0.2, 0.5, 0.2),
      &[],
      SnapOptions {
        threshold: Some(0.0),
        ..Default::default()
      },
    );
    assert_eq!(s.rect, r(0.256, 0.2, 0.5, 0.2));
    assert!(s.guides.is_empty());
  }

  #[test]
  fn layout_snap_resize_moves_only_the_handle_edges() {
    use SnapGuideKind::*;
    let s = snap(r(0.2, 0.2, 0.545, 0.4), &[], resizing(ResizeHandle::E));
    assert_eq!(s.rect, r(0.2, 0.2, 0.55, 0.4));
    assert_eq!(s.guides, vec![v(0.75, Quarter)]);

    let s = snap(r(0.255, 0.745, 0.3, 0.2), &[], resizing(ResizeHandle::Nw));
    assert_eq!(s.rect, r(0.25, 0.75, 0.305, 0.195));
    assert_eq!(s.guides, vec![v(0.25, Quarter), h(0.75, Quarter)]);

    let s = snap(r(0.49, 0.5, 0.04, 0.04), &[], resizing(ResizeHandle::W));
    assert_eq!(s.rect, r(0.49, 0.5, 0.04, 0.04));
    assert!(s.guides.is_empty());

    let s = snap(r(0.1, 0.1, 0.3, 0.39), &[], resizing(ResizeHandle::S));
    assert_eq!(s.rect, r(0.1, 0.1, 0.3, 0.4));
    assert_eq!(s.guides, vec![h(0.5, Center)]);

    let s = snap(
      r(0.256, 0.2, 0.5, 0.2),
      &[],
      SnapOptions {
        mode: Some(SnapMode::Resize),
        handle: None,
        ..Default::default()
      },
    );
    assert_eq!(s.rect, r(0.25, 0.2, 0.5, 0.2));
    assert_eq!(s.guides, vec![v(0.5, Center)]);
  }

  #[test]
  fn layout_align_inside_the_safe_area() {
    let rect = r(0.2, 0.2, 0.4, 0.2);
    assert_eq!(align_rect(rect, AlignAction::Left, 5.0).x, 0.05);
    assert_eq!(align_rect(rect, AlignAction::CenterH, 5.0).x, 0.3);
    assert_eq!(align_rect(rect, AlignAction::Right, 5.0).x, 0.55);
    assert_eq!(align_rect(rect, AlignAction::Top, 5.0).y, 0.05);
    assert_eq!(align_rect(rect, AlignAction::CenterV, 5.0).y, 0.4);
    assert_eq!(align_rect(rect, AlignAction::Bottom, 5.0).y, 0.75);

    assert_eq!(
      align_rect(rect, AlignAction::Left, 0.0),
      r(0.0, 0.2, 0.4, 0.2)
    );
    assert_eq!(
      align_rect(rect, AlignAction::Right, 0.0),
      r(0.6, 0.2, 0.4, 0.2)
    );
    assert_eq!(
      align_rect(rect, AlignAction::Bottom, 0.0),
      r(0.2, 0.8, 0.4, 0.2)
    );

    assert_eq!(
      align_rect(rect, AlignAction::Left, 15.0),
      r(0.15, 0.2, 0.4, 0.2)
    );
    assert_eq!(
      align_rect(rect, AlignAction::Right, 15.0),
      r(0.45, 0.2, 0.4, 0.2)
    );
    assert_eq!(
      align_rect(rect, AlignAction::Top, 15.0),
      r(0.2, 0.15, 0.4, 0.2)
    );
    assert_eq!(
      align_rect(rect, AlignAction::Bottom, 15.0),
      r(0.2, 0.65, 0.4, 0.2)
    );

    assert_eq!(
      align_rect(r(0.2, 0.2, 0.95, 0.2), AlignAction::Right, 10.0),
      r(0.0, 0.2, 0.95, 0.2)
    );
  }

  #[test]
  fn layout_zorder_moves_one_element_and_renumbers() {
    use ZOrderDirection::*;
    let els = layers(&[("a", 1.0), ("b", 2.0), ("c", 3.0)]);
    let cases = [
      ("a", Up, "b:1,a:2,c:3"),
      ("a", Down, "a:1,b:2,c:3"),
      ("a", Front, "b:1,c:2,a:3"),
      ("a", Back, "a:1,b:2,c:3"),
      ("b", Up, "a:1,c:2,b:3"),
      ("b", Down, "b:1,a:2,c:3"),
      ("b", Front, "a:1,c:2,b:3"),
      ("b", Back, "b:1,a:2,c:3"),
      ("c", Up, "a:1,b:2,c:3"),
      ("c", Down, "a:1,c:2,b:3"),
      ("c", Front, "a:1,b:2,c:3"),
      ("c", Back, "c:1,a:2,b:3"),
    ];
    for (id, dir, want) in cases {
      assert_eq!(
        stack(&reorder_element_z(&els, id, dir)),
        want,
        "{id} {dir:?}"
      );
    }
    assert_eq!(stack(&els), "a:1,b:2,c:3");
  }

  #[test]
  fn layout_zorder_unknown_id_keeps_z_and_sorts() {
    use ZOrderDirection::*;
    let els = layers(&[("a", 1.0), ("b", 2.0), ("c", 3.0)]);
    assert_eq!(stack(&reorder_element_z(&els, "zz", Up)), "a:1,b:2,c:3");

    let els = layers(&[("c", 3.0), ("a", 10.0), ("b", 0.5)]);
    assert_eq!(
      stack(&reorder_element_z(&els, "zz", Front)),
      "b:0.5,c:3,a:10"
    );
    assert_eq!(stack(&reorder_element_z(&els, "a", Up)), "b:1,c:2,a:3");

    let els = layers(&[("a", 1.0), ("b", 1.0), ("c", 1.0)]);
    assert_eq!(stack(&reorder_element_z(&els, "zz", Up)), "a:1,b:1,c:1");
    assert_eq!(stack(&reorder_element_z(&els, "a", Front)), "b:1,c:2,a:3");
  }
}
