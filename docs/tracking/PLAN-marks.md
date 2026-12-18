# Plan: side-by-side marks 1-33 (React and Rust)

Date: 2026-12-15 · Status: complete (Steps 1–12 implemented and verified).

## Goal

Both apps match the marks in [MARKS.md](../compare/2026-12-15/side-by-side-marked/MARKS.md).

## Done when

- Every mark visible in re-captured side-by-side shots, or listed as open with the reason.
- React: `typecheck`, `lint`, `check:deps`, `test`, `test:e2e` pass.
- Rust: `fmt --check`, `clippy -D warnings`, `test --workspace` pass.

## Constraints

- No commit until the user says "done". Keep the uncommitted UI-port work in presenting-app-rs.
- TDD for pure logic. 2-space indent. Rust port stays mock-data only, except mark 32 saving.

## Decisions

- Timer names: optional `timerNames: {timerId: name}` in `settings.library.json`, same key in both
  apps. Name is trimmed, max 40 characters; empty removes the override (default name returns).
- Rust mock timer ids become React's: `timer-countdown`, `timer-countdown-to`, `timer-elapsed`,
  `timer-clock`.
- Rust `ui` crate does no disk IO: it raises `timer-renamed`, `app` saves through `infra::config`.
- Rust right-click menus take React's item list; items with no mock behaviour close the menu.

## Steps

- [x] 1. React: timer rename, saved (32). `shared/timer-names.ts` + test, `shared/types.ts`,
  `control-store.ts`, `TimersTab.tsx`, `TimersTab` test.
- [x] 2. Rust: timer rename, saved (32). `core` (`timer_names`, sanitizer + tests),
  `ui` (`bin_timers.slint`, `control.rs`), `app/src/lib.rs`, tests.
- [x] 3. React: Timers tab Quick Presets (31); remove Stage countdown bar (26). e2e updated.
- [x] 4. Rust: presets (31), remove countdown bar (26), timer row controls as React (33).
- [x] 5. React: copy Rust look (4, 5, 6, 7, 8, 11, 12, 20, 23, 25). CSS and small TSX.
- [x] 6. React: Slides header (9), Default For dropdown (15), align icons (17), Apply to Live
  Output (21).
- [x] 7. Rust: title bar, service header, preview (1, 2, 3).
- [x] 8. Rust: Slides header and grid sizing (9, 10), metadata button (12), overlays (13),
  toasts (24).
- [x] 9. Rust: all right-click menus (14). Table in MARKS.md.
- [x] 10. Rust: template editor (15, 16, 17, 18, 19, 27, 28, 29, 30).
- [x] 11. Rust: stage canvas (22).
- [x] 12. Re-capture both apps, compare, update trackers of both repos.

Check after each step: that app's unit tests and type/lint (or clippy) pass.
Model: this session, inline (no subagents). Depends: 4 on 2; 12 on all.

## Stop and ask if

A mark needs a new dependency, or a file changed on disk since it was read.
