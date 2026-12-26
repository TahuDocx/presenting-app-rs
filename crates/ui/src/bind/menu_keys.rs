//! ui::bind::menu_keys -- Finds the row the arrow keys go to in a menu.
//! Layer: ui  Rank: 4 (see `ui::bind`)
//! Invariant: separators and disabled rows are never chosen; at the end the row stays the same.

use slint::{ComponentHandle, Model};

use crate::{ControlWindow, MenuKeys};

/// Height of a separator and of every other row in a menu, and the space above the first one.
const SEPARATOR: f32 = 9.0;
const ROW: f32 = 28.0;
const PADDING: f32 = 5.0;

/// The next usable row from `from` in `direction`, else `from`; -1 when `from` is outside the menu.
fn next_row(count: usize, from: i32, direction: i32, is_usable: impl Fn(usize) -> bool) -> i32 {
  let count = i32::try_from(count).unwrap_or(i32::MAX);
  let mut row = from + direction.signum();
  while (0..count).contains(&row) && direction != 0 {
    if usize::try_from(row).is_ok_and(&is_usable) {
      return row;
    }
    row += direction.signum();
  }
  if (0..count).contains(&from) { from } else { -1 }
}

/// Answer the questions of the menus.
pub(super) fn wire(window: &ControlWindow) {
  let keys = window.global::<MenuKeys>();
  keys.on_next_row(|rows, from, direction| {
    next_row(rows.row_count(), from, direction, |row| {
      let item = rows.row_data(row);
      item.is_some_and(|item| !item.is_separator && !item.disabled)
    })
  });
  keys.on_next_sub_row(|rows, from, direction| {
    next_row(rows.row_count(), from, direction, |row| {
      rows.row_data(row).is_some_and(|item| !item.disabled)
    })
  });
  keys.on_row_top(|rows, row| {
    let above = rows.iter().take(usize::try_from(row).unwrap_or(0));
    let heights = above.map(|item| if item.is_separator { SEPARATOR } else { ROW });
    PADDING + heights.sum::<f32>()
  });
}

#[cfg(test)]
mod tests {
  use super::next_row;

  #[test]
  fn next_row_skips_and_stops_at_the_ends() {
    let usable = |row: usize| matches!(row, 1 | 4);
    let next = |from, direction| next_row(6, from, direction, usable);
    assert_eq!((next(-1, 1), next(1, 1), next(4, 1)), (1, 4, 4));
    assert_eq!((next(6, -1), next(4, -1), next(1, -1)), (4, 1, 1));
    assert_eq!(next_row(3, -1, 1, |_| false), -1);
    assert_eq!(next_row(0, -1, 1, |_| true), -1);
  }
}
