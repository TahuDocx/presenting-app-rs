# Plan: Staged UI-First Frontend Port (FigCraft Sync + M0.2 Primitives + Show-Mode Studio Shell)

> Entries dated 2026-12-15 or earlier may name `design/` or FigCraft. That folder was removed on 2026-12-15; the UI reference is now `../presenting-app`.
Date: 2026-12-15. Status: done (automated + Skia screenshot verified; manual pending)

Goal: Port the visual UI/UX and design system from `../presenting-app` into `crates/ui` (Slint 1.19.1) without wiring backend logic:
1. Sync the latest `design/presenting-app.figcraft` (2026-12-14, Layout v2 + PresentationsTab), generate all 25 offline `.ttf` fonts in `resources/fonts/`, and bundle Tabler SVG icons in `resources/icons/tabler/`.
2. Build `crates/ui/src/resize.rs` (TDD splitter clamping) and `crates/ui/ui/tokens.slint` (152 Dark/Light + `display/*` + `section-*` tokens).
3. Build all 22 shared Slint primitives under `crates/ui/ui/primitives/` + interactive `UiGalleryView` (M0.2).
4. Build the Show-mode Studio Shell (Layout v2) under `crates/ui/ui/panels/` with realistic mock data and UI-only interactions (theme flip, tabs, Grid/List, mock slide highlight/preview, splitters, collapse BottomBin, dark context menus, menubar dropdowns, titlebar window drag).

Done when:
- `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, and `cargo test -p presenting-app --test e2e_m0_lockdown` all pass with 0 warnings/errors.
- Real window launches cleanly (`presenting-app.exe`) showing full Show-mode Studio Shell matching `../presenting-app` in Dark & Light modes, plus toggleable UI Primitives Gallery.

Constraints:
- Frontend UI only: zero backend services, SQLite, filesystem IO, audio, or `wgpu` stage wiring.
- Keep all existing M0 `ControlWindow` properties/callbacks and M0 E2E lockdown tests green.
- 2-space indent; 3-layer `//!`/`///` comments per `CONVENTION.md`; zero `unwrap`/`expect` in non-test Rust code; `unsafe_code = "deny"`.

Left out (explicitly deferred per user scope):
- `EditMode`, `SlideEditor`, `StageMode` canvases, 11 domain modals, secondary `Output`/`Stage`/`Confidence` windows, and `M0.1` `wgpu` compositor.

## Steps
- [x] 1. Sync `design/presenting-app.figcraft`, convert 25 `@fontsource` `.woff` → `.ttf` into `resources/fonts/`, copy needed Tabler SVGs into `resources/icons/tabler/`.
- [x] 2. TDD `crates/ui/src/resize.rs` + write `crates/ui/ui/tokens.slint` (Dark/Light/`display/*`/`section-*`/scales/fonts).
- [x] 3. Build all 22 Slint primitives in `crates/ui/ui/primitives/` + `ui_gallery.slint` + headless widget tests.
- [x] 4. Build Show-mode Studio Shell panels (`title_bar`, `service_panel`, `slides_panel`, `preview_panel`, `inspector_panel`, `bottom_bin` + all 7 bin tabs).
- [x] 5. Compose `control_window.slint`, populate pure-UI mock data in `crates/ui/src/mock_data.rs`, wire titlebar drag in `crates/app/src/lib.rs`, add UI tests.
- [x] 6. Verify `cargo fmt --check`, `cargo clippy`, `cargo test --workspace`, `e2e_m0_lockdown`, live app smoke check, and update `STATUS.md` / `TEST_CASES.md` / `WORKLOG.md`.
