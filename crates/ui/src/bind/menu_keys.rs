//! ui::bind::menu_keys -- Finds the row the arrow keys or typed letters go to in a menu or select list.
//! Layer: ui  Rank: 4 (see `ui::bind`)
//! Invariant: separators and disabled rows are never chosen; at the end the row stays the same.

use slint::{ComponentHandle, Model};

use crate::{ControlWindow, MenuKeys, UiContextMenuItem, UiSubmenuItem};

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

/// `typed` with the character of `key`; the same text for keys that write nothing.
fn typed_text(typed: &str, key: &str) -> String {
  let mut chars = key.chars();
  let is_named = |c: char| c.is_control() || ('\u{E000}'..='\u{F8FF}').contains(&c); // Shift, arrows, F1 ...
  match (chars.next(), chars.next()) {
    (Some(c), None) if !is_named(c) => format!("{typed}{c}"),
    _ => typed.to_string(),
  }
}

/// The row that begins with the letters `typed`, looked for from the row `from` on; else `from`. A row that
/// cannot be chosen is `None`. One letter, also when repeated, goes on to the next row (Radix `getNextMatch`).
fn typed_row(labels: &[Option<String>], from: i32, typed: &str) -> i32 {
  let typed = typed.to_lowercase();
  let Some(first) = typed.chars().next() else {
    return from;
  };
  let is_one_letter = typed.chars().all(|c| c == first);
  let word = if is_one_letter {
    first.to_string()
  } else {
    typed
  };
  let current = usize::try_from(from).ok();
  let current = current.filter(|row| matches!(labels.get(*row), Some(Some(_))));
  let start = current.unwrap_or(0);
  let mut rows = (0..labels.len()).map(|step| (start + step) % labels.len());
  let found = rows.find(|row| {
    let begins = |label: &String| label.to_lowercase().starts_with(&word);
    let is_left_out = is_one_letter && Some(*row) == current;
    !is_left_out && labels[*row].as_ref().is_some_and(begins)
  });
  found
    .and_then(|row| i32::try_from(row).ok())
    .unwrap_or(from)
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
  keys.on_typed_text(|typed, key| typed_text(&typed, &key).into());
  keys.on_typed_row(|rows, from, typed| {
    let label = |item: UiContextMenuItem| {
      (!item.is_separator && !item.disabled).then(|| item.label.to_string())
    };
    typed_row(&rows.iter().map(label).collect::<Vec<_>>(), from, &typed)
  });
  keys.on_typed_sub_row(|rows, from, typed| {
    let label = |item: UiSubmenuItem| (!item.disabled).then(|| item.label.to_string());
    typed_row(&rows.iter().map(label).collect::<Vec<_>>(), from, &typed)
  });
  keys.on_typed_option(|options, from, typed| {
    let options = options.iter().map(|option| Some(option.to_string()));
    typed_row(&options.collect::<Vec<_>>(), from, &typed)
  });
  keys.on_row_top(|rows, row| {
    let above = rows.iter().take(usize::try_from(row).unwrap_or(0));
    let heights = above.map(|item| if item.is_separator { SEPARATOR } else { ROW });
    PADDING + heights.sum::<f32>()
  });
}

#[cfg(test)]
mod tests {
  use super::{next_row, typed_row, typed_text};

  #[test]
  fn next_row_skips_and_stops_at_the_ends() {
    let usable = |row: usize| matches!(row, 1 | 4);
    let next = |from, direction| next_row(6, from, direction, usable);
    assert_eq!((next(-1, 1), next(1, 1), next(4, 1)), (1, 4, 4));
    assert_eq!((next(6, -1), next(4, -1), next(1, -1)), (4, 1, 1));
    assert_eq!(next_row(3, -1, 1, |_| false), -1);
    assert_eq!(next_row(0, -1, 1, |_| true), -1);
  }

  #[test]
  fn only_characters_are_typed() {
    assert_eq!(typed_text("b", "R"), "bR");
    assert_eq!(typed_text("b", " "), "b ");
    assert_eq!(typed_text("", "\u{e9}"), "\u{e9}");
    for key in ["", "\n", "\t", "\u{10}", "\u{F700}", "\u{F704}"] {
      assert_eq!(typed_text("b", key), "b", "{key:?}");
    }
  }

  /// Radix `getNextMatch`.
  #[test]
  fn typed_letters_find_a_row_as_in_radix() {
    let labels = ["Copy", "Cut", "-", "Paste", "Clear All", "clear text"];
    let labels = labels.map(|label| (label != "-").then(|| label.to_string()));
    let find = |from, typed| typed_row(&labels, from, typed);
    assert_eq!(find(-1, "c"), 0);
    assert_eq!(find(0, "c"), 1, "one letter goes on");
    assert_eq!(find(1, "cc"), 4, "the same letter again too");
    assert_eq!(find(5, "ccc"), 0, "and round");
    assert_eq!(find(0, "cu"), 1);
    assert_eq!(find(1, "cu"), 1, "a longer word may stay");
    assert_eq!(find(0, "CLEAR T"), 5);
    assert_eq!(find(3, "x"), 3);
    assert_eq!(find(-1, "x"), -1);
    assert_eq!(find(3, "p"), 3, "the only one");
    assert_eq!(find(9, "p"), 3);
    assert_eq!(typed_row(&[], -1, "a"), -1);
    assert_eq!(typed_row(&[None], -1, "-"), -1);
  }
}
