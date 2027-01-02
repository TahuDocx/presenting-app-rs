# STATUS.md

> Entries dated 2026-12-15 or earlier may name `design/` or FigCraft. That folder was removed on 2026-12-15; the UI reference is now `../presenting-app`.

Milestone progress log for **`presenting-app-rs`**. Append a done-summary per landed milestone and keep the `Next` pointer current.
- Stack selection gate: [STACK_COMPARISON.md](../specs/STACK_COMPARISON.md)
- Authoritative spec: [PLAN.md](../specs/PLAN.md)
- Design reference: implemented [`../presenting-app`](../../../presenting-app) React app, see [DESIGN.md §1](../specs/DESIGN.md#1-source-of-truth-the-presenting-app-react-app)
- Test tracker: [TEST_CASES.md](TEST_CASES.md)
- Open problems: [KNOWN_ISSUES.md](KNOWN_ISSUES.md)

## Next: M42 on macOS and Linux (first push to GitHub); manual checks for M12 and M16 (`M16-1`)

- `M42` (packages, D41): the Windows installer signed off 2026-12-30 (`M42-1`..`M42-4`); macOS and Linux are written and wait for GitHub's machines (`M42-5`, `M42-6`).
- `M12` (second audience output with a look of its own, D40) automated gates green 2026-12-30; manual checks pending.

- `M33.4` (Portable relative `media/<rel>` paths, Full Library Transfer `.zip`, Single Service Bundle `.zip`, File-menu UI & dry-run import dialog) signed off 2026-12-30 (`M33.4-1`..`M33.4-3`).

- `M16` (Bible text search, Zefania / OSIS / USFX import with a progress bar) built 2027-01-02 on the branch `feat/m16-bible-search-import`, beside `M12` and `M42`, because the user deferred the Phase 3 gate; `M16-2` and `M16-3` checked 2027-01-02, `M16-1` waits for a double click by hand.

- `M14` (running message: `messages.json`, Messages tab, message bar of the output, phone switch) signed off 2026-12-30 (`M14-1`..`M14-6`).

- `M0-1`..`M0-4` all signed off 2026-12-15.
- Staged UI-first frontend (`M0.2` tokens/fonts/icons/22 primitives/gallery + 1-to-1 Electron Show-Mode Layout v2, Edit Mode Slide & Template, and Stage Mode views with pure-UI mock data) automated gates + real `1440×900` Skia screenshot verified 2026-12-15 ([PLAN-ui-frontend.md](PLAN-ui-frontend.md)). Zero backend logic wired yet.
- `M0.1` remainder: `crates/stage` `wgpu` compositor (Slint `unstable-wgpu-30` texture import), `OutputState` broadcast hub, dev harness.
- Compare rounds 01-18 done; round 19 (View menu) step 4 answered 2026-12-18: V1 React, V2 drop, V4 leave for 01b. Ready for step 5/6.
- Known gaps: context-menu/menubar domain actions remain UI-only no-ops until M2–M5; domain modals & secondary windows deferred; `infra::config` still uses a private migrator instead of `core::migrate`.

## Done

- **M16 — Bible Text Search & XML Import (2027-01-02)** — `[manual]` pending:
  - `services::bible_xml` reads Zefania, OSIS (verse elements and start/end marks) and USFX without notes, headings and cross references; `services::bible_import` writes `bibles/<id>.sqlite` beside its place and renames it when it is complete, and never replaces a Bible.
  - `services::bible::search_bible` ranks with FTS5 `bm25`, at most 200 verses plus the total. In the Bible tab, text in the reference field that is no reference is searched; the verses take the place of the three columns.
  - `Import Bible…` in the Bible tab works on its own thread with a progress bar, then selects the new Bible; disabled for a read-only library.

- **Staged UI-First Frontend — 1-to-1 Electron Parity (Show + Edit + Stage + 7 BottomBin Tabs + M0.2 Primitives) (2026-12-15)** — automated gates + real Skia screenshot green, `[manual]` pending ([PLAN-ui-frontend.md](PLAN-ui-frontend.md)):
  - Synced `design/presenting-app.figcraft` (`331,975` B, 2026-12-14 Layout v2 + PresentationsTab), generated 25 offline `.ttf` fonts in `resources/fonts/`, bundled 41 Tabler outline SVGs in `resources/icons/tabler/`.
  - `crates/ui`: `tokens.slint` (Dark/Light/`display/*`/`section-*`/scales + bundled Inter/JetBrains Mono), all 22 Slint primitives (`ui/primitives/{atoms,inputs,navigation,overlays,mod}.slint`) + `UiGalleryView` (`--ui-gallery` flag + `View ▸ UI Primitives Gallery`), 1-to-1 Electron Show-Mode shell (`TitleBar`, `ServicePanel` keeping Rust colored kind pills, `SlidesPanel` Grid + section-grouped List, clean `PreviewPanel`, 4-tab `InspectorPanel` + `ArrangementEditor`, collapsible 7-tab `BottomBin` incl. `Audio` `EmptyState`), plus full `EditModePanel` (`Slide | Template` switcher, layers, 16:9 canvas, filmstrip, `ElementProps`) and `StageModePanel` (7-item palette, 16:9 stage canvas, Countdown engine bar, `Style Inspector`), pure `resize.rs` splitter clamping (TDD), and static `mock_data.rs` fixtures (zero backend logic).
  - `crates/app`: wired `titlebar-drag-start` via winit `drag_window()` and `--ui-gallery` CLI launch flag.
  - Gates: 83 tests (`cargo test --workspace`), `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings` (0 warnings, 0 Slint warnings), and `1440×900` Skia screenshots verified.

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
