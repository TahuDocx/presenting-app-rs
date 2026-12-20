# Card 051: output display pick, windowed 16:9 bounds and the close guard (core, pure)
Milestone: M7 (audience output window placement; expected vs unexpected close)
Tier: small
Size: large
Crate: presenting-core
Filter: displays::tests::display_
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\core\src\displays.rs (new)
File: C:\Users\yahuariel\Documents\Code\presenting-app-rs\crates\core\src\lib.rs

## Goal
`pick_output_display`, `compute_windowed_output_bounds` and `CloseGuard` give the same answers as
React's `displays.ts` and `close-guard.ts` (both pure, both in one Rust module).

## Read (React, read only, only these lines)
- C:\Users\yahuariel\Documents\Code\presenting-app\src\main\infra\displays.ts lines 8-54
- C:\Users\yahuariel\Documents\Code\presenting-app\src\main\infra\close-guard.ts lines 7-57
- C:\Users\yahuariel\Documents\Code\presenting-app\src\shared\types.ts lines 237-251
- C:\Users\yahuariel\Documents\Code\presenting-app\tests\main\infra\displays.test.ts lines 9-71
- C:\Users\yahuariel\Documents\Code\presenting-app\tests\main\infra\close-guard.test.ts lines 9-62

## Rust shape (copy signatures exactly)
    #[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
    pub struct ScreenRect { pub x: i32, pub y: i32, pub width: i32, pub height: i32 }

    #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
    #[serde(rename_all = "camelCase")]
    pub struct DisplayInfo { pub id: String, pub label: String, pub bounds: ScreenRect,
      pub work_area: ScreenRect, pub is_primary: bool }

    #[must_use] pub fn pick_output_display<'a>(displays: &'a [DisplayInfo],
      output_monitor: Option<&str>, excluded_ids: &[&str]) -> Option<&'a DisplayInfo>
    #[must_use] pub fn compute_windowed_output_bounds(work_area: ScreenRect, offset_px: i32) -> ScreenRect

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum WindowCloseAction { Prompt, Allow }
    #[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
    pub struct CloseGuard { expected_close: bool, programmatic_quit: bool, unexpected_exit: bool }
    impl CloseGuard {   // one method per React member, same names in snake_case
      #[must_use] pub fn handle_window_close(&self, renderer_alive: bool) -> WindowCloseAction
      pub fn confirm_expected_close(&mut self)
      pub fn mark_programmatic_quit(&mut self)
      pub fn mark_unexpected_exit(&mut self)
      #[must_use] pub fn is_expected_close(&self) -> bool
      #[must_use] pub fn should_clear_recovery_on_exit(&self) -> bool
      #[must_use] pub fn should_run_auto_backup_on_exit(&self) -> bool
      #[must_use] pub fn should_ignore_recovery_save(&self) -> bool
    }

## Tests
Write first, at the end of displays.rs, `#[cfg(test)] mod tests` with
`#[allow(clippy::unwrap_used, clippy::expect_used)]`. Helper `display(id, is_primary, x)` like
React lines 9-18 (bounds `{x, 0, 1920, 1080}`, work area height 1040, label `Display <id>`);
`PRIMARY = display("1", true, 0)`, `PROJECTOR = ("2", false, 1920)`, `STREAM = ("3", false, 3840)`.
Compare picks by `id` (`.map(|d| d.id.as_str())`).
- `display_pick_cases` (React lines 24-49): [P,PR,S] None [] -> `2`; [P,PR,S] `3` [] -> `3`;
  [P,PR] `3` [] -> `2`; [P] None [] -> None; [P,PR] `1` [] -> None; [P,PR,S] None [`2`] -> `3`;
  [P,PR] None [`2`] -> None; [P,PR,S] None [`2`,`3`] -> None; [P,PR,S] `2` [`2`] -> `2`.
- `display_windowed_bounds` (React lines 52-71): `{0,0,1920,1040}` offset 0 -> `{480,250,960,540}`;
  offset 36 -> `{516,286,960,540}`; `{100,20,1000,600}` offset 0 -> `{300,151,600,338}`;
  `{0,0,1920,1040}` offset 5000 -> `{960,500,960,540}` (clamped to max).
- `display_close_guard_confirm` (close-guard test lines 9-28), `display_close_guard_crash_and_os`
  (lines 30-45), `display_close_guard_programmatic` (lines 47-61): the same calls and expected
  bools, `Prompt`/`Allow` for `'prompt'`/`'allow'`, `CloseGuard::default()` for `createCloseGuard()`.
- `display_info_serializes_camel_case`: `serde_json::to_value(display("1", true, 0))` has keys
  `workArea` and `isPrimary`.
Vectors verified: React displays.test.ts 6 passed, close-guard.test.ts 3 passed (vitest) 2026-12-20;
offset 5000 case by hand from React lines 46-49 (`max_x = 0 + 1920 - 960`, `max_y = 1040 - 540`).

## Port notes
- `pick_output_display`: if `output_monitor` is `Some(id)` and a display has that id: return
  `None` if it is primary, else it. Otherwise the first non-primary display whose id is not in
  `excluded_ids`.
- Bounds: `width = min(960, round(work.width * 0.6))`, `height = round(width * 9 / 16)`,
  centered then offset and clamped exactly as React lines 39-53. JS `Math.round` rounds .5 up:
  use `(v as f64 + 0.5).floor()` for possibly-negative halves, or `f64::round` (same for
  positives; all test values are positive).
- `handle_window_close`: `Allow` if any flag is set or `!renderer_alive`, else `Prompt`. The four
  `should_*`/`is_*` methods all return `expected_close`.

## Edits outside the new code
- crates\core\src\lib.rs: add `pub mod displays;` after `pub mod content;`.

## Out of scope
- Real monitors, winit windows (card 107/121).
