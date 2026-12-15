# STATUS.md

> Entries dated 2026-12-15 or earlier may name `design/` or FigCraft. That folder was removed on 2026-12-15; the UI reference is now `../presenting-app`.

Milestone progress log for **`presenting-app-rs`**. Append a done-summary per landed milestone and keep the `Next` pointer current.
- Stack selection gate: [STACK_COMPARISON.md](../specs/STACK_COMPARISON.md)
- Authoritative spec: [PLAN.md](../specs/PLAN.md)
- Design reference: implemented [`../presenting-app`](../../../presenting-app) React app, see [DESIGN.md §1](../specs/DESIGN.md#1-source-of-truth-the-presenting-app-react-app)
- Test tracker: [TEST_CASES.md](TEST_CASES.md)

## Next: M0 manual checks (`M0-1`..`M0-4`) → M0.1 stage renderer

- `M0-1`, `M0-2` signed off 2026-12-15. `M0-3`, `M0-4` fixed and re-checked PASS 2026-12-15. All M0 manual checks signed off.
- `M0.1` remainder: `crates/stage` `wgpu` compositor (Slint `unstable-wgpu-30` texture import), `OutputState` broadcast hub, dev harness. Pure types/diff/D21–D23 already done.
- Known M0 gaps: titlebar window drag not wired (TODO in `crates/app/src/lib.rs`); context-menu items are no-ops; `infra::config` uses a private migrator instead of `core::migrate`.

## Done

- **M0 — Rust Workspace Scaffold & Native Desktop Chrome + M0.1 pure core (2026-12-15)** — automated gates green, `[manual]` pending ([PLAN-m0.md](PLAN-m0.md)):
  - Stack locked: Slint 1.19.1 `renderer-skia` + `unstable-wgpu-30` + `backend-winit`; video backend deferred to `M5`.
  - `crates/core`: `AppError`, full `OutputState` contract (camelCase parity), `migrate_json`, `output_diff` + D21/D22/D23, Machine/Library settings types.
  - `crates/infra`: two-phase `DataPaths` (`PRESENTING_APP_USER_DATA` override), atomic JSON + self-write map, size-rotating log (`Application started`), settings load/save, `rusqlite` FTS5 diacritic folding.
  - `crates/ui`: frameless dark `ControlWindow` (36px titlebar, 6 menubar labels, min/max/close), shortcut router, app-drawn dark context menu.
  - `crates/app`: startup, single-instance lock + loopback focus handoff, E2E status hook; 5 E2E checks mirrored from `presenting-app` `m0-lockdown.spec.ts`.
  - Gates: 79 tests, fmt, clippy `-D warnings` all green.

- **Native Rust Docs Adaptation & Stack Comparison (2026-12-06)** — Duplicated documentation and offline FigCraft design assets from `./presenting-app` into `./presenting-app-rs` with `M0` intentionally unscaffolded until UI/video stack selection:
  - Wrote [STACK_COMPARISON.md](../specs/STACK_COMPARISON.md) evaluating Slint (`wgpu` + Skia), Iced (`wgpu`), GPUI + `gpui-component`, egui, Qt 6 + `cxx-qt`, and Tauri 2 against `presenting-app-rs` `M0`–`M44` requirements.
  - Distilled `D1`–`D23` and FigCraft design-review takeaways into [DECISIONS.md](../history/DECISIONS.md) (keeping 100% JSON/disk compatibility with `./presenting-app`).
  - Adapted [AGENTS.md](../../AGENTS.md), [CLAUDE.md](../../CLAUDE.md), [README.md](../../README.md), [PLAN.md](../specs/PLAN.md), [PHASES.md](../specs/PHASES.md), [DESIGN.md](../specs/DESIGN.md), [CONVENTION.md](../specs/CONVENTION.md), [DEPENDENCIES.md](../specs/DEPENDENCIES.md), [PRODUCT.md](../specs/PRODUCT.md), [STATUS.md](STATUS.md), [TEST_CASES.md](TEST_CASES.md), and [WORKLOG.md](WORKLOG.md) to a Cargo workspace + shared `wgpu` 1920×1080 stage architecture.

- **FigCraft Offline Design System Carried Over (`design/presenting-app.figcraft`)** — 4 pages (**4,309 nodes**, **152 variables**, **22 primitive component sets** across Dark/Light parity + `display/*` isolation):
  - `01 Tokens & Typography`: `Primitives`, `Theme`, `Scale`, and `Typography` collections.
  - `02 Primitives`: all 22 UI component sets (`ContextMenu`, `Menubar`, inputs, overlays, buttons).
  - `03 Workspace Panels`: modular `PanelRegistry` frames (`TitleBar`, `LibraryPanel`, `ServicePanel`, `SlidesGrid`/`SlidesList`/`QuickSlideBar`, `PreviewPanel` + `Inspector`, `BottomBin` tabs, live-critical states).
  - `04 Screens`: `readyForDev` frames for Control (`Show`, `Rich Slide Editor`, `Stage` modes), Audience Output, Stage Display, Confidence Display, Settings Modal, and Wireless Phone Remote.
