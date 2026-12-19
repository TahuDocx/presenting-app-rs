# Card 030: Service Plan list helpers
Milestone: M5 (Service Plan: add, reorder, move, advance to next presentable row)
Tier: small
Size: large
Crate: presenting-core
Filter: service_plan::tests::
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\core\src\service_plan.rs (new)
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\core\src\lib.rs

Needs card 150 done (`core::service::{ServiceItem, ServiceItemKind}`).

## Goal

`insert_service_item_at`, `reorder_list`, `move_service_item_in_list`, `find_next_presentable_service_item`
and an id builder behave exactly like the React helpers (immutable, notes skipped when advancing).

## Read (React, read only, only these lines)

- C:\Users\yahuariel\Documents\Code\presenting-app\src\renderer\model\data\playlists.ts lines 99-116: `insertServiceItemAt`
- C:\Users\yahuariel\Documents\Code\presenting-app\src\renderer\model\data\playlists.ts lines 139-204: `createServiceItemId`, `reorderList`, `moveServiceItemInList`, `findNextPresentableServiceItem`

There is no React test file for these; the test values below were computed from the real functions.

## Rust shape (copy exactly; you write only the function bodies)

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
    ) -> Vec<ServiceItem>

    /// `"svc-"` followed by the first 8 characters of `uuid` (the caller supplies a random UUID).
    #[must_use]
    pub fn service_item_id_from_uuid(uuid: &str) -> String

    /// Return a copy of `items` with the row at `from_index` moved to `to_index`.
    /// Either index out of range, or equal indexes, return an unchanged copy.
    #[must_use]
    pub fn reorder_list<T: Clone>(items: &[T], from_index: isize, to_index: isize) -> Vec<T>

    /// Move the row with `item_id` one position `direction`; an unknown id or a move past either end
    /// returns an unchanged copy.
    #[must_use]
    pub fn move_service_item_in_list(
      items: &[ServiceItem],
      item_id: &str,
      direction: MoveDirection,
    ) -> Vec<ServiceItem>

    /// The first row after `current_item_id` that is not a `note`; `None` when there is none.
    /// `None`, an empty id, or an unknown id starts at the first row.
    #[must_use]
    pub fn find_next_presentable_service_item<'a>(
      items: &'a [ServiceItem],
      current_item_id: Option<&str>,
    ) -> Option<&'a ServiceItem>

## Tests

Write first, in `service_plan.rs`, inside `#[cfg(test)] mod tests` with
`#[allow(clippy::unwrap_used, clippy::expect_used)]` and `use super::*;`. Helpers in the test module:

    fn item(id: &str, kind: ServiceItemKind) -> ServiceItem {
      ServiceItem { id: id.to_string(), kind, title: id.to_uppercase(), ..ServiceItem::default() }
    }
    /// Rows a (song), b (note), c (verse), d (note).
    fn items() -> Vec<ServiceItem>   // item("a", Song), item("b", Note), item("c", Verse), item("d", Note)
    fn ids(list: &[ServiceItem]) -> String   // ids joined with ","
    fn x() -> ServiceItem            // item("x", ServiceItemKind::Media)

- `insert_at_index_or_append`, on `items()`, result ids: `None` -> `"a,b,c,d,x"`; `Some(0)` -> `"x,a,b,c,d"`;
  `Some(1)` -> `"a,x,b,c,d"`; `Some(3)` -> `"a,b,c,x,d"`; `Some(4)` -> `"a,b,c,d,x"`; `Some(5)` -> `"a,b,c,d,x"`;
  empty list with `Some(0)` -> `"x"`; the input list still has ids `"a,b,c,d"`
- `reorder_list_moves_one_row_and_ignores_bad_indexes`, on strings `["a","b","c","d"]`, (from, to) -> joined:
  (0,2) `"b,c,a,d"`; (2,0) `"c,a,b,d"`; (1,1) `"a,b,c,d"`; (-1,1) `"a,b,c,d"`; (0,4) `"a,b,c,d"`;
  (3,0) `"d,a,b,c"`; (0,3) `"b,c,d,a"`; (4,0) `"a,b,c,d"`; the input is unchanged
- `move_item_one_step_up_or_down`, on `items()`: (`"b"`, Up) `"b,a,c,d"`; (`"b"`, Down) `"a,c,b,d"`;
  (`"a"`, Up) `"a,b,c,d"`; (`"d"`, Down) `"a,b,c,d"`; (`"zz"`, Up) `"a,b,c,d"`
- `next_presentable_skips_notes`, on `items()`, current id -> id of the result: `None` -> `Some("a")`;
  `Some("a")` -> `Some("c")`; `Some("b")` -> `Some("c")`; `Some("c")` -> `None`; `Some("d")` -> `None`;
  `Some("zz")` -> `Some("a")`; `Some("")` -> `Some("a")`. Two note rows with `None` -> `None`; empty list -> `None`
- `id_from_uuid_takes_first_eight_characters`: `"0123abcd-ef01-4234-8567-89abcdef0123"` -> `"svc-0123abcd"`; `"abc"` -> `"svc-abc"`

Vectors verified: `playlists.ts` bundled with esbuild
(`node.exe node_modules/esbuild/bin/esbuild src/renderer/model/data/playlists.ts --bundle --platform=node --format=cjs --outfile=<scratch>.js`)
and each function called on the same rows with node 26, 2026-12-18; reference Rust bodies gave 0 mismatches.
Dry run: shapes + tests compile (cargo test --no-run), 2026-12-18.

## Port notes

- `Number.isInteger(i)` and `i < 0` checks vanish: the Rust index is `Option<usize>`; only `None` or `>= len` appends.
- JS `current_item_id ? ... : 0` treats `""` like `null`: `Some("")` starts at row 0.
- `findIndex(...) + 1` with no match (-1) starts at row 0, so an unknown id starts at the first row.
- `splice(from, 1)` then `splice(to, 0, moved)` -> `remove(from)` then `insert(to, moved)` on a cloned `Vec`.
- Clone the inputs (`to_vec()`); never mutate a slice parameter.
- Random id: React uses `crypto.randomUUID()`; here only the pure part is ported, so no `rand`/`uuid` crate.

## Edits outside the new code

- `C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\core\src\lib.rs`: add `pub mod service_plan;` keeping the `pub mod` lines in alphabetical order.

## Out of scope

- Drag-and-drop payload helpers and the IPC wrappers in `playlists.ts`, Cargo.toml.
