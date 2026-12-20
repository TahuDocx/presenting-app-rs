//! core::service_plan -- Pure Service Plan list helpers: insert, reorder, move, next presentable item.
//! Layer: core  Rank: 2 (imports core::service)
//! Invariant: helpers never mutate their input; operator-only `note` rows are never presentable.

use crate::service::{ServiceItem, ServiceItemKind};

/// Direction for moving a Service Plan row by one position.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoveDirection {
  /// One row toward the start.
  Up,
  /// One row toward the end.
  Down,
}

/// Return a copy of `items` with `item` inserted at `insert_index`.
/// `None`, or an index at or past the end, appends instead.
#[must_use]
pub fn insert_service_item_at(
  items: &[ServiceItem],
  item: ServiceItem,
  insert_index: Option<usize>,
) -> Vec<ServiceItem> {
  let mut out = items.to_vec();
  match insert_index {
    Some(index) if index < items.len() => out.insert(index, item),
    _ => out.push(item),
  }
  out
}

/// `"svc-"` followed by the first 8 characters of `uuid` (the caller supplies a random UUID).
#[must_use]
pub fn service_item_id_from_uuid(uuid: &str) -> String {
  let prefix: String = uuid.chars().take(8).collect();
  format!("svc-{prefix}")
}

/// Return a copy of `items` with the row at `from_index` moved to `to_index`.
/// Either index out of range, or equal indexes, return an unchanged copy.
#[must_use]
pub fn reorder_list<T: Clone>(items: &[T], from_index: isize, to_index: isize) -> Vec<T> {
  let len = items.len();
  let from = usize::try_from(from_index).ok().filter(|&i| i < len);
  let to = usize::try_from(to_index).ok().filter(|&i| i < len);
  match (from, to) {
    (Some(from), Some(to)) if from != to => {
      let mut out = items.to_vec();
      let moved = out.remove(from);
      out.insert(to, moved);
      out
    }
    _ => items.to_vec(),
  }
}

/// Move the row with `item_id` one position `direction`; an unknown id or a move past either end
/// returns an unchanged copy.
#[must_use]
pub fn move_service_item_in_list(
  items: &[ServiceItem],
  item_id: &str,
  direction: MoveDirection,
) -> Vec<ServiceItem> {
  let Some(index) = items.iter().position(|item| item.id == item_id) else {
    return items.to_vec();
  };
  let Ok(from) = isize::try_from(index) else {
    return items.to_vec();
  };
  let to = match direction {
    MoveDirection::Up => from - 1,
    MoveDirection::Down => from + 1,
  };
  reorder_list(items, from, to)
}

/// The first row after `current_item_id` that is not a `note`; `None` when there is none.
/// `None`, an empty id, or an unknown id starts at the first row.
#[must_use]
pub fn find_next_presentable_service_item<'a>(
  items: &'a [ServiceItem],
  current_item_id: Option<&str>,
) -> Option<&'a ServiceItem> {
  let start = match current_item_id {
    Some(id) if !id.is_empty() => items
      .iter()
      .position(|item| item.id == id)
      .map_or(0, |position| position + 1),
    _ => 0,
  };
  items
    .iter()
    .skip(start)
    .find(|item| item.kind != ServiceItemKind::Note)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
  use super::*;

  fn item(id: &str, kind: ServiceItemKind) -> ServiceItem {
    ServiceItem {
      id: id.to_string(),
      kind,
      title: id.to_uppercase(),
      ..ServiceItem::default()
    }
  }

  /// Rows a (song), b (note), c (verse), d (note).
  fn items() -> Vec<ServiceItem> {
    vec![
      item("a", ServiceItemKind::Song),
      item("b", ServiceItemKind::Note),
      item("c", ServiceItemKind::Verse),
      item("d", ServiceItemKind::Note),
    ]
  }

  fn ids(list: &[ServiceItem]) -> String {
    list
      .iter()
      .map(|i| i.id.as_str())
      .collect::<Vec<_>>()
      .join(",")
  }

  fn x() -> ServiceItem {
    item("x", ServiceItemKind::Media)
  }

  #[test]
  fn insert_at_index_or_append() {
    let base = items();
    assert_eq!(ids(&insert_service_item_at(&base, x(), None)), "a,b,c,d,x");
    assert_eq!(
      ids(&insert_service_item_at(&base, x(), Some(0))),
      "x,a,b,c,d"
    );
    assert_eq!(
      ids(&insert_service_item_at(&base, x(), Some(1))),
      "a,x,b,c,d"
    );
    assert_eq!(
      ids(&insert_service_item_at(&base, x(), Some(3))),
      "a,b,c,x,d"
    );
    assert_eq!(
      ids(&insert_service_item_at(&base, x(), Some(4))),
      "a,b,c,d,x"
    );
    assert_eq!(
      ids(&insert_service_item_at(&base, x(), Some(5))),
      "a,b,c,d,x"
    );
    assert_eq!(ids(&insert_service_item_at(&[], x(), Some(0))), "x");
    assert_eq!(ids(&base), "a,b,c,d");
  }

  #[test]
  fn reorder_list_moves_one_row_and_ignores_bad_indexes() {
    let base = vec!["a", "b", "c", "d"];
    let join = |v: Vec<&str>| v.join(",");
    assert_eq!(join(reorder_list(&base, 0, 2)), "b,c,a,d");
    assert_eq!(join(reorder_list(&base, 2, 0)), "c,a,b,d");
    assert_eq!(join(reorder_list(&base, 1, 1)), "a,b,c,d");
    assert_eq!(join(reorder_list(&base, -1, 1)), "a,b,c,d");
    assert_eq!(join(reorder_list(&base, 0, 4)), "a,b,c,d");
    assert_eq!(join(reorder_list(&base, 3, 0)), "d,a,b,c");
    assert_eq!(join(reorder_list(&base, 0, 3)), "b,c,d,a");
    assert_eq!(join(reorder_list(&base, 4, 0)), "a,b,c,d");
    assert_eq!(join(base), "a,b,c,d");
  }

  #[test]
  fn move_item_one_step_up_or_down() {
    let base = items();
    assert_eq!(
      ids(&move_service_item_in_list(&base, "b", MoveDirection::Up)),
      "b,a,c,d"
    );
    assert_eq!(
      ids(&move_service_item_in_list(&base, "b", MoveDirection::Down)),
      "a,c,b,d"
    );
    assert_eq!(
      ids(&move_service_item_in_list(&base, "a", MoveDirection::Up)),
      "a,b,c,d"
    );
    assert_eq!(
      ids(&move_service_item_in_list(&base, "d", MoveDirection::Down)),
      "a,b,c,d"
    );
    assert_eq!(
      ids(&move_service_item_in_list(&base, "zz", MoveDirection::Up)),
      "a,b,c,d"
    );
  }

  #[test]
  fn next_presentable_skips_notes() {
    let base = items();
    let next = |current: Option<&str>| {
      find_next_presentable_service_item(&base, current).map(|i| i.id.clone())
    };
    assert_eq!(next(None), Some("a".to_string()));
    assert_eq!(next(Some("a")), Some("c".to_string()));
    assert_eq!(next(Some("b")), Some("c".to_string()));
    assert_eq!(next(Some("c")), None);
    assert_eq!(next(Some("d")), None);
    assert_eq!(next(Some("zz")), Some("a".to_string()));
    assert_eq!(next(Some("")), Some("a".to_string()));

    let only_notes = vec![
      item("n1", ServiceItemKind::Note),
      item("n2", ServiceItemKind::Note),
    ];
    assert!(find_next_presentable_service_item(&only_notes, None).is_none());
    let empty: Vec<ServiceItem> = Vec::new();
    assert!(find_next_presentable_service_item(&empty, None).is_none());
  }

  #[test]
  fn id_from_uuid_takes_first_eight_characters() {
    assert_eq!(
      service_item_id_from_uuid("0123abcd-ef01-4234-8567-89abcdef0123"),
      "svc-0123abcd"
    );
    assert_eq!(service_item_id_from_uuid("abc"), "svc-abc");
  }
}
