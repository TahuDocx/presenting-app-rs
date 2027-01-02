# AGENTS.md

Open-source (`GPL-3.0`), offline-first, cross-platform (**Windows, macOS, Linux**), **native Rust** ProPresenter/FreeShow-class **church presentation studio**.

**Stack**: **100% Rust Cargo Workspace** (`core`, `infra`, `services`, `audio`, `stage`, `io`, `remote-server`, `ui`, `app`), shared `1920×1080` **Skia Stage Renderer**, **`rusqlite`** (bundled SQLite + FTS5), sound and video decoded by `ffmpeg.exe` (D30, D31 in [DECISIONS.md](docs/history/DECISIONS.md)), UI/design tracked from the implemented React app [`../presenting-app`](../presenting-app), and a minimal static `remote-web/` SPA for LAN phones. **`crates/ui` is built with Slint**, pinned in [Cargo.toml](Cargo.toml); the options that were compared are in [STACK_COMPARISON.md](docs/specs/STACK_COMPARISON.md).

---

## Read Before Writing Any Code

1. [STACK_COMPARISON.md](docs/specs/STACK_COMPARISON.md) — UI crate & video backend trade-offs, and what was chosen (section 6).
2. [STATUS.md](docs/tracking/STATUS.md) — what's done and which milestone is next (its `Next` heading).
3. [PLAN.md](docs/specs/PLAN.md) — authoritative build plan (`M0`–`M44`). **Build strictly in milestone order**; read the target milestone's full spec before coding.
4. [PHASES.md](docs/specs/PHASES.md) — phase-by-phase goals, verification gates, non-focus boundaries, and **Phase Gate Review** log.
5. [DESIGN.md](docs/specs/DESIGN.md) — visual tokens, ProPresenter-style layout, dark context-menu rules, and the `../presenting-app` reference workflow.
6. [CONVENTION.md](docs/specs/CONVENTION.md) — Rust `snake_case`, `#[serde(rename_all = "camelCase")]`, 3-layer comments, `AppResult<T>`, TDD workflow, Conventional Commits.
7. [DEPENDENCIES.md](docs/specs/DEPENDENCIES.md) — Cargo workspace crate DAG and intra-crate module ranks (`< R`).
8. [PRODUCT.md](docs/specs/PRODUCT.md) · [DECISIONS.md](docs/history/DECISIONS.md) · [TEST_CASES.md](docs/tracking/TEST_CASES.md) · [WORKLOG.md](docs/tracking/WORKLOG.md).

---

## Commands (Valid from `M0` Onward)

- **Run Control studio (dev)**: `cargo run -p presenting-app`
- **Build release**: `cargo build --release --workspace`
- **Build the package of this system**: `python packaging/package.py` (D41; GitHub builds all three: `.github/workflows/build.yml`)
- **Verify before claiming any work done (all must pass with 0 warnings/errors)**:
  - `cargo fmt --check`
  - `cargo clippy --workspace --all-targets -- -D warnings`
  - `cargo test --workspace` (unit, `tempfile` service/infra integration, headless `crates/stage` & `crates/ui` tests)
  - `cargo test --workspace --test "*e2e*"` *(when a milestone has `[auto-e2e]` items or touches windows/broadcast, and always at Phase Gates)*
- **UI reference**: `../presenting-app` (run it there with `npm run dev`) — read its source; never edit it from this repo.

---

## Phase Gate Rule (Mandatory Before Starting Any Phase)

Before starting Phase 0 or transitioning from Phase *N* to Phase *N+1*, pause before writing code and run a **Phase Gate Review**:

0. **Manual Check Gatekeep (hard stop before Phase *N+1* review)**: Inspect [TEST_CASES.md](docs/tracking/TEST_CASES.md) for any unchecked (`- [ ]`) `[manual]` item from Phase *N*. If any remain unchecked, **stop**: list every remaining `[manual]` item by ID and ask the user to run and verify each one. Mark `- [x]` only after the user explicitly confirms each item (or explicitly waives/defers it).
1. **Audit current phase**: Verify deliverables, `[auto]`/`[auto-e2e]` suites, and `[manual]` checklists against [PHASES.md](docs/specs/PHASES.md), [PLAN.md](docs/specs/PLAN.md), and [STATUS.md](docs/tracking/STATUS.md).
2. **Confirm next phase**: Review **Goal**, **What should be done**, **What needs checking**, and **Not the main focus** with the user.
3. **Confirm & record**: Wait for explicit user confirmation before writing code, and update [PHASES.md](docs/specs/PHASES.md) log.

---

## Detailed Worklog Rule (Mandatory)

Before ending any task or turn that makes a **decision**, **adds** or **edits** files, or applies a **fix**, append a structured entry to [WORKLOG.md](docs/tracking/WORKLOG.md) including:
`Date & Time` · `Category` · `Feature / Function` · `Problem / Request` · `Goal` · `Details` (plus exact files touched) · `Gaps Still Existing` · `Why the Gap` · `Positives / What Went Well` · `Next Steps`.

---

## Milestone Ritual

1. **Reference check first**: For any milestone with UI, read the implemented React views and styles in `../presenting-app` (`src/renderer/views/`, `src/renderer/render/`, `src/renderer/tokens.css`, `src/remote/`) before writing `crates/ui` views. Re-sync `crates/ui` tokens if `tokens.css` changed.
2. **TDD first (`[auto]` / `[auto-e2e]`)**: Write failing `cargo test` cases for every `[auto]` and `[auto-e2e]` Verify item in [PLAN.md](docs/specs/PLAN.md) before implementing production code.
3. **Update trackers continuously**: Update [TEST_CASES.md](docs/tracking/TEST_CASES.md), [STATUS.md](docs/tracking/STATUS.md), and [WORKLOG.md](docs/tracking/WORKLOG.md) after every unit of progress. Never pre-check `[manual]` boxes (`- [ ]`).
4. **Verify cleanly**: Run `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, and `cargo test --workspace` (plus `[auto-e2e]` integration suites at window/broadcast milestones and Phase Gates) before handing off for manual verification. Commit only when instructed, using Conventional Commits.

---

## Core Architecture Invariants

- **Multi-window, single source of truth**: Control starts alone and owns all authoritative state (`control_state`, `output_state`, `settings_state`, `toasts_state`, `history_state`) plus the single `crates/audio` playback host. Secondary `output-N`, `stage`, and `confidence` windows are pure render sinks.
- **Strict one-way dataflow**: Control emits `OutputState` → `app::state` mirror → one-way channels (`tokio::sync::watch` / typed sink) to open secondary windows and `crates/remote-server` WebSocket clients. Remote commands travel strictly forward: `Phone Remote (WS)` → `remote-server` → `RemoteCommand` → `control_state` → `OutputState` broadcast. Per-screen differences ride in `OutputState.screen_overrides`; timers use `OutputState.timers` anchor timestamps with zero per-second tick IPC/WS.
- **Preview == Output (`crates/stage`)**: Fixed `1920×1080` fractional `(0..1)` stage rendered by one Skia frame renderer (`mute_media` default `true`; `is_thumbnail` renders a static poster frame with no background video decode). Per-layer transitions diff slices via `core::output_diff` so lyric changes never re-trigger background transitions.
- **True native studio ergonomics**: Custom dark titlebar + in-app `Menubar`, non-selectable UI chrome, `F5` and `Ctrl/Cmd+F5` (Countdown Start/Pause; moved off bare `F5` 2026-12-11 — clicker collision, D2) and `Ctrl/Cmd+F` (Library Search) routed cleanly, and studio-token dark `ContextMenu` on every interactive item **and** every text input (`Undo · Redo · Cut · Copy · Paste · Paste as Plain Text · Select All`).
- **Modular `PanelRegistry`**: Leaf panels (`Service`, `Slides`, `Preview`, `Inspector`, `Songs`, `Presentations`, `Media`, `Bible`, `Audio`, `Templates`, `Timers`) register via `PanelRegistry`; `M1` builds Workspace Layout v2 directly (full-height Service Plan top-left, full-width `BottomBin` composing `Songs · Presentations · Media · Bible · Audio · Templates · Timers`, no Library panel — D13), so the layout upgrades cleanly to `M38.2` dockable & floating OS panels.
- **Canonical plain files + disk parity**: Songs (`songs/<slug>/lyrics.txt` + `song.json`), Presentations (`presentations/<slug>/presentation.json`), and settings (`settings.machine.json` / `settings.library.json`) serialize with `#[serde(rename_all = "camelCase")]` and `schemaVersion` migrators — 100% disk-compatible with `./presenting-app` (incl. `song.json` `slideBackgrounds`/`lastPresentedAt`, library-relative `media/<rel>` paths, and `M33.4` transfer archives — D27, D28). `library.sqlite` (`rusqlite` FTS5) is always rebuildable; close-backups `.zip` canonical text/JSON only.
