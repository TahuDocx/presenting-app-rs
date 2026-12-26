//! core::drag -- Where a dragged item lands in a list (React `applyServiceDrop`).
//! Layer: core  Rank: 1 (pure index math)

/// Index a new item gets when it is dropped on the top or bottom half (`after`) of `row`; without a
/// row (`None`) it goes to the end.
#[must_use]
pub fn insert_index(row: Option<usize>, after: bool) -> Option<usize> {
  row.map(|row| row + usize::from(after))
}

/// Final index of item `from` when it is dropped at `insert` (see `insert_index`) in its own list
/// of `len` items. The same as `from` when the drop changes nothing.
#[must_use]
pub fn moved_to(from: usize, insert: Option<usize>, len: usize) -> usize {
  let insert = insert.unwrap_or(len);
  // Taking the item out moves everything below it up by one.
  let landed = insert - usize::from(from < insert);
  landed.min(len.saturating_sub(1))
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn new_items_go_before_or_after_the_row() {
    assert_eq!(insert_index(Some(2), false), Some(2));
    assert_eq!(insert_index(Some(2), true), Some(3));
    assert_eq!(insert_index(None, true), None);
  }

  /// Expected values: React's formula, run in node.
  #[test]
  fn moved_items_land_where_react_puts_them() {
    let cases = [
      ((0, Some(2), false, 4), 1),
      ((0, Some(2), true, 4), 2),
      ((3, Some(0), false, 4), 0),
      ((3, Some(0), true, 4), 1),
      ((1, Some(1), false, 4), 1),
      ((1, Some(1), true, 4), 1),
      ((1, Some(0), true, 4), 1),
      ((1, Some(2), false, 4), 1),
      ((2, None, false, 4), 3),
      ((3, None, false, 4), 3),
      ((0, Some(3), true, 4), 3),
      ((0, Some(0), true, 1), 0),
    ];
    for ((from, row, after, len), expected) in cases {
      let landed = moved_to(from, insert_index(row, after), len);
      assert_eq!(landed, expected, "{from} on {row:?} after={after}");
    }
    assert_eq!(moved_to(0, None, 0), 0, "an empty list");
  }
}
