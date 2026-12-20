//! ui::list_scroll -- Pure helpers for pick lists: centre-the-selection scroll offset, joined-run positions.
//! Layer: ui  Rank: 0 (std only; no Slint)
//! Invariant: the offset is clamped to 0..(content - view); a run position is `None` for an unselected row.

/// Position of a selected row inside a run of adjacent selected rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SelectionRunPosition {
  /// Selected row with no selected neighbour.
  Single,
  /// First row of a run.
  Start,
  /// Row inside a run.
  Mid,
  /// Last row of a run.
  End,
}

/// Scroll offset (px) that centres an item in its scroll view, never below 0 or above
/// `content_height - view_height` (0 when the content fits).
#[must_use]
pub fn center_scroll_top(
  item_top: f32,
  item_height: f32,
  view_height: f32,
  content_height: f32,
) -> f32 {
  let max_top = (content_height - view_height).max(0.0);
  let wanted = item_top - (view_height - item_height) / 2.0;
  wanted.max(0.0).min(max_top)
}

/// Classify each row of a selection mask as the start, middle, end or a lone row of its run;
/// `None` where the row is not selected.
#[must_use]
pub fn selection_run_positions(selected: &[bool]) -> Vec<Option<SelectionRunPosition>> {
  selected
    .iter()
    .enumerate()
    .map(|(idx, &is_on)| {
      if !is_on {
        return None;
      }
      let prev = idx > 0 && selected[idx - 1];
      let next = idx + 1 < selected.len() && selected[idx + 1];
      Some(match (prev, next) {
        (true, true) => SelectionRunPosition::Mid,
        (true, false) => SelectionRunPosition::End,
        (false, true) => SelectionRunPosition::Start,
        (false, false) => SelectionRunPosition::Single,
      })
    })
    .collect()
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
  use super::*;

  #[test]
  fn pick_scroll_centres_and_clamps() {
    assert!(center_scroll_top(100.0, 26.0, 132.0, 1000.0) == 47.0);
    assert!(center_scroll_top(10.0, 26.0, 132.0, 1000.0) == 0.0);
    assert!(center_scroll_top(980.0, 26.0, 132.0, 1000.0) == 868.0);
    assert!(center_scroll_top(20.0, 26.0, 132.0, 100.0) == 0.0);
  }

  #[test]
  fn pick_scroll_run_positions() {
    use SelectionRunPosition::{End, Mid, Single, Start};
    assert_eq!(
      selection_run_positions(&[false, true, true, true, false, true]),
      vec![None, Some(Start), Some(Mid), Some(End), None, Some(Single)]
    );
    assert_eq!(selection_run_positions(&[]), Vec::new());
    assert_eq!(
      selection_run_positions(&[true, true]),
      vec![Some(Start), Some(End)]
    );
    assert_eq!(selection_run_positions(&[true]), vec![Some(Single)]);
    assert_eq!(selection_run_positions(&[false, false]), vec![None, None]);
  }
}
