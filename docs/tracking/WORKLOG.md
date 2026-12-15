# WORKLOG.md

> Entries dated 2026-12-15 or earlier may name `design/` or FigCraft. That folder was removed on 2026-12-15; the UI reference is now `../presenting-app`.

Append-only detailed audit log of decisions, additions, edits, and fixes for **`presenting-app-rs`**.

---

## 2026-12-06 02:30 +07:00
- **Category**: Docs / Decision
- **Feature / Function**: Pre-`M0` Rust Fork Documentation, Stack Comparison & Design Carry-Over
- **Problem / Request**: User requested duplicating `./presenting-app` as a native Rust app (not Electron) with a stack comparison in a markdown file, adapting all `docs/` without scaffolding `M0` yet, carrying `design/`, and distilling useful history decisions.
- **Goal**: Establish a clean, cycle-free, UI-agnostic Rust documentation baseline (`./presenting-app-rs`) with 100% disk-format parity with `./presenting-app` and a clear Pre-`M0` decision gate before writing `Cargo.toml`.
- **Details**:
  - Copied `design/` intact (`design/presenting-app.figcraft`, `250,863` bytes, plus `previews/` and `scripts/`).
  - Created `docs/specs/STACK_COMPARISON.md` comparing Slint (`wgpu` + Skia), Iced (`wgpu`), GPUI + `gpui-component`, egui (`eframe` + `wgpu`), Qt 6 + `cxx-qt`, and Tauri 2 (rejected baseline), plus shared Rust core & `gstreamer-rs` vs `ffmpeg-next` video options.
  - Distilled `D1`–`D23` and FigCraft design-review takeaways into `docs/history/DECISIONS.md` (`D1`/`D3`/`D4`/`D20` transformed for native Rust + `#[serde(rename_all = "camelCase")]` JSON compatibility; `D2`, `D5`–`D19`, `D21`–`D23` carried).
  - Adapted `AGENTS.md`, `CLAUDE.md`, `README.md`, `docs/specs/{PLAN,PHASES,DESIGN,CONVENTION,DEPENDENCIES,PRODUCT}.md`, and initialized fresh trackers `docs/tracking/{STATUS,TEST_CASES,WORKLOG}.md`.
- **Gaps Still Existing**: `crates/ui` toolkit (Slint vs Iced vs GPUI) and `crates/stage` video decode backend (`gstreamer-rs` vs `ffmpeg-next`) remain pending user selection at the Pre-`M0` Gate; `M0` workspace scaffolding has intentionally not started.
- **Why the Gap**: User explicitly deferred `M0` scaffolding until reviewing the stack comparison and adapted docs.
- **Positives / What Went Well**: Clean 100% Rust Cargo workspace DAG defined upfront (`core` → `infra` → `services`/`audio`/`stage`/`io` → `remote-server`/`ui` → `app`), zero Electron/WebView runtime assumptions, and full JSON/library compatibility preserved with `./presenting-app`.
- **Next Steps**: User picks UI toolkit + video decode backend from `docs/specs/STACK_COMPARISON.md`, then run Phase 0 Gate Review and scaffold `M0`.

---

## 2026-12-06 03:13 +07:00
- **Category**: Docs
- **Feature / Function**: `docs/specs/STACK_COMPARISON.md` (`Absolute +` / `Absolute -` Breakdown)
- **Problem / Request**: User asked to add explicit absolute `+` / `-` breakdowns for every stack in the comparison document.
- **Goal**: Give every evaluated UI stack and video backend concrete, non-hedged strengths (`Absolute +`) and hard limits/costs (`Absolute -`) for the Pre-`M0` Decision Gate.
- **Details**:
  - Updated `docs/specs/STACK_COMPARISON.md` §4 (`Absolute + / - Breakdown per Stack`) covering all 6 UI stacks: Slint (`wgpu` + Skia), Iced (`wgpu`), GPUI + `gpui-component`, egui (`eframe` + `wgpu`), Qt 6 + `cxx-qt`, and Tauri 2 (rejected baseline).
  - Added `Video Backend Absolute + / - (crates/stage)` in `docs/specs/STACK_COMPARISON.md` §5 covering `gstreamer-rs` and `ffmpeg-next`.
- **Gaps Still Existing**: `crates/ui` and `crates/stage` video backend selections remain open pending user sign-off at the Pre-`M0` Gate.
- **Why the Gap**: User has not yet chosen the final stack.
- **Positives / What Went Well**: Clear symmetric `+`/`-` bullets across all 8 options make Pre-`M0` tradeoffs immediately scannable.
- **Next Steps**: Wait for user choice on UI crate + video backend before Phase 0 Gate Review and `M0` scaffolding.

---

## 2026-12-15 06:32 +07:00
- **Category**: Docs, Decision
- **Feature / Function**: Spec sync with `./presenting-app` (changes since `23cf0aa`, 2026-12-06 → 2026-12-14)
- **Problem / Request**: User asked to port `presenting-app` doc updates into the rs docs.
- **Goal**: rs specs carry every decision, data-model field, milestone, and keymap change made in `presenting-app`, adapted to Rust.
- **Details**:
  - `docs/specs/PLAN.md`: settings `maxLinesPerSlide` default `2`, `defaultSongEmptySlide`, `clickerRejection`; `Song.last_presented_at` + `slide_backgrounds`; section-type auto-recognition; per-slide backgrounds; `M45`; workspace v2; playlist undo scope; fade semantics; remote add-to-service; clicker rejection + AI CLI/MCP open decision; new build order; `M6`/`M6.1`/`M9.1`/`M11`/`M23.2`/`M33`/`M18`/`M19`/`M14`/`M15`/`M33.4`/`M35.1`/`M36.2`/`M38.2`/`M45`; `F5` → `Ctrl/Cmd+F5`; carried Rust-relevant sibling Lessons (sync lock release, startup recovery latch, splitter min-width).
  - `docs/specs/PHASES.md`: build order, Phase 1–3 and 10 bullets/checks, new `Deferred Decisions` section (clicker rejection resolved, AI CLI/MCP open), review log notes.
  - `docs/specs/DESIGN.md`: `04 Screens` frames, panel rule + `M9.1`, full-screen inspection rule, grid card strip, Inspector dedup, `Ctrl/Cmd+F5` timer labels, mono-font scope, section-type mapping (D24).
  - `docs/history/DECISIONS.md`: amended D1, D2, D11, D13; added D24–D28.
  - `AGENTS.md`, `docs/specs/DEPENDENCIES.md`, `docs/specs/PRODUCT.md`, `docs/tracking/STATUS.md`, `docs/tracking/TEST_CASES.md`: `F5` / panel / disk-parity references.
  - Plan file: `docs/tracking/PLAN-docs-port.md`.
- **Gaps Still Existing**: sibling's uncommitted per-media `loop` field (`media.json`, `M5-4` manual pending) not ported; `M9.1` kept as its own milestone (rs could instead build v2 directly in `M1` to skip a rebuild).
- **Why the Gap**: `loop` is not committed in `presenting-app`; folding `M9.1` into `M1` changes milestone intent and needs user approval.
- **Positives / What Went Well**: Rust-specific adaptations made explicit (clicker tier 2 = `crates/io` module, no `napi-rs`; CLI can link `crates/services` with no ABI issue; `notify` kept).
- **Next Steps**: Port `loop` once committed upstream; user decides on folding `M9.1` into `M1`.

---

## 2026-12-15 06:50 +07:00
- **Category**: Decision, Docs
- **Feature / Function**: Fold `presenting-app` `M9.1` (Workspace Layout v2) into rs `M1`
- **Problem / Request**: User approved building the v2 layout directly in `M1` instead of building the old Library-column layout and replacing it in `M9.1`.
- **Goal**: The rs docs have no `M9.1` milestone; `M1` builds full-height top-left Service Plan + full-width 7-tab Bottom Bin from the start.
- **Details**:
  - `docs/specs/PLAN.md`: `M1` rewritten (v2 frames `#4441`/`#4887`/`#5333`, 7 tabs registered with empty states, content per milestone, intrinsic splitter min widths, v2 auto/e2e/manual checks); `M9.1` block removed; build order note; catalog G; context-menu matrix; smart-filter location; `M3` `SongsTab` + drag-to-service; `M5`, `M6.1`, `M23.2`, `M38.2` refs.
  - `docs/specs/PHASES.md`: build order, `M1`/`M3` bullets, Phase 1 checks (+ `[auto-e2e]` layout bounding boxes), Phase 2 header/bullets/review log.
  - `docs/specs/DESIGN.md`: studio-shell diagram redrawn as v2 (all rows 92 chars wide, checked); panel rule; `03`/`04` page notes.
  - `docs/history/DECISIONS.md` D13 → **Transformed**; `AGENTS.md` panel invariant; `docs/specs/DEPENDENCIES.md` panel list.
- **Gaps Still Existing**: FigCraft `03 Workspace Panels` still holds the superseded `LibraryPanel` frame (`docs/tracking/STATUS.md` line 28 describes the file as is).
- **Why the Gap**: Design file not edited in this docs-only task.
- **Positives / What Went Well**: rs skips one full layout rebuild; `M1` now targets the layout the operator already approved in `presenting-app`.
- **Next Steps**: At `M1` design check, decide whether to mark or remove the `LibraryPanel` frame in FigCraft.

---

## 2026-12-15 07:02 +07:00
- **Category**: Feature, Test, Decision
- **Feature / Function**: Pre-`M0` stack lock + `M0` scaffold + `M0.1` pure core (Rust/Slint), haiku-executed ([PLAN-m0.md](PLAN-m0.md))
- **Problem / Request**: Operator asked to start the Rust port with Slint (`wgpu` + Skia) using haiku subagents, keep the same E2E tests, and reach a milestone within ~70% of the session budget. Operator also kept the FigCraft `LibraryPanel` frame; `M1` uses the V2 frames.
- **Goal**: Green `M0` with the 5 `m0-lockdown.spec.ts` checks mirrored in Rust.
- **Details**:
  - Spike (scratchpad): Slint 1.19.1 `renderer-skia` + `unstable-wgpu-30` + `backend-winit` builds (2m07s), headless test ok, real window alive 4 s.
  - Main thread: workspace `Cargo.toml`, `rustfmt.toml` (2-space), `.gitignore`, crate manifests, `crates/core/src/error.rs`, module stubs.
  - Haiku A: `crates/core/src/{types,migrate,output_diff}.rs`. Haiku B: `crates/core/src/settings.rs`, `crates/infra/src/*`, `crates/infra/tests/*`. Haiku C1: `crates/ui/*` (`build.rs` sets Slint edition 1.19). Haiku C2: `crates/app/*` + `tests/e2e_m0_lockdown.rs`.
  - Fix by main: workspace `unsafe_code` `forbid` → `deny` (Slint-generated code, E0453).
  - Docs: `PHASES.md` log (stack lock, Phase 0 in progress), `STATUS.md`, `TEST_CASES.md` (A1–E3), `CLAUDE.md` (indent deviation + 6 lessons).
  - Verified by main: `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` = 78 passed; E2E 3× green; no orphan processes.
- **Gaps Still Existing**: `[manual]` `M0-1`..`M0-4` unchecked; titlebar drag not wired; context-menu items no-op; `infra::config` private migrator; f64 numbers serialize as `64.0`; `M0.1` `wgpu` stage + broadcast hub + harness and `M0.2` not started; haiku skipped red-first on `shortcuts.rs` and `types.rs`.
- **Why the Gap**: Session budget; scope set to `M0` + `M0.1` pure logic.
- **Positives / What Went Well**: Riskiest step (Skia build) spiked first; parallel agents had disjoint files; every agent claim rerun by main before recording.
- **Next Steps**: Operator runs `M0-1`..`M0-4`; then `M0.1` stage renderer.

---

## 2026-12-15 07:40 +07:00
- **Category**: Fix, Test
- **Feature / Function**: `M0-3` second-instance raise; `M0-4` shortcut label clipping
- **Problem / Request**: Operator manual check: `M0-1`, `M0-2` pass; `M0-3` no second copy but first window not raised; `M0-4` right-click pass but `F5`/`Ctrl+F5` label shown cropped.
- **Goal**: Root-cause and fix both, with regression evidence.
- **Details**:
  - `M0-3` root cause: `focus_callback` called `show()` on an already-visible window, which does not raise it; winit `focus_window()` (Windows foreground-lock workaround) was never called. Fix: workspace slint feature `unstable-winit-030`; `crates/app/src/lib.rs` `focus_callback` calls `with_winit_window(|w| w.focus_window())`. Evidence: scratchpad `repro_focus.ps1` (A, cover with C, launch B) FAIL before, PASS 2/2 after.
  - `M0-4` root cause: `shortcut-label` `Text` had no size in a non-layout `Rectangle`; under Skia it rendered as a ~3 px sliver (screenshot), while the headless backend measured 71 px. Fix: `width/height: parent.*` in `crates/ui/ui/control_window.slint`. Evidence: real-window screenshot shows full `Ctrl+F5`; new test `shortcut_label_fills_the_body_so_it_is_never_clipped` red without fix, green with it. `crates/ui/build.rs` enables Slint debug info in debug builds so tests can find elements by id.
  - Gates: fmt, clippy `-D warnings`, `cargo test --workspace` 79 passed.
- **Gaps Still Existing**: Operator re-check of `M0-3`, `M0-4`; focus raise has no automated test (would steal foreground during `cargo test`).
- **Why the Gap**: Foreground checks need an interactive desktop.
- **Positives / What Went Well**: Both bugs reproduced by script before fixing; one change each.
- **Next Steps**: Operator re-checks `M0-3`, `M0-4`.

---

## 2026-12-15 10:06 +07:00
- **Category**: Decision, Docs
- **Feature / Function**: Design source of truth moved from FigCraft to `../presenting-app`
- **Problem / Request**: Operator asked to remove FigCraft tracking and track the `presenting-app` repo fully, without changing code.
- **Goal**: No live rule requires `design/presenting-app.figcraft`; the implemented React app is the only UI/token reference ([PLAN-docs-track-react.md](PLAN-docs-track-react.md)).
- **Details**: Edited `AGENTS.md`, `CLAUDE.md`, `README.md`, `docs/specs/{DESIGN,PLAN,PHASES,CONVENTION,STACK_COMPARISON}.md`, `docs/history/DECISIONS.md` (D16 superseded), `docs/tracking/{STATUS,TEST_CASES,WORKLOG}.md`. Removed two FigCraft-only lessons from `CLAUDE.md`.
- **Gaps Still Existing**: `design/` stays in git as an archive; one code comment in `crates/ui/ui/control_window.slint` still says FigCraft. `DESIGN.md` token tables were not compared value by value with `tokens.css`.
- **Why the Gap**: Operator excluded code changes; deleting `design/` was not asked.
- **Positives / What Went Well**: `crates/` and `design/` diff hash identical before and after.
- **Next Steps**: Operator decides whether to remove `design/` from git.

---

## 2026-12-15 10:08 +07:00
- **Category**: Decision, Cleanup
- **Feature / Function**: Removed `design/` folder
- **Problem / Request**: Operator asked to remove the design folder.
- **Goal**: No FigCraft file, previews, or generator scripts in this repo.
- **Details**: Deleted `design/` (not staged, not committed) after confirming `diff -rq` against `../presenting-app/design` showed no difference. Dropped live references in `AGENTS.md`, `docs/specs/{DESIGN,PLAN}.md`, `docs/history/DECISIONS.md` (D16).
- **Gaps Still Existing**: Header comment in `crates/ui/ui/tokens.slint` still names `design/presenting-app.figcraft`. History entries keep old paths.
- **Why the Gap**: Code changes excluded by the operator; history not rewritten.
- **Positives / What Went Well**: Identical copy exists in `../presenting-app`; older versions remain in git history.
- **Next Steps**: Commit when the operator says done.

---

## 2026-12-15 10:10 +07:00
- **Category**: Fix, Docs
- **Feature / Function**: `tokens.slint` header comment
- **Problem / Request**: Operator asked to fix the comment naming the deleted FigCraft file.
- **Goal**: Header names the real token source.
- **Details**: Line 1 of `crates/ui/ui/tokens.slint` now points to `../presenting-app/src/renderer/tokens.css`. Comment only.
- **Gaps Still Existing**: Token values not compared with `tokens.css`; `control_window.slint` still has a "FigCraft ContextMenu" comment.
- **Why the Gap**: Only the `tokens.slint` comment was requested.
- **Positives / What Went Well**: Build passes.
- **Next Steps**: Commit when the operator says done.

---

## 2026-12-15 10:11 +07:00
- **Category**: Fix, Docs, UI
- **Feature / Function**: Remaining mentions of the deleted `design/` folder
- **Problem / Request**: Operator asked to find and fix everything still mentioning the deleted folder.
- **Goal**: No live code or doc points at FigCraft design assets.
- **Details**: Edited comments in `mock_data.rs`, `control_window.slint`, `overlays.slint`; 4 demo strings in `ui_gallery.slint`; `PRODUCT.md`, `STACK_COMPARISON.md`, `CLAUDE.md`. Added a note atop `STATUS.md`, `WORKLOG.md` and two plan files.
- **Gaps Still Existing**: History entries keep old paths; `figcraft-cli` and product-name examples remain (they name the external tool, not the folder).
- **Why the Gap**: Logs are records of what happened.
- **Positives / What Went Well**: Strings changed only where no test asserts them.
- **Next Steps**: Commit when the operator says done.
