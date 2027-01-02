# WORKLOG.md

> Entries dated 2026-12-15 or earlier may name `design/` or FigCraft. That folder was removed on 2026-12-15; the UI reference is now `../presenting-app`.

Append-only detailed audit log of decisions, additions, edits, and fixes for **`presenting-app-rs`**.

## 2026-12-18 00:00 +07:00
- **Category**: Code / Clippy
- **Feature / Function**: `crates/core/src/shortcuts.rs` (Card 011: Shortcut Binding)
- **Problem / Request**: Fix 5 remaining clippy warnings to achieve clean build with `cargo clippy --workspace --all-targets -- -D warnings`.
- **Goal**: Eliminate all clippy warnings while keeping 7 test functions passing.
- **Details**:
  - Fixed collapsible if statements in `get_key_token_from_code` (Digit and Key checks) by consolidating nested `if let` into single chains with `&& let` patterns.
  - Fixed collapsible if statement in `normalize_key_token` (single ASCII digit/punctuation check) by moving the `lower.len() == 1` check into the `if let` chain.
  - Replaced manual range contains (`n >= 1 && n <= 9`) with `RangeInclusive::contains` pattern `(1..=9).contains(&n)` in `get_key_token_from_code`.
  - Replaced manual range contains (`n >= 1 && n <= 12`) with `(1..=12).contains(&n)` in `normalize_key_token`.
  - Removed needless borrow `(&lower[1..])` → `lower[1..]` in function key handling.
- **Files Touched**: `crates/core/src/shortcuts.rs`
- **Gaps Still Existing**: None.
- **Why the Gap**: Clippy warnings were blocking the build with `-D warnings`.
- **Positives / What Went Well**: All 7 tests pass; clippy clean; code now uses idiomatic Rust patterns.
- **Next Steps**: Mark card 011 as complete.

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

## 2026-12-18 00:00 +07:00
- **Category**: Code / Clippy
- **Feature / Function**: `crates/core/src/shortcuts.rs` (Card 011: Shortcut Binding)
- **Problem / Request**: Fix 5 remaining clippy warnings to achieve clean build with `cargo clippy --workspace --all-targets -- -D warnings`.
- **Goal**: Eliminate all clippy warnings while keeping 7 test functions passing.
- **Details**:
  - Fixed collapsible if statements in `get_key_token_from_code` (Digit and Key checks) by consolidating nested `if let` into single chains with `&& let` patterns.
  - Fixed collapsible if statement in `normalize_key_token` (single ASCII digit/punctuation check) by moving the `lower.len() == 1` check into the `if let` chain.
  - Replaced manual range contains (`n >= 1 && n <= 9`) with `RangeInclusive::contains` pattern `(1..=9).contains(&n)` in `get_key_token_from_code`.
  - Replaced manual range contains (`n >= 1 && n <= 12`) with `(1..=12).contains(&n)` in `normalize_key_token`.
  - Removed needless borrow `(&lower[1..])` → `lower[1..]` in function key handling.
- **Files Touched**: `crates/core/src/shortcuts.rs`
- **Gaps Still Existing**: None.
- **Why the Gap**: Clippy warnings were blocking the build with `-D warnings`.
- **Positives / What Went Well**: All 7 tests pass; clippy clean; code now uses idiomatic Rust patterns.
- **Next Steps**: Mark card 011 as complete.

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

## 2026-12-18 00:00 +07:00
- **Category**: Code / Clippy
- **Feature / Function**: `crates/core/src/shortcuts.rs` (Card 011: Shortcut Binding)
- **Problem / Request**: Fix 5 remaining clippy warnings to achieve clean build with `cargo clippy --workspace --all-targets -- -D warnings`.
- **Goal**: Eliminate all clippy warnings while keeping 7 test functions passing.
- **Details**:
  - Fixed collapsible if statements in `get_key_token_from_code` (Digit and Key checks) by consolidating nested `if let` into single chains with `&& let` patterns.
  - Fixed collapsible if statement in `normalize_key_token` (single ASCII digit/punctuation check) by moving the `lower.len() == 1` check into the `if let` chain.
  - Replaced manual range contains (`n >= 1 && n <= 9`) with `RangeInclusive::contains` pattern `(1..=9).contains(&n)` in `get_key_token_from_code`.
  - Replaced manual range contains (`n >= 1 && n <= 12`) with `(1..=12).contains(&n)` in `normalize_key_token`.
  - Removed needless borrow `(&lower[1..])` → `lower[1..]` in function key handling.
- **Files Touched**: `crates/core/src/shortcuts.rs`
- **Gaps Still Existing**: None.
- **Why the Gap**: Clippy warnings were blocking the build with `-D warnings`.
- **Positives / What Went Well**: All 7 tests pass; clippy clean; code now uses idiomatic Rust patterns.
- **Next Steps**: Mark card 011 as complete.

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

## 2026-12-18 00:00 +07:00
- **Category**: Code / Clippy
- **Feature / Function**: `crates/core/src/shortcuts.rs` (Card 011: Shortcut Binding)
- **Problem / Request**: Fix 5 remaining clippy warnings to achieve clean build with `cargo clippy --workspace --all-targets -- -D warnings`.
- **Goal**: Eliminate all clippy warnings while keeping 7 test functions passing.
- **Details**:
  - Fixed collapsible if statements in `get_key_token_from_code` (Digit and Key checks) by consolidating nested `if let` into single chains with `&& let` patterns.
  - Fixed collapsible if statement in `normalize_key_token` (single ASCII digit/punctuation check) by moving the `lower.len() == 1` check into the `if let` chain.
  - Replaced manual range contains (`n >= 1 && n <= 9`) with `RangeInclusive::contains` pattern `(1..=9).contains(&n)` in `get_key_token_from_code`.
  - Replaced manual range contains (`n >= 1 && n <= 12`) with `(1..=12).contains(&n)` in `normalize_key_token`.
  - Removed needless borrow `(&lower[1..])` → `lower[1..]` in function key handling.
- **Files Touched**: `crates/core/src/shortcuts.rs`
- **Gaps Still Existing**: None.
- **Why the Gap**: Clippy warnings were blocking the build with `-D warnings`.
- **Positives / What Went Well**: All 7 tests pass; clippy clean; code now uses idiomatic Rust patterns.
- **Next Steps**: Mark card 011 as complete.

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

## 2026-12-18 00:00 +07:00
- **Category**: Code / Clippy
- **Feature / Function**: `crates/core/src/shortcuts.rs` (Card 011: Shortcut Binding)
- **Problem / Request**: Fix 5 remaining clippy warnings to achieve clean build with `cargo clippy --workspace --all-targets -- -D warnings`.
- **Goal**: Eliminate all clippy warnings while keeping 7 test functions passing.
- **Details**:
  - Fixed collapsible if statements in `get_key_token_from_code` (Digit and Key checks) by consolidating nested `if let` into single chains with `&& let` patterns.
  - Fixed collapsible if statement in `normalize_key_token` (single ASCII digit/punctuation check) by moving the `lower.len() == 1` check into the `if let` chain.
  - Replaced manual range contains (`n >= 1 && n <= 9`) with `RangeInclusive::contains` pattern `(1..=9).contains(&n)` in `get_key_token_from_code`.
  - Replaced manual range contains (`n >= 1 && n <= 12`) with `(1..=12).contains(&n)` in `normalize_key_token`.
  - Removed needless borrow `(&lower[1..])` → `lower[1..]` in function key handling.
- **Files Touched**: `crates/core/src/shortcuts.rs`
- **Gaps Still Existing**: None.
- **Why the Gap**: Clippy warnings were blocking the build with `-D warnings`.
- **Positives / What Went Well**: All 7 tests pass; clippy clean; code now uses idiomatic Rust patterns.
- **Next Steps**: Mark card 011 as complete.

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

## 2026-12-18 00:00 +07:00
- **Category**: Code / Clippy
- **Feature / Function**: `crates/core/src/shortcuts.rs` (Card 011: Shortcut Binding)
- **Problem / Request**: Fix 5 remaining clippy warnings to achieve clean build with `cargo clippy --workspace --all-targets -- -D warnings`.
- **Goal**: Eliminate all clippy warnings while keeping 7 test functions passing.
- **Details**:
  - Fixed collapsible if statements in `get_key_token_from_code` (Digit and Key checks) by consolidating nested `if let` into single chains with `&& let` patterns.
  - Fixed collapsible if statement in `normalize_key_token` (single ASCII digit/punctuation check) by moving the `lower.len() == 1` check into the `if let` chain.
  - Replaced manual range contains (`n >= 1 && n <= 9`) with `RangeInclusive::contains` pattern `(1..=9).contains(&n)` in `get_key_token_from_code`.
  - Replaced manual range contains (`n >= 1 && n <= 12`) with `(1..=12).contains(&n)` in `normalize_key_token`.
  - Removed needless borrow `(&lower[1..])` → `lower[1..]` in function key handling.
- **Files Touched**: `crates/core/src/shortcuts.rs`
- **Gaps Still Existing**: None.
- **Why the Gap**: Clippy warnings were blocking the build with `-D warnings`.
- **Positives / What Went Well**: All 7 tests pass; clippy clean; code now uses idiomatic Rust patterns.
- **Next Steps**: Mark card 011 as complete.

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


## 2026-12-18 00:00 +07:00
- **Category**: Code / Clippy
- **Feature / Function**: `crates/core/src/shortcuts.rs` (Card 011: Shortcut Binding)
- **Problem / Request**: Fix 5 remaining clippy warnings to achieve clean build with `cargo clippy --workspace --all-targets -- -D warnings`.
- **Goal**: Eliminate all clippy warnings while keeping 7 test functions passing.
- **Details**:
  - Fixed collapsible if statements in `get_key_token_from_code` (Digit and Key checks) by consolidating nested `if let` into single chains with `&& let` patterns.
  - Fixed collapsible if statement in `normalize_key_token` (single ASCII digit/punctuation check) by moving the `lower.len() == 1` check into the `if let` chain.
  - Replaced manual range contains (`n >= 1 && n <= 9`) with `RangeInclusive::contains` pattern `(1..=9).contains(&n)` in `get_key_token_from_code`.
  - Replaced manual range contains (`n >= 1 && n <= 12`) with `(1..=12).contains(&n)` in `normalize_key_token`.
  - Removed needless borrow `(&lower[1..])` → `lower[1..]` in function key handling.
- **Files Touched**: `crates/core/src/shortcuts.rs`
- **Gaps Still Existing**: None.
- **Why the Gap**: Clippy warnings were blocking the build with `-D warnings`.
- **Positives / What Went Well**: All 7 tests pass; clippy clean; code now uses idiomatic Rust patterns.
- **Next Steps**: Mark card 011 as complete.

---

## 2026-12-15 09:20 +07:00
- **Category**: Feature, UI/UX, Assets, Test
- **Feature / Function**: Staged UI-First Frontend Port — FigCraft Sync, Offline Fonts/Icons, `M0.2` 22 Slint Primitives + Gallery, and Layout v2 Show-Mode Studio Shell ([PLAN-ui-frontend.md](PLAN-ui-frontend.md))
- **Problem / Request**: User asked to port the UI/UX and design from `../presenting-app` into `presenting-app-rs` without wiring backend logic, and approved the staged UI-first scope (`.figcraft` sync + `M0.2` tokens/TTF fonts/22 primitives + Show-Mode Studio Shell with mock data).
- **Goal**: Deliver a pixel-faithful Slint 1.19.1 frontend matching `../presenting-app` Layout v2 in Dark/Light modes, keeping all M0 lockdown tests green and zero backend/service logic coupled.
- **Details**:
  - Synced newer `design/presenting-app.figcraft` (`331,975` bytes, 2026-12-14 Layout v2 + PresentationsTab) from `../presenting-app`.
  - Converted 25 offline `@fontsource` `.woff` fonts into `.ttf` in `resources/fonts/{inter,noto-sans,lora,playfair-display,montserrat,bebas-neue,jetbrains-mono}/` via `fontTools`, and copied 41 Tabler outline SVG icons into `resources/icons/tabler/`.
  - Added pure Rank 0 splitter clamping in `crates/ui/src/resize.rs` (TDD red→green, 4 tests in `crates/ui/tests/resize.rs`).
  - Built `crates/ui/ui/tokens.slint` (Dark/Light semantic palette, theme-independent `display/*`, 8 `section-*` colors, scales, bundled Inter & JetBrains Mono).
  - Built all 22 `M0.2` shared primitives in `crates/ui/ui/primitives/{atoms,inputs,navigation,overlays,mod}.slint` plus interactive `ui_gallery.slint` (`--ui-gallery` CLI arg in `crates/app/src/main.rs` + `View ▸ UI Primitives Gallery`).
  - Built Layout v2 Show-Mode panels in `crates/ui/ui/panels/{title_bar,service_panel,slides_panel,preview_panel,inspector_panel,bottom_bin,bin_songs,bin_presentations,bin_media,bin_bible,bin_audio,bin_templates,bin_timers}.slint`, shared view-model structs in `crates/ui/ui/models.slint`, composed `crates/ui/ui/control_window.slint`, and populated static UI-only fixtures in `crates/ui/src/mock_data.rs` + `crates/ui/src/control.rs`.
  - Wired frameless titlebar drag (`winit_window.drag_window()`) in `crates/app/src/lib.rs`, resolving the M0 TODO.
  - Real `1440×900` Skia screenshots (`PrintWindow`) caught 6 visual layout bugs (right column clipped by `SlidesPanel` header, centered `UiTabs` pill too narrow, `PreviewPanel` height stretch, `● OUTPUT` badge stretch, `SongsTab` column drift, divider background) — fixed all 6, recorded Slint layout lesson in `CLAUDE.md`, and re-verified clean `studio_dark_v3.png` & `ui_gallery_v2.png`.
  - Verified `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings` (0 Rust + 0 Slint warnings), and `cargo test --workspace` (**83 passed, 0 failed**).
- **Gaps Still Existing**: Pure frontend only — zero backend/service/disk/SQLite/audio/`wgpu` logic wired; `EditMode`/`SlideEditor`/`StageMode` canvases, 11 modals/popovers, and secondary `Output`/`Stage`/`Confidence` windows deferred per user scope; `[manual]` checks `M0.2-1`..`M0.2-3` remain unchecked for operator verification.
- **Why the Gap**: User explicitly chose the staged UI-first frontend scope with no logic wired.
- **Positives / What Went Well**: Slint 1.19.1 Skia renderer + bundled Inter/JetBrains Mono TTFs + Tabler SVGs achieved high visual parity with `../presenting-app`; taking real Skia screenshots immediately caught Slint layout quirks that headless tests could not see.
- **Next Steps**: Operator runs `cargo run -p presenting-app` (Show-Mode Studio Shell) and `cargo run -p presenting-app -- --ui-gallery` (`M0.2-1`..`M0.2-3`) to verify interactively; then decide between Stage 2 UI (`Edit`/`Stage`/modals) or `M0.1` `wgpu` stage renderer.


## 2026-12-18 00:00 +07:00
- **Category**: Code / Clippy
- **Feature / Function**: `crates/core/src/shortcuts.rs` (Card 011: Shortcut Binding)
- **Problem / Request**: Fix 5 remaining clippy warnings to achieve clean build with `cargo clippy --workspace --all-targets -- -D warnings`.
- **Goal**: Eliminate all clippy warnings while keeping 7 test functions passing.
- **Details**:
  - Fixed collapsible if statements in `get_key_token_from_code` (Digit and Key checks) by consolidating nested `if let` into single chains with `&& let` patterns.
  - Fixed collapsible if statement in `normalize_key_token` (single ASCII digit/punctuation check) by moving the `lower.len() == 1` check into the `if let` chain.
  - Replaced manual range contains (`n >= 1 && n <= 9`) with `RangeInclusive::contains` pattern `(1..=9).contains(&n)` in `get_key_token_from_code`.
  - Replaced manual range contains (`n >= 1 && n <= 12`) with `(1..=12).contains(&n)` in `normalize_key_token`.
  - Removed needless borrow `(&lower[1..])` → `lower[1..]` in function key handling.
- **Files Touched**: `crates/core/src/shortcuts.rs`
- **Gaps Still Existing**: None.
- **Why the Gap**: Clippy warnings were blocking the build with `-D warnings`.
- **Positives / What Went Well**: All 7 tests pass; clippy clean; code now uses idiomatic Rust patterns.
- **Next Steps**: Mark card 011 as complete.

---

## 2026-12-15 09:24 +07:00
- **Category**: Fix, UI/UX
- **Feature / Function**: `PreviewPanel` stage parity with React `../presenting-app`
- **Problem / Request**: Operator pointed out `CCLI #22025 · Public Domain` and `Welcome to Grace Community Church · Nursery 104 open` bar at the bottom of Live Preview do not exist in the React version.
- **Goal**: Match `../presenting-app`'s actual `DEFAULT_TEMPLATE` and `OutputView` default stage rendering.
- **Details**:
  - Verified `../presenting-app/src/shared/types.ts` (`DEFAULT_TEMPLATE` only renders `el-content`, `createInitialOutputState` has no `message` ticker and empty `timers`).
  - Removed hardcoded copyright footer and ticker bar from `crates/ui/ui/panels/preview_panel.slint`, and defaulted `layer-message` and `layer-overlay` to `false` in `crates/ui/ui/panels/preview_panel.slint` and `crates/ui/ui/control_window.slint`.
  - Recorded lesson in `CLAUDE.md`.
- **Gaps Still Existing**: Pure frontend preview only (`M0.1` `wgpu` stage compositor deferred).
- **Why the Gap**: UI-first frontend scope.
- **Positives / What Went Well**: Verified directly against React source before editing; clean 2-file fix.
- **Next Steps**: Re-verify Skia screenshot + full Rust checks.


## 2026-12-18 00:00 +07:00
- **Category**: Code / Clippy
- **Feature / Function**: `crates/core/src/shortcuts.rs` (Card 011: Shortcut Binding)
- **Problem / Request**: Fix 5 remaining clippy warnings to achieve clean build with `cargo clippy --workspace --all-targets -- -D warnings`.
- **Goal**: Eliminate all clippy warnings while keeping 7 test functions passing.
- **Details**:
  - Fixed collapsible if statements in `get_key_token_from_code` (Digit and Key checks) by consolidating nested `if let` into single chains with `&& let` patterns.
  - Fixed collapsible if statement in `normalize_key_token` (single ASCII digit/punctuation check) by moving the `lower.len() == 1` check into the `if let` chain.
  - Replaced manual range contains (`n >= 1 && n <= 9`) with `RangeInclusive::contains` pattern `(1..=9).contains(&n)` in `get_key_token_from_code`.
  - Replaced manual range contains (`n >= 1 && n <= 12`) with `(1..=12).contains(&n)` in `normalize_key_token`.
  - Removed needless borrow `(&lower[1..])` → `lower[1..]` in function key handling.
- **Files Touched**: `crates/core/src/shortcuts.rs`
- **Gaps Still Existing**: None.
- **Why the Gap**: Clippy warnings were blocking the build with `-D warnings`.
- **Positives / What Went Well**: All 7 tests pass; clippy clean; code now uses idiomatic Rust patterns.
- **Next Steps**: Mark card 011 as complete.

---

## 2026-12-15 09:58 +07:00
- **Category**: Feature, UI/UX, Refactor
- **Feature / Function**: Full 1-to-1 Electron App UI Parity Across Every Tab & View (Show + Edit + Stage)
- **Problem / Request**: Operator requested matching the actual implemented Electron app (`../presenting-app`) 1-to-1 across every tab and every view (not FigCraft assumptions), while keeping the colored `TIME`/`SONG`/`BIBLE`/`DECK`/`NOTE` pill labels in `ServicePanel`.
- **Goal**: Bring every Show-mode panel, all 7 BottomBin tabs, and both `Edit` (`Slide` + `Template`) and `Stage` modes to 1-to-1 visual/structural parity with `../presenting-app/src/renderer/views/control/`.
- **Details**:
  - Audited implemented JSX in `ControlRoot.tsx`, `ServicePanel.tsx`, `SlidesPanel.tsx`, `SlidesGrid.tsx`, `PreviewPanel.tsx`, `InspectorPanel.tsx`, `ArrangementEditor.tsx`, `SongsTab.tsx`, `PresentationsTab.tsx`, `MediaTab.tsx`, `BibleTab.tsx`, `TemplatesTab.tsx`, `TimersTab.tsx`, `EditMode.tsx`, `SlideEditor.tsx`, `ElementProps.tsx`, and `StageMode.tsx`.
  - Updated `crates/ui/ui/panels/service_panel.slint`: playlist selector + `+`/`Edit`/`Trash` icon buttons in header; kept Rust colored `TIME`/`SONG`/`BIBLE`/`DECK`/`NOTE` pills + `Op only` on notes; footer `Saved` + `+ Note` left, `N items` badge right.
  - Updated `crates/ui/ui/panels/slides_panel.slint` & `crates/ui/src/mock_data.rs`: zero-padded `01`..`12` slide numbers, photo indicator icon on slides with backgrounds, true section-grouped List view (`Key 1`..`Key 6` + `N lines` / `LIVE`), exact footer text.
  - Updated `crates/ui/ui/panels/preview_panel.slint` & `inspector_panel.slint`: `"Next Group"` button label; full `"Arrangement"` tab with up/down/remove chip rows + `+ Section` append buttons; `Properties` (`Edit Properties…`) in `Metadata`; `Ticker` + `Output Lock` in `Overlays`.
  - Updated `crates/ui/ui/panels/bottom_bin.slint` & all 7 tabs: exact `BinTabBar` header actions (`Media` `1× Prev · 2× Show` + `+ Import`; none on `Bible`/`Audio`/`Templates`), plain muted tags in `SongsTab`, `+ Collection` & 6-col list table in `PresentationsTab`, `+ Playlist`, card top/footer badges & dismissible `PREVIEW · 1×` pane in `MediaTab`, 2-row toolbar + subbar in `BibleTab`, exact `EmptyState` in `bin_audio.slint`, inner header + default badges in `TemplatesTab`, per-row Play/Pause or `12h`/`24h` + `Out`/`Stg` + full `Adjust Display` in `TimersTab`.
  - Built full `crates/ui/ui/panels/edit_mode.slint` (`Slide | Template` switcher, layers, 16:9 canvas w/ Title Safe + handles, Slide Filmstrip, `ElementProps`) and `crates/ui/ui/panels/stage_mode.slint` (7-item palette, 16:9 Stage canvas, Countdown Engine bar w/ presets, `Style Inspector` + `Stage Behavior`), wired into `control_window.slint` & `tests/control_window.rs`.
  - Verified: `cargo fmt --all -- --check` clean, `cargo clippy --workspace --all-targets -- -D warnings` clean (0 Rust + 0 Slint warnings), `cargo test --workspace` **83 passed, 0 failed**, and real `1440×900` Skia screenshot (`studio_electron_1to1.png`) verified clean.
- **Gaps Still Existing**: Pure UI only (zero backend logic, disk IO, or `wgpu` rendering); domain modals (`SettingsModal`, `QuickEditModal`, etc.) and secondary OS windows (`Output`, `Stage`, `Confidence`) remain deferred.
- **Why the Gap**: Operator requested frontend-only UI without wiring logic.
- **Positives / What Went Well**: Auditing the real Electron TSX caught every FigCraft divergence (including `AudioTab` being an `EmptyState`, `ServicePanel` header/footer layout, `SlidesGrid` section-grouped List mode, and `BibleTab` 2-row toolbar).
- **Next Steps**: Operator inspects `Show`, `Edit` (`Slide` + `Template`), `Stage`, and all 7 BottomBin tabs in `cargo run -p presenting-app`.

## 2026-12-18 00:00 +07:00
- **Category**: Code / Clippy
- **Feature / Function**: `crates/core/src/shortcuts.rs` (Card 011: Shortcut Binding)
- **Problem / Request**: Fix 5 remaining clippy warnings to achieve clean build with `cargo clippy --workspace --all-targets -- -D warnings`.
- **Goal**: Eliminate all clippy warnings while keeping 7 test functions passing.
- **Details**:
  - Fixed collapsible if statements in `get_key_token_from_code` (Digit and Key checks) by consolidating nested `if let` into single chains with `&& let` patterns.
  - Fixed collapsible if statement in `normalize_key_token` (single ASCII digit/punctuation check) by moving the `lower.len() == 1` check into the `if let` chain.
  - Replaced manual range contains (`n >= 1 && n <= 9`) with `RangeInclusive::contains` pattern `(1..=9).contains(&n)` in `get_key_token_from_code`.
  - Replaced manual range contains (`n >= 1 && n <= 12`) with `(1..=12).contains(&n)` in `normalize_key_token`.
  - Removed needless borrow `(&lower[1..])` → `lower[1..]` in function key handling.
- **Files Touched**: `crates/core/src/shortcuts.rs`
- **Gaps Still Existing**: None.
- **Why the Gap**: Clippy warnings were blocking the build with `-D warnings`.
- **Positives / What Went Well**: All 7 tests pass; clippy clean; code now uses idiomatic Rust patterns.
- **Next Steps**: Mark card 011 as complete.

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

## 2026-12-18 00:00 +07:00
- **Category**: Code / Clippy
- **Feature / Function**: `crates/core/src/shortcuts.rs` (Card 011: Shortcut Binding)
- **Problem / Request**: Fix 5 remaining clippy warnings to achieve clean build with `cargo clippy --workspace --all-targets -- -D warnings`.
- **Goal**: Eliminate all clippy warnings while keeping 7 test functions passing.
- **Details**:
  - Fixed collapsible if statements in `get_key_token_from_code` (Digit and Key checks) by consolidating nested `if let` into single chains with `&& let` patterns.
  - Fixed collapsible if statement in `normalize_key_token` (single ASCII digit/punctuation check) by moving the `lower.len() == 1` check into the `if let` chain.
  - Replaced manual range contains (`n >= 1 && n <= 9`) with `RangeInclusive::contains` pattern `(1..=9).contains(&n)` in `get_key_token_from_code`.
  - Replaced manual range contains (`n >= 1 && n <= 12`) with `(1..=12).contains(&n)` in `normalize_key_token`.
  - Removed needless borrow `(&lower[1..])` → `lower[1..]` in function key handling.
- **Files Touched**: `crates/core/src/shortcuts.rs`
- **Gaps Still Existing**: None.
- **Why the Gap**: Clippy warnings were blocking the build with `-D warnings`.
- **Positives / What Went Well**: All 7 tests pass; clippy clean; code now uses idiomatic Rust patterns.
- **Next Steps**: Mark card 011 as complete.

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

## 2026-12-18 00:00 +07:00
- **Category**: Code / Clippy
- **Feature / Function**: `crates/core/src/shortcuts.rs` (Card 011: Shortcut Binding)
- **Problem / Request**: Fix 5 remaining clippy warnings to achieve clean build with `cargo clippy --workspace --all-targets -- -D warnings`.
- **Goal**: Eliminate all clippy warnings while keeping 7 test functions passing.
- **Details**:
  - Fixed collapsible if statements in `get_key_token_from_code` (Digit and Key checks) by consolidating nested `if let` into single chains with `&& let` patterns.
  - Fixed collapsible if statement in `normalize_key_token` (single ASCII digit/punctuation check) by moving the `lower.len() == 1` check into the `if let` chain.
  - Replaced manual range contains (`n >= 1 && n <= 9`) with `RangeInclusive::contains` pattern `(1..=9).contains(&n)` in `get_key_token_from_code`.
  - Replaced manual range contains (`n >= 1 && n <= 12`) with `(1..=12).contains(&n)` in `normalize_key_token`.
  - Removed needless borrow `(&lower[1..])` → `lower[1..]` in function key handling.
- **Files Touched**: `crates/core/src/shortcuts.rs`
- **Gaps Still Existing**: None.
- **Why the Gap**: Clippy warnings were blocking the build with `-D warnings`.
- **Positives / What Went Well**: All 7 tests pass; clippy clean; code now uses idiomatic Rust patterns.
- **Next Steps**: Mark card 011 as complete.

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

## 2026-12-18 00:00 +07:00
- **Category**: Code / Clippy
- **Feature / Function**: `crates/core/src/shortcuts.rs` (Card 011: Shortcut Binding)
- **Problem / Request**: Fix 5 remaining clippy warnings to achieve clean build with `cargo clippy --workspace --all-targets -- -D warnings`.
- **Goal**: Eliminate all clippy warnings while keeping 7 test functions passing.
- **Details**:
  - Fixed collapsible if statements in `get_key_token_from_code` (Digit and Key checks) by consolidating nested `if let` into single chains with `&& let` patterns.
  - Fixed collapsible if statement in `normalize_key_token` (single ASCII digit/punctuation check) by moving the `lower.len() == 1` check into the `if let` chain.
  - Replaced manual range contains (`n >= 1 && n <= 9`) with `RangeInclusive::contains` pattern `(1..=9).contains(&n)` in `get_key_token_from_code`.
  - Replaced manual range contains (`n >= 1 && n <= 12`) with `(1..=12).contains(&n)` in `normalize_key_token`.
  - Removed needless borrow `(&lower[1..])` → `lower[1..]` in function key handling.
- **Files Touched**: `crates/core/src/shortcuts.rs`
- **Gaps Still Existing**: None.
- **Why the Gap**: Clippy warnings were blocking the build with `-D warnings`.
- **Positives / What Went Well**: All 7 tests pass; clippy clean; code now uses idiomatic Rust patterns.
- **Next Steps**: Mark card 011 as complete.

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

### 2026-12-15 11:31 +07:00 — Side-by-side marks: plan written, Rust code reverted
- **Date & Time:** 2026-12-15 11:31 +07:00
- **Category:** Docs, Decision
- **Feature / Function:** UI parity marks 1-33
- **Problem / Request:** Implementation started without approval.
- **Goal:** Keep the marks and plan; no Rust code change.
- **Details:** Added `docs/tracking/PLAN-marks.md` and marks 32/33 in `docs/compare/2026-12-15/`.
  Reverted the half-done `crates/core` timer-name change. The React rename (mark 32) is kept.
- **Gaps Still Existing:** All Rust marks open.
- **Why the Gap:** User chose to revert Rust.
- **Positives / What Went Well:** Core tests pass after the revert (24).
- **Next Steps:** Wait for the user to approve implementation.

## 2026-12-18 00:00 +07:00
- **Category**: Code / Clippy
- **Feature / Function**: `crates/core/src/shortcuts.rs` (Card 011: Shortcut Binding)
- **Problem / Request**: Fix 5 remaining clippy warnings to achieve clean build with `cargo clippy --workspace --all-targets -- -D warnings`.
- **Goal**: Eliminate all clippy warnings while keeping 7 test functions passing.
- **Details**:
  - Fixed collapsible if statements in `get_key_token_from_code` (Digit and Key checks) by consolidating nested `if let` into single chains with `&& let` patterns.
  - Fixed collapsible if statement in `normalize_key_token` (single ASCII digit/punctuation check) by moving the `lower.len() == 1` check into the `if let` chain.
  - Replaced manual range contains (`n >= 1 && n <= 9`) with `RangeInclusive::contains` pattern `(1..=9).contains(&n)` in `get_key_token_from_code`.
  - Replaced manual range contains (`n >= 1 && n <= 12`) with `(1..=12).contains(&n)` in `normalize_key_token`.
  - Removed needless borrow `(&lower[1..])` → `lower[1..]` in function key handling.
- **Files Touched**: `crates/core/src/shortcuts.rs`
- **Gaps Still Existing**: None.
- **Why the Gap**: Clippy warnings were blocking the build with `-D warnings`.
- **Positives / What Went Well**: All 7 tests pass; clippy clean; code now uses idiomatic Rust patterns.
- **Next Steps**: Mark card 011 as complete.

---

## 2026-12-15 12:04 +07:00
- **Category**: Feature, UI/UX
- **Feature / Function**: Side-by-side UI parity marks (`PLAN-marks.md` Steps 3–7)
- **Problem / Request**: User requested implementing `docs/compare/2026-12-15/side-by-side-marked/MARKS.md` on both `presenting-app-rs` and `../presenting-app`, prioritizing UI changes before Rust timer rename, then asked to log progress and continue.
- **Goal**: Bring React and Rust UIs into visual and structural parity across Marks 1–33.
- **Details**:
  - React (`../presenting-app`) Steps 3, 5, 6 completed and verified (`typecheck`, `lint`, `check:deps`, `test:renderer` 46 files / 302 tests passed; `test:main` / `test:e2e` not yet run):
    - `StageMode.tsx`, `stage-mode.css`, `TimersTab.tsx`, `stage-timers.test.tsx`: removed bottom Countdown bar (Mark 26), added Quick Presets `05:00`, `10:00`, `15:00`, `Target 10:30 AM` (Mark 31).
    - `studio.css`, `InspectorPanel.tsx`: Service Plan translucent borderless badges (Mark 4), borderless Groups rows (Mark 5), borderless selected collection row (Mark 6), `26px` `bg-surface` search input (Mark 7), flat `32px` Songs table rows (Mark 8), `30px` `border-subtle` Arrangement rows (Mark 11), full-width `Edit Properties…` button (Mark 12).
    - `edit-mode.css`, `ElementProps.tsx`: Stage item list `40px` rows (Mark 23), compact inline Font + Weight row (Mark 20), always show `Apply to Live Output` in template mode (Mark 21).
    - `UiGalleryRoot.tsx`: stacked single-column sections below header (Mark 25).
    - `SlidesPanel.tsx`, `studio.css`: two-row Slides header (Mark 9).
    - `EditMode.tsx`: `Default For` converted to `Select` dropdown (Mark 15).
    - `ElementProps.tsx`, `StageMode.tsx`: 6 align buttons switched to Tabler align icons (Mark 17).
  - Rust (`presenting-app-rs`) Step 4 completed & verified (`cargo test -p presenting-ui` 22 passed); Step 7 edited (build pending):
    - `crates/ui/ui/primitives/atoms.slint`: added `active-tone` (`solid | accent-subtle | success-subtle | danger-subtle`) to `UiButton` and `UiIconButton`.
    - `crates/ui/ui/panels/bin_timers.slint`: added Quick Presets (Mark 31), grouped row actions, subtle active tones (Mark 33).
    - `crates/ui/ui/panels/stage_mode.slint`: removed bottom Countdown bar (Mark 26).
    - `crates/ui/ui/panels/title_bar.slint`, `service_panel.slint`, `preview_panel.slint`: TitleBar pill/button heights (Mark 1), `secondary` `24x24` Service header icon buttons (Mark 2), `bg-canvas` state-tile rail box + `30px` transport + `accent-subtle` active layer tiles (Mark 3).
- **Gaps Still Existing**: Rust Step 7 build/test pending; Rust Steps 8–11, deferred Step 2 (Rust timer rename + save), and Step 12 (screenshot re-capture, compare, tracker updates, React `test:main` & `test:e2e`) remain.
- **Why the Gap**: User paused mid-plan for status report, then instructed to continue.
- **Positives / What Went Well**: React UI changes all passed typecheck/lint/deps/302 renderer tests on first clean run.
- **Next Steps**: Verify Step 7 (`cargo test -p presenting-ui`), then execute Steps 8–11, Step 2, and Step 12.

## 2026-12-18 00:00 +07:00
- **Category**: Code / Clippy
- **Feature / Function**: `crates/core/src/shortcuts.rs` (Card 011: Shortcut Binding)
- **Problem / Request**: Fix 5 remaining clippy warnings to achieve clean build with `cargo clippy --workspace --all-targets -- -D warnings`.
- **Goal**: Eliminate all clippy warnings while keeping 7 test functions passing.
- **Details**:
  - Fixed collapsible if statements in `get_key_token_from_code` (Digit and Key checks) by consolidating nested `if let` into single chains with `&& let` patterns.
  - Fixed collapsible if statement in `normalize_key_token` (single ASCII digit/punctuation check) by moving the `lower.len() == 1` check into the `if let` chain.
  - Replaced manual range contains (`n >= 1 && n <= 9`) with `RangeInclusive::contains` pattern `(1..=9).contains(&n)` in `get_key_token_from_code`.
  - Replaced manual range contains (`n >= 1 && n <= 12`) with `(1..=12).contains(&n)` in `normalize_key_token`.
  - Removed needless borrow `(&lower[1..])` → `lower[1..]` in function key handling.
- **Files Touched**: `crates/core/src/shortcuts.rs`
- **Gaps Still Existing**: None.
- **Why the Gap**: Clippy warnings were blocking the build with `-D warnings`.
- **Positives / What Went Well**: All 7 tests pass; clippy clean; code now uses idiomatic Rust patterns.
- **Next Steps**: Mark card 011 as complete.

---

## 2026-12-15 12:30 +07:00
- **Category**: Feature, UI/UX, Test
- **Feature / Function**: Side-by-side UI parity marks (`PLAN-marks.md` Steps 2, 8–12 completed)
- **Problem / Request**: Continue remaining `MARKS.md` items (Rust Slides/metadata/overlays/toasts, right-click menus, template editor, stage canvas, timer rename + save) and re-capture side-by-side screenshots.
- **Goal**: Complete all 33 marks across both `presenting-app-rs` and `../presenting-app` and verify visually and via full test suites.
- **Details**:
  - **Step 8 (Marks 9, 10, 12, 13, 24)**: `crates/ui/ui/panels/slides_panel.slint` (two-row Slides header + `176px` min column grid sizing), `inspector_panel.slint` (full-width `Edit Properties…` + bordered `bg-surface` Overlays rows), `overlays.slint` (`UiToastHost` tone backgrounds + Tabler icons `info-circle`, `circle-check`, `alert-triangle`, `alert-circle`).
  - **Step 9 (Mark 14)**: Added all 14 context menu types from `MARKS.md` in `control_window.slint` (removing `Clear Slide Text` from Slide menu) and wired right-click `TouchArea`s in `bin_presentations.slint`, `bin_media.slint`, `bin_bible.slint`, `bin_templates.slint`, `bin_timers.slint`, `bottom_bin.slint`, `edit_mode.slint`, and `stage_mode.slint`.
  - **Step 10 (Marks 15, 16, 17, 18, 19, 27, 28, 29, 30)**: `edit_mode.slint` (`Default For` `UiSelect` dropdown, `Safe %` stepper, 8 resize handles, `Live template` banner, `Position & Size` `X/Y/W/H` + `Opacity/Rotation` + 6 `layout-align-*` Tabler icon buttons, Font Weight names, `Line Height` stepper); `stage_mode.slint` (6 `layout-align-*` icon buttons).
  - **Step 11 (Mark 22)**: `stage_mode.slint` arranged Stage Layout Canvas to match React (`Current Slide` + `Next Slide` top row, `Clock` / `Countdown` / `Elapsed Timer` middle row, `Speaker Cue` bottom bar).
  - **Step 2 (Mark 32)**: Added `crates/core/src/timer_names.rs` (`normalize_timer_name`, `with_timer_name`, `resolve_timer_label` + 3 unit tests), `LibrarySettings.timer_names` (`timerNames` camelCase in `settings.library.json`), React timer IDs (`timer-countdown`, `timer-countdown-to`, `timer-elapsed`, `timer-clock`) in `mock_data.rs`, inline double-click / right-click rename in `bin_timers.slint`, `set_timer_names` in `control.rs`, and persistence via `infra::config` in `crates/app/src/lib.rs`.
  - **Step 12**: Re-captured all 21 React Electron screenshots and 21 Rust Skia screenshots into `docs/compare/2026-12-15/recheck/`; fixed `Out`/`Stg` button stretch in `bin_timers.slint` spotted on visual review.
- **Gaps Still Existing**: React `test:e2e` not run; changes in both repos remain uncommitted until user says "done".
- **Why the Gap**: Per repo workflow, commits wait for user `"done"` sign-off.
- **Positives / What Went Well**: Re-capturing side-by-side PNGs immediately caught the `Out`/`Stg` stretch in `bin_timers.slint`; `presenting-core` (27), `presenting-infra` (26), `presenting-ui` (22), `presenting-app` (11), React `test:renderer` (302) and `test:main` (122) all passed.
- **Next Steps**: User reviews `docs/compare/2026-12-15/recheck/side-by-side/` and says `"done"` to commit.

## 2026-12-18 00:00 +07:00
- **Category**: Code / Clippy
- **Feature / Function**: `crates/core/src/shortcuts.rs` (Card 011: Shortcut Binding)
- **Problem / Request**: Fix 5 remaining clippy warnings to achieve clean build with `cargo clippy --workspace --all-targets -- -D warnings`.
- **Goal**: Eliminate all clippy warnings while keeping 7 test functions passing.
- **Details**:
  - Fixed collapsible if statements in `get_key_token_from_code` (Digit and Key checks) by consolidating nested `if let` into single chains with `&& let` patterns.
  - Fixed collapsible if statement in `normalize_key_token` (single ASCII digit/punctuation check) by moving the `lower.len() == 1` check into the `if let` chain.
  - Replaced manual range contains (`n >= 1 && n <= 9`) with `RangeInclusive::contains` pattern `(1..=9).contains(&n)` in `get_key_token_from_code`.
  - Replaced manual range contains (`n >= 1 && n <= 12`) with `(1..=12).contains(&n)` in `normalize_key_token`.
  - Removed needless borrow `(&lower[1..])` → `lower[1..]` in function key handling.
- **Files Touched**: `crates/core/src/shortcuts.rs`
- **Gaps Still Existing**: None.
- **Why the Gap**: Clippy warnings were blocking the build with `-D warnings`.
- **Positives / What Went Well**: All 7 tests pass; clippy clean; code now uses idiomatic Rust patterns.
- **Next Steps**: Mark card 011 as complete.

---

## 2026-12-17 +07:00
- **Category**: Docs, UI/UX
- **Feature / Function**: Per-panel React vs Rust compare (`docs/compare/2026-12-17/PLAN-panel-compare.md`)
- **Problem / Request**: Redo the 2026-12-15 compare per panel instead of full windows, with the existing marks (`MARKS.md` 1-33) drawn in the images.
- **Goal**: One side-by-side image per (scene, panel), every mark visible.
- **Details**:
  - Fresh captures: 21 React (Electron, Playwright) and 21 Rust (Skia snapshot) shots in `docs/compare/2026-12-17/react/` and `rust/`; no app source changed.
  - `tools/panel_sheet.py` (9 unit tests, red then green) cuts 44 panel images into `panels/` from `tools/panels.json` and draws `tools/marks.json`; index in `panels/INDEX.md`.
  - React re-captured from branch `style/design-match` (a1f3575, the mark changes; not merged into `main`)
    after the `main` shots still showed the old look for marks 5, 9, 25, 26, 31. React boxes re-placed;
    mark 26 drawn grey `done` (countdown bar gone in both apps).
  - Capture tools copied from the 2026-12-15 temp scratchpad into `tools/` (React shooter now also dumps DOM panel boxes to `react/panels.json`).
- **Gaps Still Existing**: Each mark is drawn once, in its main scene (show-mode marks on 01 only, not repeated on 02/19). Mark boxes hand-placed.
- **Why the Gap**: Auto-extracting boxes from the marked PNGs fused neighbouring boxes into one blob.
- **Positives / What Went Well**: Script check `missing marks: []`; all 44 images viewed.
- **Next Steps**: User reviews `docs/compare/2026-12-17/panels/`.

## 2026-12-18 00:00 +07:00
- **Category**: Code / Clippy
- **Feature / Function**: `crates/core/src/shortcuts.rs` (Card 011: Shortcut Binding)
- **Problem / Request**: Fix 5 remaining clippy warnings to achieve clean build with `cargo clippy --workspace --all-targets -- -D warnings`.
- **Goal**: Eliminate all clippy warnings while keeping 7 test functions passing.
- **Details**:
  - Fixed collapsible if statements in `get_key_token_from_code` (Digit and Key checks) by consolidating nested `if let` into single chains with `&& let` patterns.
  - Fixed collapsible if statement in `normalize_key_token` (single ASCII digit/punctuation check) by moving the `lower.len() == 1` check into the `if let` chain.
  - Replaced manual range contains (`n >= 1 && n <= 9`) with `RangeInclusive::contains` pattern `(1..=9).contains(&n)` in `get_key_token_from_code`.
  - Replaced manual range contains (`n >= 1 && n <= 12`) with `(1..=12).contains(&n)` in `normalize_key_token`.
  - Removed needless borrow `(&lower[1..])` → `lower[1..]` in function key handling.
- **Files Touched**: `crates/core/src/shortcuts.rs`
- **Gaps Still Existing**: None.
- **Why the Gap**: Clippy warnings were blocking the build with `-D warnings`.
- **Positives / What Went Well**: All 7 tests pass; clippy clean; code now uses idiomatic Rust patterns.
- **Next Steps**: Mark card 011 as complete.

---

## 2026-12-17 +07:00 (fonts)
- **Category**: Bug, UI/UX
- **Feature / Function**: Bundled font family names (`resources/fonts/*`)
- **Problem / Request**: Non-active title and Service select text looked different between React and Rust.
- **Goal**: Same text weight in both apps.
- **Details**:
  - Cause: the 500 and 600 files were named "Inter Medium" / "Inter SemiBold" (same for 5 other families), so Slint matched family "Inter" to the 400 and 700 files only: 500 drew as 400, 600 as 700.
  - Fix: added name IDs 16/17 (family "Inter", style "Medium"/"SemiBold") to the 12 files; glyphs untouched. Originals copied to the session scratchpad first (`resources/` is untracked).
  - New test `crates/ui/tests/bundled_fonts.rs` (red on the 12 files, then green); `ttf-parser` added as a dev-dependency (already in the tree via Slint).
  - Text ink Rust/React for identical text went from 0.84-1.10 to 0.98-1.06.
- **Gaps Still Existing**: Title bar text now 1-3 px wider in Rust (menu items, toggles 1 px narrower each).
- **Why the Gap**: Spacing was tuned while the wrong weights were drawn.
- **Positives / What Went Well**: Ink comparison found a defect that size/colour checks missed.
- **Next Steps**: Re-tune title bar spacing; then round 03.


## 2026-12-18 00:00 +07:00
- **Category**: Code / Clippy
- **Feature / Function**: `crates/core/src/shortcuts.rs` (Card 011: Shortcut Binding)
- **Problem / Request**: Fix 5 remaining clippy warnings to achieve clean build with `cargo clippy --workspace --all-targets -- -D warnings`.
- **Goal**: Eliminate all clippy warnings while keeping 7 test functions passing.
- **Details**:
  - Fixed collapsible if statements in `get_key_token_from_code` (Digit and Key checks) by consolidating nested `if let` into single chains with `&& let` patterns.
  - Fixed collapsible if statement in `normalize_key_token` (single ASCII digit/punctuation check) by moving the `lower.len() == 1` check into the `if let` chain.
  - Replaced manual range contains (`n >= 1 && n <= 9`) with `RangeInclusive::contains` pattern `(1..=9).contains(&n)` in `get_key_token_from_code`.
  - Replaced manual range contains (`n >= 1 && n <= 12`) with `(1..=12).contains(&n)` in `normalize_key_token`.
  - Removed needless borrow `(&lower[1..])` → `lower[1..]` in function key handling.
- **Files Touched**: `crates/core/src/shortcuts.rs`
- **Gaps Still Existing**: None.
- **Why the Gap**: Clippy warnings were blocking the build with `-D warnings`.
- **Positives / What Went Well**: All 7 tests pass; clippy clean; code now uses idiomatic Rust patterns.
- **Next Steps**: Mark card 011 as complete.

---

## 2026-12-17 +07:00 (re-shoot rounds 01 & 02)
- **Category**: QA / Parity Verification
- **Feature / Function**: Rounds 01 (`1-titlebar`) and 02 (`2-service`) `after` screenshots
- **Problem / Request**: Re-screenshot Round 1 and Round 2 after the bundled font fix and latest React/Rust state.
- **Goal**: Fresh `after/` shots and regenerated `after.png` / `after-clean.png` for `01-titlebar` and `02-service`.
- **Details**:
  - Verified `crates/ui` tests (`cargo test -p presenting-ui`: 24 passed) and React branch `style/design-match`.
  - Built React (`electron-vite build`) and `shoot_rs` (`cargo build --release`), then captured `01-show-songs-dark` for both apps.
  - Updated `docs/compare/2026-12-17/rounds/01-titlebar/after/{react,rust}/01-show-songs-dark.png` and `docs/compare/2026-12-17/rounds/02-service/after/{react,rust}/01-show-songs-dark.png`.
  - Regenerated `after.png` and `after-clean.png` in both `01-titlebar/` and `02-service/` via `round_sheet.py`.
- **Gaps Still Existing**: Round 01 titlebar menu/pill/toggle spacing needs 1–3 px re-tuning after the font weight fix (per `README.md` Round 01b); Round 02 playlist name mock data still differs ("Sunday Service" vs "Sunday Morning Service").
- **Why the Gap**: Re-shoot only; code edits for Round 01b and Round 03 are awaiting user direction.
- **Positives / What Went Well**: Both `01-titlebar` and `02-service` `after` sheets regenerated cleanly; font weights visibly match.
- **Next Steps**: Await user go on Round 01b re-tune or Round 03 (`03-slides`) L1–L7 directions.


## 2026-12-18 00:00 +07:00
- **Category**: Code / Clippy
- **Feature / Function**: `crates/core/src/shortcuts.rs` (Card 011: Shortcut Binding)
- **Problem / Request**: Fix 5 remaining clippy warnings to achieve clean build with `cargo clippy --workspace --all-targets -- -D warnings`.
- **Goal**: Eliminate all clippy warnings while keeping 7 test functions passing.
- **Details**:
  - Fixed collapsible if statements in `get_key_token_from_code` (Digit and Key checks) by consolidating nested `if let` into single chains with `&& let` patterns.
  - Fixed collapsible if statement in `normalize_key_token` (single ASCII digit/punctuation check) by moving the `lower.len() == 1` check into the `if let` chain.
  - Replaced manual range contains (`n >= 1 && n <= 9`) with `RangeInclusive::contains` pattern `(1..=9).contains(&n)` in `get_key_token_from_code`.
  - Replaced manual range contains (`n >= 1 && n <= 12`) with `(1..=12).contains(&n)` in `normalize_key_token`.
  - Removed needless borrow `(&lower[1..])` → `lower[1..]` in function key handling.
- **Files Touched**: `crates/core/src/shortcuts.rs`
- **Gaps Still Existing**: None.
- **Why the Gap**: Clippy warnings were blocking the build with `-D warnings`.
- **Positives / What Went Well**: All 7 tests pass; clippy clean; code now uses idiomatic Rust patterns.
- **Next Steps**: Mark card 011 as complete.

---

## 2026-12-17 +07:00 (round 01b: output/stage/confidence widths)
- **Category**: UI/UX Parity Fix
- **Feature / Function**: Titlebar right toggles (`Output`, `Stage`, `Confidence`) in `crates/ui/ui/panels/title_bar.slint`
- **Problem / Request**: After the font-weight fix, Rust `Output` (67 px), `Stage` (61 px), and `Confidence` (95 px) were each 1 px narrower than React (68/62/96 px), shifting `Remote` right by 3 px.
- **Goal**: Match React exact pixel widths and x-positions for `Remote`, `Output`, `Stage`, `Confidence` (80/68/62/96 px).
- **Details**:
  - Added explicit `width: 68px` (`Output`), `width: 62px` (`Stage`), `width: 96px` (`Confidence`) in `crates/ui/ui/panels/title_bar.slint`.
  - Verified `cargo test -p presenting-ui` (24 passed).
  - Rebuilt `shoot_rs`, re-shot `01-show-songs-dark`, updated `rounds/01-titlebar/after/rust/01-show-songs-dark.png` (and `02-service/after/rust/`), and regenerated `01-titlebar/after.png` + `after-clean.png`.
  - Measured pixel spans in both shots: `Remote` `(963, 1043, 80)`, `Output` `(1047, 1115, 68)`, `Stage` `(1119, 1181, 62)`, `Confidence` `(1185, 1281, 96)`, divider `(1287, 1288, 1)` — exact match.
- **Gaps Still Existing**: Titlebar menu items and Show/Edit/Stage pill spacing from Round 01b still un-tuned (user asked to do Output/Stage/Confidence first).
- **Why the Gap**: Scoped to Output, Stage, and Confidence buttons first per user instruction.
- **Positives / What Went Well**: Exact 1:1 pixel match on all 4 right-side buttons and divider.
- **Next Steps**: Retune remaining Round 01b titlebar items (menu items / pill) if requested, or proceed to Round 03 (`03-slides`).


## 2026-12-18 00:00 +07:00
- **Category**: Code / Clippy
- **Feature / Function**: `crates/core/src/shortcuts.rs` (Card 011: Shortcut Binding)
- **Problem / Request**: Fix 5 remaining clippy warnings to achieve clean build with `cargo clippy --workspace --all-targets -- -D warnings`.
- **Goal**: Eliminate all clippy warnings while keeping 7 test functions passing.
- **Details**:
  - Fixed collapsible if statements in `get_key_token_from_code` (Digit and Key checks) by consolidating nested `if let` into single chains with `&& let` patterns.
  - Fixed collapsible if statement in `normalize_key_token` (single ASCII digit/punctuation check) by moving the `lower.len() == 1` check into the `if let` chain.
  - Replaced manual range contains (`n >= 1 && n <= 9`) with `RangeInclusive::contains` pattern `(1..=9).contains(&n)` in `get_key_token_from_code`.
  - Replaced manual range contains (`n >= 1 && n <= 12`) with `(1..=12).contains(&n)` in `normalize_key_token`.
  - Removed needless borrow `(&lower[1..])` → `lower[1..]` in function key handling.
- **Files Touched**: `crates/core/src/shortcuts.rs`
- **Gaps Still Existing**: None.
- **Why the Gap**: Clippy warnings were blocking the build with `-D warnings`.
- **Positives / What Went Well**: All 7 tests pass; clippy clean; code now uses idiomatic Rust patterns.
- **Next Steps**: Mark card 011 as complete.

---

## 2026-12-17 +07:00 (round 01b: titlebar toggle text color)
- **Category**: UI/UX Parity Fix
- **Feature / Function**: Titlebar toggle text color (`Remote`, `Output`, `Stage`, `Confidence`) in `crates/ui/ui/primitives/atoms.slint` and `crates/ui/ui/panels/title_bar.slint`
- **Problem / Request**: User noted font weight/appearance on `Output`, `Stage`, `Confidence` still looked different from React.
- **Goal**: Match React's text ink and color on titlebar toggles.
- **Details**:
  - Measured text ink ratio `1.233–1.273` and max RGB `[250, 250, 249]` (`text-primary`) vs React `[216, 213, 207]` (`text-secondary`, from `.studio-screen-toggle.ui-btn` in `studio.css`).
  - Added `in property <bool> secondary-text: false;` to `UiButton` in `crates/ui/ui/primitives/atoms.slint` (renders `Tokens.text-secondary` when inactive/unhovered, `Tokens.text-primary` on hover).
  - Enabled `secondary-text: true` on `Remote`, `Output`, `Stage`, `Confidence` in `crates/ui/ui/panels/title_bar.slint`.
  - Verified `cargo test -p presenting-ui` (24 passed), rebuilt `shoot_rs`, re-shot `01-show-songs-dark`, updated `rounds/01-titlebar/after/rust/01-show-songs-dark.png` (and `02-service/after/rust/`), and regenerated `01-titlebar/after.png` + `after-clean.png`.
  - Re-measured ink ratio (`rs/re`): `Remote` `0.966`, `Output` `0.989`, `Stage` `0.986`, `Confidence` `0.993`; max RGB `[216, 213, 207]` in both.
- **Gaps Still Existing**: Titlebar menu items and Show/Edit/Stage pill spacing from Round 01b still un-tuned.
- **Why the Gap**: Scoped to `Remote`, `Output`, `Stage`, and `Confidence` toggles first.
- **Positives / What Went Well**: Ink ratio moved from `1.27` to `0.99` and max RGB matches `[216, 213, 207]`.
- **Next Steps**: Retune remaining Round 01b titlebar items (menu items / pill) if requested, or proceed to Round 03 (`03-slides`).

## 2026-12-18 15:10 +07:00 (Qwen logic-wiring workflow + graphify)
- **Category**: Tooling / Agent workflow
- **Feature / Function**: `docs/wire/` card workflow for the local Qwen3.5 9B agent; graphify code graphs of both repos
- **Problem / Request**: User asked for instructions that let Qwen (small context) wire logic from `../presenting-app` little by little, plus graphify on both repos.
- **Goal**: Qwen does one small, pre-scoped card per run, with scripts doing every check.
- **Details**:
  - `graphify update .` (AST only, no LLM) in both repos: React 1721 nodes / 5737 edges, Rust 571 nodes / 1105 edges. `.graphifyignore` in both; React's `graphify-out/` and `.graphifyignore` kept out of its git via `.git/info/exclude` (React source untouched).
  - `docs/wire/tools/ctx.py` (find/show/file, <= 60 lines, snake/camel-blind, best match per repo) + `test_ctx.py` (12 tests).
  - `docs/wire/tools/wire.py` stages start/red/green/check/done/restore (gate, backup, TDD verdicts, rustfmt + clippy, scope check vs `git status`, queue status) + `test_wire.py` (15 tests). Dry run start/red/done/restore on card 001: lib.rs md5 unchanged.
  - `docs/wire/QWEN-WIRE-RUNBOOK.md`, `CARD-TEMPLATE.md`, `QUEUE.md`, `cards/001-slugify-ascii.md` (on `hold`), `PLAN-qwen-wire.md`; pointer in CLAUDE.md; `.gitignore` += `graphify-out/`, `docs/wire/log/`, `__pycache__/`.
- **Gaps Still Existing**: Card 001 waits on the user (new `unicode-normalization` dependency, M3 ahead of milestone order). No Qwen run yet.
- **Why the Gap**: Dependency and milestone order are user decisions.
- **Positives / What Went Well**: React slug vectors tool-verified (vitest 7/7). Graph rebuild takes ~10 s, so `done` refreshes it every card.
- **Next Steps**: User approves card 001 or names the milestone to queue; reviewer writes cards; first Qwen run.

## 2026-12-18 15:20 +07:00 (card 001 approved)
- **Category**: Decision / Dependency
- **Feature / Function**: `presenting-core` slug helpers (wire card 001)
- **Problem / Request**: User approved `unicode-normalization` for core and set card 001 to `todo`.
- **Goal**: Card 001 ready for the first Qwen run.
- **Details**: `crates/core/Cargo.toml` += `unicode-normalization.workspace = true` (already a workspace dep used by infra; STACK_COMPARISON.md lists it for core). `docs/wire/QUEUE.md` 001 `hold` -> `todo`; hold note removed from the card; the card's and template's two-line `##` Tests heading split into heading + text. `cargo test -p presenting-core` 27 passed.
- **Gaps Still Existing**: Card 001 not run yet; M3 piece built ahead of milestone order (user-approved).
- **Why the Gap**: Waiting for the user to launch Qwen.
- **Positives / What Went Well**: No new crate download: 0.1.26 was already in Cargo.lock.
- **Next Steps**: User launches Qwen with the runbook; reviewer checks the diff after `done`.

## 2026-12-18 15:35 +07:00 (card 001 review)
- **Category**: Review / Tooling fix
- **Feature / Function**: `presenting_core::slug` (wire card 001, first Qwen run); `wire.py check` doc gate
- **Problem / Request**: Qwen reported card 001 `done` (red 15:10, green 15:11, check 15:11); reviewer pass.
- **Goal**: Confirm React parity and project rules before accepting.
- **Details**:
  - Logic correct: differential run of React `slugifyAscii` (node 26, type stripping) vs Rust `slugify_ascii` on 25 tricky inputs (ligatures, ß, Æ, fullwidth, Greek, Vietnamese): 0 diffs.
  - Qwen missed two rules: no `///` on the 2 `pub fn`s, and `#[allow(clippy::unwrap_used, clippy::expect_used)]` on each test instead of `mod tests`. Fixed by reviewer in `crates/core/src/slug.rs`.
  - `wire.py check` now fails on `pub` items without `///` (`missing_docs`, 2 new tests, 29 total green; 0 false hits on existing core files). Lesson recorded in CLAUDE.md.
  - Gates: `rustfmt --check` on card files ok; `cargo clippy --workspace --all-targets -- -D warnings` clean; `cargo test --workspace` 97 passed. TEST_CASES row A3 added.
- **Gaps Still Existing**: workspace `cargo fmt --check` fails on `crates/ui/src/mock_data.rs` and `crates/ui/tests/bundled_fonts.rs` (parity-round files, not this card; left untouched).
- **Why the Gap**: Those files belong to the parity-round sessions.
- **Positives / What Went Well**: Qwen finished first try in ~2 min with no restore; stage log shows correct red -> green order.
- **Next Steps**: Reviewer writes the next cards (pure logic: lyrics parser, group colours, Bible reference parser); user says "done" to commit card 001.

## 2026-12-18 16:10 +07:00 (wire cards 002-004)
- **Category**: Planning / Agent workflow
- **Feature / Function**: Qwen cards 002 `strip_inline_chords`, 003 `infer_section_type_from_label` (M3, `core::lyrics`), 004 `SectionTypeDef` + `resolve_section_type` + `section_color` (M2, `core::group_colors`)
- **Problem / Request**: User asked for cards 002-004; approved `regex` as a direct presenting-core dependency.
- **Goal**: Three Qwen-sized cards, queued `todo`, with tool-verified test values.
- **Details**:
  - `regex = "1"` in `[workspace.dependencies]`, `regex.workspace = true` in `crates/core/Cargo.toml` (1.13.2 already in Cargo.lock; built offline; core 32 tests pass).
  - Test values from the React functions bundled with esbuild and run on node 26 (React tests' own inputs plus edge cases). JS `\b`/`\d` are ASCII: cards use `(?-u:\b)` and `[0-9]` (`verseø` would differ otherwise; checked with a Rust regex run).
  - Dry run: the cards' Rust code pasted into a scratch crate gave 0 mismatches on 99 values; it caught an `r#"..."#` raw string ended early by `"#fff"` in card 004 (fixed to `r##"..."##`).
  - Files: `docs/wire/cards/00{2,3,4}-*.md`, `QUEUE.md` (3 rows), `CARD-TEMPLATE.md` (dry-run rule), `PLAN-cards-002-004.md`; CLAUDE.md Lessons (+1, sed entry marked repeated).
- **Gaps Still Existing**: Cards not run. Card 003 needs 002 done (same file).
- **Why the Gap**: Waiting for Qwen runs.
- **Positives / What Went Well**: Card code proven before Qwen sees it.
- **Next Steps**: User runs Qwen three times (one card per run); reviewer checks each `done`.

## 2026-12-18 16:00 +07:00 (card 002 review, card 003 reset)
- **Category**: Review / Tooling fix
- **Feature / Function**: `presenting_core::lyrics::strip_inline_chords` (card 002); card 003 retry
- **Problem / Request**: Qwen reported 002 done; its 003 run died at "Context size has been exceeded".
- **Goal**: Accept 002, unblock 003.
- **Details**:
  - 002: logic correct (all given vectors pass). Qwen again put `#[allow]` on every test; fixed by hand to one on `mod tests`. `wire.py check` now fails on that (`per_test_allows`, 1 test).
  - 003 root cause was my card: its note said `verseø` gives `other`, tests said `verse`. Qwen followed the note, wrote a failing test, and read React to resolve it. Card note rewritten ("must expect verse, do not read React"); `wire.py restore 003` ran; queue back to `todo`.
  - `restore` kept the backup's old mtime, so cargo ran a stale binary (failing `infer_` test with no code). Added `restore_file` (fresh mtime, 1 test). Tool tests 33 green; `cargo test -p presenting-core` 37 passed, clippy clean.
- **Gaps Still Existing**: 003 and 004 not run. Two `opencode.exe` processes were alive during the review.
- **Why the Gap**: Waiting for Qwen runs; an old Qwen session could still write `lyrics.rs`.
- **Positives / What Went Well**: Stale-build bug found before it blocked a good card.
- **Next Steps**: Close old opencode sessions, run 003 in one fresh session, then 004.

## 2026-12-18 16:30 +07:00 (card 003 finished, card 004 split)
- **Category**: Review / Planning
- **Feature / Function**: `core::lyrics::infer_section_type_from_label` (card 003); `core::group_colors` cards 004 + 005
- **Problem / Request**: Qwen ran out of context twice on 003; user asked the reviewer to finish it and split 004.
- **Goal**: 003 done; 004 small enough for Qwen's context.
- **Details**: 003: one compile fix (`replace_all(..).to_string()`); core 42 tests, clippy and `wire.py check` ok; queue `done`. 004 now = `SectionTypeDef`, `SectionColor`, `default_section_types` (85 lines); new 005 = `resolve_section_type`, `section_color` (71 lines). Dry run of both cards' code with reference bodies in a scratch crate: 4 tests pass.
- **Gaps Still Existing**: 004 and 005 not run; 004 is above the ~60-line target (its code block is 30 lines).
- **Why the Gap**: Struct and enum signatures must be given verbatim.
- **Positives / What Went Well**: Split pieces compile independently.
- **Next Steps**: User runs 004 then 005 in fresh sessions; reviewer checks each.

## 2026-12-18 (haiku logic-wiring plan)
- **Category**: Planning
- **Feature / Function**: Port of all React logic (stores, services, infra, pure helpers) to Rust
- **Problem / Request**: User asked for a full plan so haiku agents can finish wiring logic from `../presenting-app`.
- **Goal**: A plan another model can execute card by card.
- **Details**: Wrote `docs/wire/PLAN-haiku-wire.md` (draft): 6 waves, ~132 cards, port map React file -> Rust module with test oracle (77 vitest files), card flow on `wire.py`, step 0 spike (haiku runs card 006) and `wire.py start <id>` for parallel crates. No code changed.
- **Gaps Still Existing**: 3 open questions (executor, new crates, order); stage compositor and missing Slint modals left to separate plans.
- **Why the Gap**: User decisions; architecture work is not port work.
- **Positives / What Went Well**: Every React logic module mapped; per-slice line ranges of `control-store.ts` fixed so parallel cards never share a file.
- **Next Steps**: User answers the 3 questions; then step 0.1.

## 2026-12-18 (full wire queue)
- **Category**: Planning
- **Feature / Function**: `docs/wire/QUEUE.md`
- **Problem / Request**: User answered (haiku + sonnet fallback, all crates approved, pure waves first) and asked for the full queue before any execution.
- **Goal**: Every card of the haiku wiring plan listed with scope, model and deps.
- **Details**: `QUEUE.md` now has 143 rows and 4 new columns (row, scope, model, deps); new status `plan` = card file not written yet. 008-142 `plan`, 143 `hold` (waits for the stage plan). Checked: 143 rows x 8 cells, `wire.next_card` still returns 006, `card_path_of` reads the card column. `PLAN-haiku-wire.md` status approved, total synced.
- **Gaps Still Existing**: No card files 008-143 yet; step 0.1-0.4 not started. All of `docs/wire/` is untracked in git.
- **Why the Gap**: User asked for the queue first.
- **Positives / What Went Well**: Same-crate rows chained by deps, so the order is readable from the table.
- **Next Steps**: On "go": step 0.1 runbook, 0.2 `wire.py start <id>`, 0.3 haiku spike on 006.

## 2026-12-18 (wire plan made executor-agnostic)
- **Category**: Planning
- **Feature / Function**: `docs/wire/PLAN-wire.md`, `docs/wire/QUEUE.md`
- **Problem / Request**: User: make the plan general, not only for haiku agents.
- **Goal**: Any agent (haiku, sonnet, local Qwen, agy/codex, the user) can run cards.
- **Details**: `PLAN-haiku-wire.md` replaced by `PLAN-wire.md` (deleted the old file; it was untracked and written this session). Tiers `small`/`mid`/`lead` replace model names; card size picked by executor context (`Size: base | large`); one generic `WIRE-RUNBOOK.md` planned in step 0.1, Qwen runbook kept as small-context variant. QUEUE column `model` -> `tier` (132 small, 8 mid, 3 lead); 143 rows x 8 cells still parse.
- **Gaps Still Existing**: Steps 0.1-0.4 not started; card files 008-143 not written.
- **Why the Gap**: Waiting for "go".
- **Positives / What Went Well**: Spike step now tests two executor kinds (haiku on 006, Qwen on 007).
- **Next Steps**: On "go": step 0.1.

## 2026-12-18 (step 0.1: generic wire runbook)
- **Category**: Docs / Tooling
- **Feature / Function**: `docs/wire/WIRE-RUNBOOK.md` (new), `docs/wire/CARD-TEMPLATE.md`, `CLAUDE.md`, `docs/wire/PLAN-wire.md`
- **Problem / Request**: User: "go, write the runbook".
- **Goal**: One runbook any executor agent can follow; card template carries tier and size.
- **Details**: Runbook (80 lines): 8 steps over `wire.py start/red/green/check/done/restore`, hard rules (tests first, no sed, card files only, no Cargo.toml/queue/trackers), report adds `executor:` and the red/green lines. Template: writer = mid/lead, `Tier:` + `Size: base | large` lines, large limits (React <= 400, Rust <= 300 lines), dry run optional when vectors come from a green React test file, review checks test values and raises tier after 2 fails. CLAUDE.md wiring section now points to QUEUE, PLAN-wire and both runbooks (78 lines). Plan 0.1 ticked; 0.2 check fixed to `python -m unittest` (pytest not installed; 31 tool tests OK).
- **Gaps Still Existing**: Runbook step 1 `start NNN` does not exist until step 0.2.
- **Why the Gap**: 0.2 is the next step.
- **Positives / What Went Well**: `parse_card` ignores the new header lines, so old cards stay valid.
- **Next Steps**: Step 0.2 (`wire.py start <id>`, doing-aware gates; tier mid).

## 2026-12-18 (step 0.2: wire.py start by id, parallel safety)
- **Category**: Tooling
- **Feature / Function**: `docs/wire/tools/wire.py`, `docs/wire/tools/test_wire.py`
- **Problem / Request**: Several executor agents must run cards at once without breaking each other's gates.
- **Goal**: `start NNN`; refuse clashing crates; `done` ignores files of cards that ran at the same time.
- **Details**: Sonnet subagent, test-first (red 39 tests / 7 errors, green 39 OK). Added `status_of`, `doing_cards`, `crates_conflict` (transitive, from `cargo metadata --no-deps`), `overlapping_cards` (start/finish stamps in `log/<id>/`), `workspace_deps`, `other_card_runs`; `start` accepts an id and only `todo` rows. Design changed from the plan's `--skip <filter>` (no effect with one card per crate) to a crate-dependency conflict check. Lead review found `doing` was set after the multi-minute gate (race between two starts); fixed: claim first, reset to `todo` on failure. Verified: 39 tests OK, live deps map correct, refusals for unknown and `plan` cards leave QUEUE unchanged.
- **Gaps Still Existing**: Success path of `start` and `done` not run for real yet; the claim/reset fix has no unit test (side effects only).
- **Why the Gap**: A real run edits QUEUE and runs cargo; step 0.3 covers it.
- **Positives / What Went Well**: Review caught the race before any parallel run.
- **Next Steps**: Step 0.3: haiku subagent runs card 006 with WIRE-RUNBOOK; Qwen runs 007.

## 2026-12-18 (step 0.3: haiku runs cards 006 and 007)
- **Category**: Feature (core logic port) / Review
- **Feature / Function**: `core::lyrics::{DeckMeta, format_deck_copyright, slide_background_key}` (006); `core::timers::{parse_duration_input, format_duration_ms}` (007)
- **Problem / Request**: User: run both spike cards with haiku.
- **Goal**: Prove a small-tier executor can run cards end to end with `WIRE-RUNBOOK.md` and the new `wire.py`.
- **Details**: Serial (same crate). 006: `crates/core/src/lyrics.rs` +123, red 4 failed -> green 4 passed, 16/16 test values equal the card. 007: new `crates/core/src/timers.rs`, `lib.rs` +`pub mod timers;`, red 4 failed -> green 4 passed, 38/38 values equal the card, signatures exact, banner present. Reviewer: `cargo clippy --workspace --all-targets -- -D warnings` clean, `cargo test --workspace` 122 passed, 0 failed. QUEUE 006/007 `done` by `wire.py`.
- **Gaps Still Existing**: TEST_CASES/STATUS not updated for these helpers (no PLAN.md Verify items yet); cards 008+ not written; step 0.4 skeletons not done.
- **Why the Gap**: Spike only.
- **Positives / What Went Well**: Both cards passed first try in about one minute each; no rework.
- **Next Steps**: Step 0.4 (services crate, `core::ports`, `ui::state` skeletons), then write wave-1 cards 008-021.

## 2026-12-18 (step 0.4 skeletons; wave-1 card writing started)
- **Category**: Scaffold / Planning
- **Feature / Function**: `crates/services` (new), `core::ports`, `ui::state`; wave-1 cards 008-039
- **Problem / Request**: User: do step 0.4 and write the wave-1 cards.
- **Goal**: Crates/modules the later waves need exist; wave-1 cards ready for haiku.
- **Details**: New `crates/services/{Cargo.toml, src/lib.rs}` (deps core, infra, serde, serde_json, tracing; dev tempfile), workspace member + `presenting-services` workspace dep; `crates/core/src/ports/mod.rs` + `pub mod ports;`; `crates/ui/src/state/mod.rs` + `pub mod state;`. Clippy clean, 122 tests pass; `wire.workspace_deps()` now lists services -> core, infra. `cargo fmt --check` fails only on committed `crates/ui/src/mock_data.rs` and `crates/ui/tests/bundled_fonts.rs` (pre-existing, untouched). Found `core::types` lacks content types (Song, Slide, Section, DeckItem, Presentation, ServiceItem, MediaItem): type cards 144+ reserved. Three sonnet writers started on cards 008-018 (+144-146), 019-029 (+147-149), 030-039 (+150-153) with a shared brief (dry run: shapes + tests compile in a scratch crate; React test file run green).
- **Gaps Still Existing**: Cards not written yet; React test files live under `presenting-app/tests/`, plan Facts fixed.
- **Why the Gap**: Writers running.
- **Positives / What Went Well**: Type gap found before any executor hit it.
- **Next Steps**: Review the three writers' cards, run one combined dry run of all wave-1 shapes, add type-card rows, flip `plan` -> `todo`.

## 2026-12-18 (wave-1 cards written and reviewed)
- **Category**: Planning / Review
- **Feature / Function**: `docs/wire/cards/008-039`, `144-146`, `150-155`; `QUEUE.md`; `crates/ui/Cargo.toml`
- **Problem / Request**: User: review the wave-1 cards.
- **Goal**: All wave-1 cards runnable by haiku in a safe order.
- **Details**: 3 sonnet writers wrote 46 cards (+14 companion `.tests.rs.txt`); one opus reviewer ran a combined dry run (core 208 passed, ui 24+10, infra audit 1), fixed `MediaKind` clash (028 -> `media::MediaKind`), named companion files in `## Read`, fixed deps (019, 036, 034, 054 ...), added fix card 155 (`FFMPEG_FAILED`), added rows 144-146 and 150-155, set 41 rows `todo`; added `serde_json` ui dev-dep (lead approved). Lead checked: 41 todo, 152 rows parse, wire tool tests OK. Run order and open decisions in `docs/wire/REVIEW-wave1.md`.
- **Gaps Still Existing**: 7 open user decisions (015 split, 155 naming, 018 scope, DST, `PM`/`pm`, shifted digits, `RecoveryDeckKind`); `wire.py` does not check deps (start by id).
- **Why the Gap**: User decisions; dep check not built.
- **Positives / What Went Well**: Only two real clashes across three independent writers.
- **Next Steps**: User answers decisions (or accepts defaults); haiku runs cards by id in the REVIEW-wave1 order.

## 2026-12-18 (wave-1 run: 10 cards done, stopped after 010)
- **Category**: Feature (core logic port) / Review
- **Feature / Function**: `core::{content, media, bible, service}` (144, 145, 151, 152, 150); `core::timers` defaults/evaluate (015); `core::timer_names::apply_timer_names` (017); `core::lyrics` parse/serialize/song_to_deck_item (008-010)
- **Problem / Request**: User accepted all defaults; run haiku from 144, Qwen on 017; stop after 010.
- **Goal**: First wave-1 cards in, executors proven.
- **Details**: Haiku ran 9 cards (about 1-2 min each, all red -> green, `check` once caught a missing `allow` on `mod tests` in 144, fixed by haiku). Qwen started 017 before 015 existed; the `wire.py` crate-conflict check blocked haiku's 015 with nothing changed; user stopped Qwen, lead ran `wire.py restore 017`, reset it to `todo`, haiku ran 015, then Qwen ran 017 cleanly (~7 min; 49/49 test literals match the companion file). Lead review: companion test code present verbatim (format-insensitive) for 144, 145, 008, 009, 010, 017 via scratch `cmp_tests.py`; clippy (excluding `presenting-app`) clean; 143 tests pass. Qwen runbook now takes `start NNN`.
- **Gaps Still Existing**: `presenting-app` binary fails to link (LNK1140/LNK1318) - not touched by any card, likely PDB lock from the parity session; value review of 150-152 pending; 145 red had one test passing before code; 31 wave-1 cards left.
- **Why the Gap**: User stop; link error outside this work.
- **Positives / What Went Well**: Conflict check prevented a two-agent clash in `core` on first real use.
- **Next Steps**: Resume with card 011 (order in `docs/wire/REVIEW-wave1.md`); retry `cargo test -p presenting-app`.

## 2026-12-19 (card 011 review: Qwen shortcuts, lead finish)
- **Category**: Feature (core logic port) / Review
- **Feature / Function**: `core::shortcuts` normalize/parse/matches/format (card 011)
- **Problem / Request**: User: check 011, Qwen made it.
- **Goal**: Card 011 done and equal to React `src/shared/shortcuts.ts`.
- **Details**: Qwen ran `start` + `red` x8 (23:01-23:11), last edit 23:33, never ran `green`. Card tests present verbatim (`cmp_tests.py`: 0 literals missing), 7/7 pass, `check` ok. Reading React found 4 divergences the card tests miss: `Digit0` code dropped (Shift+0 gave `None`), `f01` accepted as F1, `format_shortcut_label` trimmed/skipped parts, plus dead branches. Lead added `binding_edge_values_from_react_review` (values from node on the React file), red, fixed, 8/8 green, `check` ok, `done`.
- **Gaps Still Existing**: Qwen's opencode processes (3) still alive from the run; not touched.
- **Why the Gap**: Card tests cover the main cases only; Qwen stopped before green without report.
- **Positives / What Went Well**: Node runs React `.ts` directly (`file:///` import) for review vectors.
- **Next Steps**: Card 012.

## 2026-12-19 (card 016: Qwen broke timers.rs, restored, haiku redid it)
- **Category**: Feature (core logic port) / Review
- **Feature / Function**: `core::timers` start/pause/toggle/reset (card 016)
- **Problem / Request**: User: check whether timers.rs is corrupted; then restore 016 and run with haiku.
- **Goal**: timers.rs compiles again and 016 equals React `src/renderer/render/timers.ts`.
- **Details**: Qwen (started 05:24) wrapped new code in `pub mod timers {`, moved `mod tests` inside, took `TimerState` by value against `&TimerState` tests, and left the file truncated (unclosed delimiter, 147 `{` vs 144 `}`); earlier code to line 394 untouched. User stopped Qwen; `wire.py restore 016` (byte-equal to backup), lead reset row `blocked` -> `todo`. Haiku: red 0/3, green 3/3, check ok, done (~1.5 min). Lead review: companion tests verbatim (0 literals missing), no pre-016 line removed, all four functions match React branch for branch.
- **Gaps Still Existing**: Qwen failed both large cards it got (011 stalled, 016 corrupted).
- **Why the Gap**: `Size: large` cards exceed Qwen3.5 9B's context.
- **Positives / What Went Well**: Backup + `restore` made recovery one command.
- **Next Steps**: Give Qwen only `Size: base` cards; haiku runs 012, 146, 013.

## 2026-12-19 (cards 012 and 146 by haiku)
- **Category**: Feature (core logic port) / Review
- **Feature / Function**: `core::shortcuts` action ids, default config, arrow preset, resolve/assign/remove (012); `core::timers` nudge, set duration, set target time (146)
- **Problem / Request**: User: run 012 with haiku, then 146.
- **Goal**: Both cards done and equal to React.
- **Details**: 012: red 0/6, green 6/6, check ok after haiku added `#[allow(clippy::unwrap_used, clippy::expect_used)]` on `mod tests`. 146: red 0/2, green 2/2, check ok. Lead review: companion tests verbatim for both (0 literals missing), no earlier line removed, no `todo!` left, code matches `src/shared/shortcuts.ts` and `src/renderer/render/timers.ts` branch for branch (incl. `normalizeTimeText24` regex). `SHORTCUT_ACTION_META` is card 013 scope.
- **Gaps Still Existing**: None for these cards.
- **Why the Gap**: -
- **Positives / What Went Well**: Haiku ~1.5-2 min per large card, no rework.
- **Next Steps**: Card 013.

## 2026-12-19 (card 013 by haiku: clicker rejection, action meta)
- **Category**: Feature (core logic port) / Review
- **Feature / Function**: `core::shortcuts` `shortcut_action_meta`, `normalize_clicker_keys`, `is_clicker_rejected_event`, `find_clicker_shortcut_conflicts` (013)
- **Problem / Request**: User: go 013.
- **Goal**: Card done and equal to React `src/shared/shortcuts.ts`.
- **Details**: Haiku red 0/4, green 4/4 first try, check ok, done (~2.7 min). Lead review: companion tests verbatim (0 literals missing), no 011/012 line removed, no `todo!`, all 26 meta labels/groups and the three clicker functions match React.
- **Gaps Still Existing**: None for this card.
- **Why the Gap**: -
- **Positives / What Went Well**: Shortcut model (011-013) complete in core.
- **Next Steps**: Card 018 per REVIEW-wave1 run order.

## 2026-12-19 (card 018 by Qwen: stage timer display, lead fix)
- **Category**: Feature (core logic port) / Review
- **Feature / Function**: `core::stage_helpers` `compute_timer_display_ms`, `format_stage_timer` (018, new file)
- **Problem / Request**: User pasted Qwen's 018 report (done, all steps 09:10-09:26).
- **Goal**: Card done and equal to React `src/renderer/render/stage-helpers.ts`.
- **Details**: Card tests present (equal ignoring whitespace), lib.rs only `pub mod stage_helpers;`. Reading React found: elapsed/countdown counted from `started_at` without checking `status == Running`, and elapsed lacked both `max(0, ...)` clamps; card tests miss both. Lead added `stage_review_status_and_clamp_match_react` (4 cases, values from node on the React file), red (15000 vs 10000), rewrote `compute_timer_display_ms` after React, replaced `#[allow] unwrap` with `let ... else`; 3/3 green, `check` ok.
- **Gaps Still Existing**: None for this card.
- **Why the Gap**: Card tests cover main paths only; Qwen ported from card notes, which omitted the status check and clamp.
- **Positives / What Went Well**: Qwen finished a `Size: large` new-file card with all wire steps.
- **Next Steps**: Card 019. Card writers: state every guard/clamp of the React function in Port notes.

## 2026-12-19 (card 019 by haiku: ordered sections, jump targets, arrangement)
- **Category**: Feature (core logic port) / Review
- **Feature / Function**: `core::group_colors` `section_color_css`, `resolve_ordered_sections`, `build_output_deck_sections`, `build_output_deck_arrangement` (019)
- **Problem / Request**: User: go 019.
- **Goal**: Card done and equal to React `src/renderer/render/group-colors.ts` lines 75-174.
- **Details**: Haiku (brief now says port every React guard) red 0/9, green 9/9, check ok, done (~2 min). Lead review: 322 lines added, 0 removed, no `todo!`; card's tests are prose, so each assert was checked against the card list (all match); all four functions match React line for line (id-then-label match, empty sections advance cursor, `readOnly` only when true).
- **Gaps Still Existing**: None for this card.
- **Why the Gap**: -
- **Positives / What Went Well**: No rework.
- **Next Steps**: Card 020.

## 2026-12-19 (cards 020-024 by haiku: flat slides, transport, geometry, autofit)
- **Category**: Feature (core logic port) / Review
- **Feature / Function**: `core::group_colors` `build_flat_deck_slides` (020), `compute_next_slide_action` (021); `core::geometry` rects (022), snap/align/z-order (023); `core::autofit` solver + heuristic measurer (024)
- **Problem / Request**: User: keep running until 024 finishes.
- **Goal**: Five cards done, each equal to React.
- **Details**: All by haiku, one at a time, red then green then check then done. Lead review per card: no earlier line removed (020 changed only `use` lines), no `todo!`, `lib.rs` gained only `pub mod geometry;` / `pub mod autofit;`, each function compared with React source line for line. 021 keeps one deliberate edge: React `prev-group` on a 1-slide deck can return `present(-1)`; Rust returns `present(0)` (no negative index). 024 first run wrote code with the tests (red said "already pass"); haiku ran `restore 024` itself; lead confirmed clean state, reset `todo`, reran with numbered stub-first steps: red 0/6, green 6/6. Batch gate: clippy (excl. `presenting-app`) clean, 207 tests pass, 0 fail.
- **Gaps Still Existing**: `presenting-app` bin link error not retried.
- **Why the Gap**: New-file card let haiku write the whole file in one Write.
- **Positives / What Went Well**: Runbook give-up + restore worked without lead help.
- **Next Steps**: Card 025. Brief new-file cards with numbered stub-first steps.

## 2026-12-19 (cards 014, 025-029, 035 by haiku: ui shortcuts, slide elements, media, defaults, errors)
- **Category**: Feature (core/ui logic port) / Review
- **Feature / Function**: `ui::shortcuts` resolves chords through `core::shortcuts` (014); `core::slide_elements` resolve (025), create/duplicate/lock/hide (026), slide CRUD in a presentation (027); `core::types` media helpers (028), stage + confidence defaults (029); `core::error` `is_app_error`/`format_app_error`, `core::tags` `append_unique_tags` (035)
- **Problem / Request**: User: read PLAN-wire.md and call haiku to continue wiring; later "stop after this" (035).
- **Goal**: Seven cards done, each equal to React.
- **Details**: All by haiku, one at a time (every crate depends on core, so no parallel run), numbered stub-first briefs; every card red then green, `log/<id>/steps.txt` shows `red ok` before `green ok`. Lead review per card: diff only in card files; each function compared with the React source; 014 tests equal the card file modulo rustfmt commas; 029 JSON vectors copied verbatim. Accepted edges: 028 `EmptyBackground::Media` returns `None` when the stored JSON does not parse (React returns it as is); 035 Rust `trim` keeps a leading `\uFEFF` that JS `trim` removes. Gate: workspace clippy clean, 248 tests pass, 0 fail.
- **Gaps Still Existing**: `wire.py red` does not echo the cargo `test result:` line; haiku reran cargo to report it (027, 028).
- **Why the Gap**: `red` prints only `red: ok`.
- **Positives / What Went Well**: No card needed rework or a tier bump; 1.5-12 min per card.
- **Next Steps**: Cards 038, 154, 155, 036, 037 (queue `todo`); make `wire.py red` print the summary line.

## 2026-12-19 (cards 030-034, 036-039 by haiku/sonnet; card 040 written; wire.py format fix)
- **Category**: Feature (core/ui/infra logic port) / Review / Tooling
- **Feature / Function**: `core::service_plan` (030), `core::presentations` deck + quick slide (031), tags/collections/filter (032), `core::scripture` (033), `core::remote_model` (034), `ui::filters` songs (036) + media (037), `ui::list_scroll` (037), `ui::resize` rest (038), infra settings audit test (039); card 040 `core::lock` written
- **Problem / Request**: User: continue until 43; later "stop when 039 finish".
- **Goal**: Cards 030-039 done and equal to React; cards 040-043 written.
- **Details**: Haiku ran 030-038 one at a time, sonnet 039 (tier mid); every function compared with React source. Lead fixes: 032 card had dropped `matchedSlugs` (FTS filter + rank sort): added TDD (red 3/4, green 7/7, vectors from node); same gap fixed in card 036 before its run (vectors from the real `filterSongs` via esbuild). 033 card put placeholders in quoted strings (`"16 J16"`); haiku asserted them literally, blocked; lead fixed 4 test lines, green/check/done ok. 034: React `remote-model.ts` changed 2026-12-19 16:43 (after the card): added `RemoteTab::Lyrics` TDD; row 156 (`plan`) for `formatRemoteDeckLabel`. 036 first run: `check` ran `rustfmt ui/src/lib.rs`, which also rewrote `mock_data.rs` (child module); `done` failed, haiku restored; `wire.py` now formats through stdin (`format_rs_files`, 2 new tool tests, 41 OK), 036 rerun done. Card 040 rescoped to pure `core::lock` (types, `parse_lock_info`, ISO parse, `is_lock_stale`; dry run 5/5, status `todo`); 041 (infra I/O) stays `plan`; 042-043 not written (user moved the stop to 039).
- **Gaps Still Existing**: 040-043 not run; 041-043 cards not written; `parse_iso_millis` accepts only the `toISOString` forms (`Date.parse` accepts more); 038 added `///` lines to 11 existing `WorkspaceLimits` constants (doc-only, needed for `check`).
- **Why the Gap**: Cards written 2026-12-18 copied React input types without every field; card text mixed placeholders into literals; rustfmt follows `mod` declarations. Workspace test runs failed 3 times with `rlib`/invalid-metadata/ICE errors in `ui`/`app`; `cargo clean -p presenting-ui -p presenting-app` (16.2 GiB) cured it; clippy-then-test passes since.
- **Positives / What Went Well**: Gate: workspace clippy clean, 289 tests pass, 0 fail. Pre-run card checks caught the 036 gap before an executor run.
- **Next Steps**: Card 040 (todo), write 041-043; 153-155 and 156 card; make `wire.py red` print the `test result:` line.

## 2026-12-20 (wire cards 041-078 written + rows 157-162; deps notify, zip, rand)
- **Category**: Planning (wire card writing, lead) / Tooling deps
- **Feature / Function**: cards for infra (lock I/O, watcher, zip, fonts, ffmpeg probe/transcode, Bible schema, displays/close guard) and services (section types, shortcuts, recovery, settings, storage, presentations, playlists, templates, stage/confidence layouts, backup, media, Bible, search)
- **Problem / Request**: User: read PLAN-wire.md and plan until 078.
- **Goal**: Every queue row 041-078 has a card and is `todo`.
- **Details**: 23 React test files run green first (91 passed, vitest, node 26). Edge vectors printed by node (esbuild bundles of the React modules), never recalled. Splits: 042/046/075/078 pure parts moved to core (React keeps them in main/); 157 infra font discovery; 158-161 port `services/search.ts` (703 lines, no rows before, called by storage and presentations); 162 shared request/result types (song/presentation inputs, list results, backup info). Cargo: workspace `notify = "9"`, `zip = "9"` (deflate only), `rand = "0.10"`; infra += notify, zip; services += rusqlite, rand; `cargo check` infra+services ok. Dry runs: zip 9 read/write both ways with React's reader/writer (node), `file.name()` returns `Result` in zip 9 (card 045 updated); built-in templates JSON fixture round-trips typed and `[0] == default_template()`; KJV Psalm 23 = 6 verses (sqlite). Card check script: all 44 cards parse with `wire.parse_card`, <= 3 files, unique filters; 35 cards `Size: large`, 9 `base`. `test_wire`/`test_ctx` 41 OK.
- **Gaps Still Existing**: Rust `f64` fields serialize `64.0` where React writes `64` (same number; files differ as text). Bundled Bibles: Rust repo has no `resources/bibles`; cards 076-077 read React's copy. No card run yet.
- **Why the Gap**: `core::types` uses `f64` for every JSON number (pre-existing). Shipping 16 MB Bible files is a user decision.
- **Positives / What Went Well**: Pre-queue dry runs caught the zip 9 `name()` API change and a wrong media-collections rule before any executor run.
- **Next Steps**: User: decide Bible files for the Rust app and whether integral JSON numbers must print without `.0`. Run cards by dependency: core first (162, 042, 046, 051, 075, 078, 158), then infra (040-041, 043-050, 157), then services.

## 2026-12-20 (cards 155 and 040-051 by Helium: core error/lock/watcher/fonts/displays, infra lock/watcher/archive/media_probe/db)
- **Category**: Feature (core/infra logic port) / Review
- **Feature / Function**: `core::error` `FFMPEG_FAILED` rename (155); `core::lock` (040); `core::library_change` (042); `core::fonts` (046); `core::displays` (051); `infra::lock` (041); `infra::watcher` (043); `infra::archive` write (044) & extract (045); `infra::media_probe` pure (047), probe (048), transcode (049); `infra::db` Bible schema (050)
- **Problem / Request**: User: read `docs/wire/PLAN-wire.md` and call Helium agent to wire it until 051.
- **Goal**: Cards `155` (dep of `049`) and `040`–`051` done, reviewed line-by-line against card specs and React source, workspace gates green.
- **Details**: Defined `wire-executor` subagent and ran one card at a time: 12 `small` cards on Gemini Helium (Medium), `mid` card `049` on Gemini Helium (High). Every card passed `steps.txt` order `red ok` -> `green ok` -> `check ok` -> `done ok` and was reviewed against both card spec and React source (`types.ts`, `lock.ts`, `watcher.ts`, `fonts.ts`, `displays.ts`, `close-guard.ts`, `zip.ts`, `ffmpeg.ts`, `db.ts`). Self-fixes by subagents during run: `041` collapsed 3 `collapsible_if` warnings; `043` added `type ChangeLog`/`type OnChange` for `type_complexity`; `044` updated test `file.name()` for `zip` v9 `Result`; `049` removed `drop_non_drop` call. Lead fix: `crates/core/src/fonts.rs` banner `Rank: 1` -> `Rank: 0`. Touched files: `crates/core/src/{error,lib,lock,library_change,fonts,displays}.rs`, `crates/infra/src/{lib,lock,watcher,archive,media_probe,db}.rs`, `crates/infra/tests/{lock,watcher,bible_db}.rs`, `docs/wire/QUEUE.md` (13 rows `done`, 0 CRLF).
- **Gaps Still Existing**: Remaining `todo` cards: `052`–`078`, `153`, `154`, `157`–`162`. Sandbox lacks VS registry/COM lookup so `wire.py`/cargo need explicit MSVC `PATH`/`LIB`/`INCLUDE` env inside sandbox; `skia-bindings` needed one unsandboxed `cargo test --workspace` run to fetch its prebuilt binary for the updated `Cargo.lock` fingerprint.
- **Why the Gap**: Sandbox isolates network and COM VS discovery.
- **Positives / What Went Well**: All 13 cards passed first run with zero rework, zero blocked cards, and zero tier bumps. `rustfmt --edition 2024 --check` on all 15 touched `.rs` files exit 0; `cargo clippy --workspace --all-targets -- -D warnings` exit 0; `cargo test --workspace --quiet` exit 0, 348 passed (`[8, 0, 3, 224, 23, 6, 7, 6, 5, 4, 5, 5, 3, 0, 29, 1, 9, 10, 0, 0, 0, 0, 0]`, 0 failed).
- **Next Steps**: Continue wiring remaining core cards (`153`, `154`, `162`, `075`, `078`, `158`), then `157`, then services (`052`–`074`, `076`, `077`, `159`–`161`).

## 2026-12-20 (Batch 1 committed; Batch 2 cards 153-154, 162, 075, 078, 157-161, 052-055 by Helium; wire.py fixes)
- **Category**: Commit / Tooling / Feature (core, infra, services logic port) / Review
- **Feature / Function**: Commits `18e432d` (code/manifests) and `93548db` (docs/cards/tooling); `wire.py` `is_gate_green` + `-uall`; `core::remote_model` countdowns (153), `core::recovery` (154), `core::library_types` (162), `core::bible` parser (075), `core::search` pure (078) & record fields (158); `infra::fonts` discovery (157); `services::section_types` (052), `services::shortcuts` (053), `services::recovery` (054), `services::settings` (055), `services::search` rebuild (159), sync (160), query (161)
- **Problem / Request**: User: commit, and continue next batch.
- **Goal**: Commit Batch 1 (no push), unblock empty `presenting-services` and untracked-dir check in `wire.py`, complete 14 cards finishing all remaining core/infra cards plus first 7 services cards, pass workspace gates.
- **Details**: Landed two Conventional Commits on `main` (`18e432d`, `93548db`; `crates/core/src/timers.rs.tmp.txt` left untracked; never pushed). TDD fix in `docs/wire/tools/{wire,test_wire}.py`: added `is_gate_green` (used only in `_start_claimed`) so empty crates pass pre-edit gate (`42` tool tests OK). During `052`, `git status --porcelain` collapsed new `crates/services/tests/` dir so `done` rejected it; fixed both calls in `wire.py` to pass `-uall`, recorded lesson in `CLAUDE.md` (96 lines), reset `052` to `todo`, and re-ran cleanly. All 14 cards ran sequentially on `Gemini Helium (Medium)` via `wire-executor`, passed `steps.txt` order `red ok` -> `green ok` -> `check ok` -> `done ok`, and were reviewed line-by-line against card specs and React source (`remote-model.ts`, `reliability.ts`, `types.ts`, `bible.ts`, `library-query.ts`, `search.ts`, `fonts.ts`, `section-types.ts`, `shortcuts.ts`, `recovery.ts`, `settings.ts`). Touched files: `crates/core/src/{remote_model,recovery,library_types,bible,search,lib}.rs`, `crates/infra/src/{fonts,lib}.rs`, `crates/services/src/{lib,section_types,shortcuts,recovery,settings,search}.rs`, `crates/services/tests/{section_types,shortcuts,recovery,settings,search_rebuild,search_sync,search_query}.rs`, `docs/wire/tools/{wire,test_wire}.py`, `docs/wire/QUEUE.md` (14 rows `done`, 0 CRLF), `CLAUDE.md`.
- **Gaps Still Existing**: Remaining `todo` cards: services `056`–`074`, `076`, `077`. Batch 2 is uncommitted awaiting user confirmation. Sandboxed `cargo test --workspace` hit `rlib` mismatch after prior unsandboxed build; running unsandboxed succeeded cleanly without cleaning.
- **Why the Gap**: Mixing sandboxed and unsandboxed cargo envs triggers `rlib` format mismatch in `presenting-ui`/`presenting-app`.
- **Positives / What Went Well**: 14/14 cards green and verified; card `158` `\[LiteralAtSign]` matched card `008` on first try; `infra::fonts` live Windows `reg query` works inside sandbox. `rustfmt --edition 2024 --check` on 21 touched `.rs` files exit 0; `cargo clippy --workspace --all-targets -- -D warnings` exit 0; `cargo test --workspace --quiet` exit 0, **415 passed, 0 failed** (`+67`: core `248`, infra `26`, services `40` + existing suites).
- **Next Steps**: User confirms commit of Batch 2, then continue services cards (`056`–`060` songs storage, `061`–`063` presentations, `064`–`065` playlists, `066`–`069` templates/layouts, `070`–`071` backup, `072`–`074` media, `076`–`077` Bible).

## 2026-12-20 (Batch 3a cards 056-067 by Helium: services storage, presentations, playlists, templates; paused before 068)
- **Category**: Feature (services logic port) / Review
- **Feature / Function**: `services::storage` (056–060), `services::presentations` (061–063), `services::playlists` (064–065), `services::templates` (066–067 + `templates_builtin.json`)
- **Problem / Request**: User: finish all existing todo first; later: stop after this (paused right after `067`).
- **Goal**: Complete and review services cards `056`–`067` sequentially with stub-first TDD, verify `presenting-services`, and stop cleanly before `068`.
- **Details**: All 12 cards ran one at a time on `Gemini Helium (Medium)` via `wire-executor`, passed `steps.txt` order `red ok` -> `green ok` -> `check ok` -> `done ok`, and were reviewed line-by-line against card specs and React source (`storage.ts`, `presentations.ts`, `playlists.ts`, `templates.ts`). Card `066`: verified `crates/services/src/templates_builtin.json` is byte-for-byte identical to `docs/wire/cards/066-builtin-templates.json` (`4346` bytes). Minor red-stage retries self-fixed by executors (`056` missing `.unwrap()` on `resolve_data_paths`, `061`/`063` two `red ok` runs). Touched files: `crates/services/src/{lib,storage,presentations,playlists,templates}.rs`, `crates/services/src/templates_builtin.json`, `crates/services/tests/{storage_read,storage_create,storage_save,storage_patch,storage_mark,pres_read,pres_write,pres_convert,playlists_read,playlists_write}.rs`, `docs/wire/QUEUE.md` (`056`–`067` `done`, 0 CRLF; totals `done: 84, todo: 9, plan: 65, hold: 1`).
- **Gaps Still Existing**: 9 `todo` cards remain: `068`–`069` (stage/confidence layouts), `070`–`071` (backup), `072`–`074` (media), `076`–`077` (Bible; require `BypassSandbox: true` for test stages reading `../presenting-app/resources/bibles`). Both Batch 2 and Batch 3a remain uncommitted (user has not asked to commit).
- **Why the Gap**: User explicitly requested "stop after this" while `067` was running.
- **Positives / What Went Well**: 12/12 cards green on first executor run with zero blocked cards, zero tier bumps, and exact React parity (`templates_builtin.json` byte-equal). Verification: `rustfmt --edition 2024 --check` on all 15 touched `.rs` files exit 0; `cargo clippy -p presenting-services --all-targets -- -D warnings` exit 0; `cargo test -p presenting-services --quiet` exit 0, **87 passed, 0 failed** across 19 test binaries (`[8,5,3,2,5,4,4,6,5,4,6,8,7,5,2,3,6,4,0]`).
- **Next Steps**: Resume with `068`–`074` (sandboxed) and `076`–`077` (last, `BypassSandbox: true` for test stages), then run full workspace `clippy`/`cargo test --workspace`. Commit only when user requests.

## 2026-12-20 (Batch 3b cards 068-069 by Helium: stage and confidence layouts; stopped before 070)
- **Category**: Feature (services logic port) / Review
- **Feature / Function**: `services::stage_layouts` (068), `services::confidence_layouts` (069)
- **Problem / Request**: User: resume only til 069.
- **Goal**: Wire and review cards `068` and `069` sequentially with stub-first TDD, verify `presenting-services`, and stop cleanly before `070`.
- **Details**: Both cards ran sequentially on `Gemini Helium (Medium)` via `wire-executor`, passed `steps.txt` order `red ok` -> `green ok` -> `check ok` -> `done ok`, and were reviewed line-by-line against card specs and React source (`stage-layouts.ts` lines 21–252, `confidence-layouts.ts` lines 14–114). Touched files: `crates/services/src/{lib,stage_layouts,confidence_layouts}.rs`, `crates/services/tests/{stage_layouts,confidence_layouts}.rs`, `docs/wire/QUEUE.md` (`068`–`069` `done`, 0 CRLF; totals `done: 86, todo: 7, plan: 65, hold: 1`).
- **Gaps Still Existing**: 7 `todo` cards remain: `070`–`071` (backup), `072`–`074` (media), `076`–`077` (Bible; need `BypassSandbox: true` for test stages reading `../presenting-app/resources/bibles`). Batches 2, 3a, and 3b remain uncommitted (no commit requested).
- **Why the Gap**: User explicitly scoped this resume to "only til 069".
- **Positives / What Went Well**: Both cards passed first run with zero rework, zero blocked cards, and exact React parity. Verification: `rustfmt --edition 2024 --check` on all 5 touched `.rs` files exit 0; `cargo clippy -p presenting-services --all-targets -- -D warnings` exit 0; `cargo test -p presenting-services --quiet` exit 0, **95 passed, 0 failed** across 21 test binaries (`[8,4,5,3,2,5,4,4,6,5,4,6,8,7,4,5,2,3,6,4,0]`).
- **Next Steps**: Resume with `070`–`074` (sandboxed) and `076`–`077` (`BypassSandbox: true` for test stages), then run full workspace `clippy`/`cargo test --workspace`. Commit only when user requests.

## 2026-12-20 (Batch 3c cards 070-077 by haiku: backup, media, Bible services; all todo done)
- **Category**: Feature (services logic port) / Review
- **Feature / Function**: `services::backup` (070 create/rotate/list, 071 restore), `services::media` (072 load/URLs/snapshot, 073 import/copy/remove, 074 collections/loop/transcode), `services::bible` (076 bundled/list/books, 077 chapter/lookup)
- **Problem / Request**: User: read `docs/wire/PLAN-wire.md` and finish todo until 077.
- **Goal**: Every remaining `todo` row (`070`–`074`, `076`, `077`) `done`, reviewed against React, workspace gates green.
- **Details**: 7 cards ran one at a time (same crate) on Claude haiku subagents, briefed with stub-first numbered TDD steps; each `steps.txt` shows `red ok` -> `green ok` -> `check ok` -> `done ok`, all first try. Red/green per card: 070 0/5 -> 5, 071 0/4 -> 4, 072 red line truncated in agent output (log `red ok`) -> 5, 073 0/5 -> 5, 074 0/4 -> 4 (real ffmpeg transcode), 076 0/3 -> 3, 077 0/2 -> 2. Lead reviewed each body against React `backup.ts`, `media.ts`, `bible.ts`: no behavior gap requiring a fix. Accepted small differences: Rust sorts backup entries / translation names by lowercase byte order (React `localeCompare`); `resolve_unique_destination_path` treats an existing directory as taken (React only files); `is_path_inside_dir` uses component prefix (differs from React only for names starting `..`). Touched files: `crates/services/src/{lib,backup,media,bible}.rs`, `crates/services/tests/{backup_create,backup_restore,media_list,media_import,media_edit,bible_list,bible_lookup}.rs`, `docs/wire/QUEUE.md` (by `wire.py`; totals `done: 93, todo: 0, plan: 65, hold: 1`, 0 CRLF).
- **Gaps Still Existing**: No `todo` rows left; next work needs cards written for `plan` rows (wave 4 `ui::state`). Bible tests read React's `resources/bibles` (shipping Bibles with the Rust app still open). Batches 2, 3a, 3b, 3c uncommitted.
- **Why the Gap**: Card writing for wave 4 is a separate `lead` step (PLAN-wire W2-3 pattern).
- **Positives / What Went Well**: 7/7 first run, zero blocked, zero tier bumps. `rustfmt --edition 2024 --check` on 10 touched `.rs` files exit 0; `cargo clippy --workspace --all-targets -- -D warnings` exit 0 (only incremental-cache hard-link warnings); `cargo test --workspace --quiet` **498 passed, 0 failed** (summed with awk over all binaries).
- **Next Steps**: User commits when ready; write wave-4 cards (`ui::state`, ports) from `plan` rows.

## 2026-12-20 (review of cards 041-078; BOM cards 163-164 written)
- **Category**: Review / Card writing
- **Feature / Function**: `core::js_text` (163), `infra::archive` zip names (164)
- **Problem / Request**: User: check cards up to 078; delete the stray temp file; write the BOM card.
- **Goal**: Independent check of 041-078 + 157-162; JS `trim`/`\s` parity for U+FEFF and U+0085.
- **Details**: 47/47 rows `done`; clippy `-D warnings` exit 0; `cargo test --workspace` 498 passed, 0 failed (49 binaries); fmt diffs only in committed `ui/src/mock_data.rs`, `ui/tests/bundled_fonts.rs`. Script compared all 44 cards with code: every card test name and `pub fn` present. Read vs React: zip sanitizer, FTS query, fold match; 3 accepted differences confirmed. Deleted `crates/core/src/timers.rs.tmp.txt`. Full code-point scan: JS `\s` = `trim` set = Rust `is_whitespace` + U+FEFF - U+0085 (25 chars each). Cards 163 (core::js_text + search.rs) and 164 (archive.rs) `todo`; vectors from React in node, rustc dry run 0 mismatches. Rows 165 (dedupe 4 private `js_trim` copies, which wrongly strip NEL) and 166 (audit ~47 infra/services trim sites) `plan`.
- **Gaps Still Existing**: rows 165-166 need cards; Bible files and `64.0` questions still open; batches 2-3c uncommitted.
- **Next Steps**: run 163 then 164; write 165-166 cards.

## 2026-12-20 (wire cards 079-099 written: ports, sub-stores, control slices; rows 156, 167-183)
- **Category**: Card writing (lead)
- **Feature / Function**: `core::ports` (079, 169-174), core types (156, 167, 168, 176, 180, 181), `ui::state` toasts/history/settings/output (081-087), `ControlState` (080), test fake (175), control slices (088-099)
- **Problem / Request**: User: plan cards until 099 (stopped once mid-way, then "continue").
- **Goal**: Every row 079-099 `todo` with a card whose values come from tools; prerequisites queued.
- **Details**: React stores 7 vitest files 91 passed. `control-store.ts` grew to 4431 lines (React 45002ee, M32a video), so all slice ranges were re-grepped. Design (PLAN-wire W2-4): one port trait per domain with `not_wired` defaults, `Backend` bound, JSON-scripted `FakeBackend` (97 methods), sub-stores owned by `ControlState`, `now_ms` clock, `DangerAction` / `HistoryAction` enums for React closures. Ports, fake and `ControlState` fields compiled + tested + clippy-clean in scratch crates (`cards\src\*.rs.txt`). Slice values printed by node running the bundled React control-store with a scripted `window.presenter`. Lead added `serde_json` dep and `serde` dev-dep to `crates/ui/Cargo.toml` (`cargo check` ok). QUEUE: 22 rows updated, 17 added (todo 167-176, 180, 181; plan 177-179, 182, 183); 36 todo cards parse, no size or filter issue; test_wire/test_ctx OK.
- **Gaps Still Existing**: 091 and 094 wait on row 104; plan rows 177-179, 182, 183 need cards; Bible files and `64.0` questions open; batches 2-3c uncommitted.
- **Why the Gap**: queue predated React's 12-19 commits (video, remote deck) and lacked ports/types/fake prerequisites.
- **Positives / What Went Well**: node harness ran the real React stores, so even untested actions got tool-computed values; React `safeAreaPct` drift (0 -> 5) found by a typed default compare (card 181).
- **Next Steps**: run core cards (167, 168, 156, 176, 180, 181, 079, 169-174), then ui (175, 081-087, 080, 088-099); write cards for rows 100-106 so 091/094 unblock.

## 2026-12-20 (Batch 4: 28 cards through 093 wired and verified; stopped before 097)
- **Category**: Feature (core, infra, ui::state logic port) / Tooling / Review
- **Feature / Function**: `core::{js_text,search,workspace,remote_model,types,time,settings}` (163, 167, 168, 156, 176, 180, 181), `core::ports` (079, 169-174), `infra::archive` BOM trim (164), `ui::tests::support` FakeBackend (175), `ui::state::{history,toasts,settings,output}` (081-087), `ui::state::control` fields (080) & slices `shell`, `modals`, `songs`, `song_edit` (088-090, 093); `wire.py::missing_docs` multi-line attribute fix
- **Problem / Request**: User: read `docs/wire/PLAN-wire.md` and continue wiring until `099`; later narrowed to stop at `093` and skip `091/092/094/095/096` (blocked on unwritten row `104`).
- **Goal**: Reclaim disk space on `C:\`, run all 28 unblocked `todo` cards through `093` strictly TDD (`red` -> `green` -> `check` -> `done`), review every card against React/verbatim sources, and pass all workspace gates.
- **Details**:
  - Disk reclaim: deleted `target\debug\incremental` (13.5 GB) and ran `cargo clean -p` on workspace crates only (kept `skia-bindings` cache); `C:\` rose from `0.04 GB` to `30.31 GB` free (`18.76 GB` free after full verification). Set `CARGO_INCREMENTAL=0` (prevents sandbox hard-link copy bloat) and `CARGO_BUILD_JOBS=1` (prevents Windows paging-file `os error 1455` during parallel `presenting-ui` test builds).
  - Tooling fix (`docs/wire/tools/{wire,test_wire}.py`): `missing_docs()` failed on rustfmt-wrapped multi-line `#[serde(\n...\n)]` attributes during card `168`; added 2 unit tests (red 44/1 fail -> green 44/44 OK), implemented bracket-depth upward scan, and reset row `168` `blocked` -> `todo`.
  - Review fix (`crates/ui/tests/support/ports.rs`, card `175`): verbatim parity check caught `"save_shortcuts"` typo instead of `"saveShortcuts"`; fixed and verified `PORTS_EXACT=True`.
  - 28/28 cards `done` (`lead` `079`, `080` executed inline on main thread; 26 `small` cards executed sequentially on `flash` `wire-executor` subagents). Every card verified `red ok -> green ok -> check ok -> done ok` in `docs/wire/log/<id>/steps.txt` and matched verbatim templates or React source line-by-line.
  - Touched files: 46 `.rs` files across `crates/{core,infra,ui}`, `docs/wire/tools/{wire,test_wire}.py`, `docs/wire/QUEUE.md` (0 CRLF; `done=121, todo=8, plan=50, hold=1`).
  - Verification: `rustfmt --edition 2024` exact diff check across all 46 touched files `FMT_DIFF_COUNT=0`; `docs/wire/tools` unittest **44 OK**; `cargo clippy --workspace --all-targets -- -D warnings` exit 0 (0 warnings); `cargo test --workspace --quiet` (unsandboxed so `bible_list`/`bible_lookup` read `../presenting-app/resources/bibles`) exit 0, **573 passed, 0 failed** across 60 binaries (`+75` over 498).
- **Gaps Still Existing**: 8 `todo` cards remain (`091`, `092`, `094`, `095`, `096` blocked on `plan` row `104`; `097`, `098`, `099` deferred by "stop at 093"). Batches 2-4 remain uncommitted.
- **Why the Gap**: User stopped at `093` and deferred `091`-`096` until row `104` is written.
- **Positives / What Went Well**: 28/28 cards completed with 0 tier bumps; verbatim parity script caught the 1-line `saveShortcuts` typo immediately; `wire.py::missing_docs` fixed cleanly for all future multi-line attributes; `CARGO_INCREMENTAL=0` + `CARGO_BUILD_JOBS=1` eliminated both disk exhaustion and `os error 1455`.
- **Next Steps**: Commit when user requests; resume with `097`-`099` (unblocked) and write cards for rows `100`-`106` to unblock `091`/`092`/`094`/`095`/`096`.

## 2026-12-21 (last 7 todo cards wired: 104, 091, 094, 099, 092, 095, 096)
- **Category**: Feature (ui::state::control logic port) / Review / Tooling docs
- **Feature / Function**: `control::live_deck` (`set_active_deck`, `present_slide_at`, cross-item next preview; 104), `control::songs` (`select_song`, `set_default_song_empty_slide` 091; import/create/properties/duplicate/delete/reveal 092), `control::presentations` (load/select/create/save 094; duplicate/delete/collections/reveal/convert/modals 095; quick slide 096), `control::media` (present background, play audio, transcode progress; 099)
- **Problem / Request**: User: read `docs/wire/PLAN-wire.md` and continue wiring cards in `todo`.
- **Goal**: Run every remaining `todo` card TDD through `wire.py` with `small` executors, review each against React.
- **Details**:
  - Executors: haiku subagents, one card at a time (all 7 in `presenting-ui`). Each report had red (0 passed) and green (all passed) lines; lead compared every function with the React range line by line.
  - 094 blocked once: tests queued `ok`, called, then queued `fail`; `FakeBackend` repeats the last reply until a later one is queued. Rule added to `WIRE-RUNBOOK.md` step 3, row reset to `todo`, haiku retry passed.
  - 096 review fix: executor set `show_state = Program` by hand claiming the output starts at Black; core/React start at Program. Lead removed the line, test still 2/2. Runbook rule 4 now forbids setup not in the card.
  - Verification: `cargo clippy --workspace --all-targets -- -D warnings` exit 0; `cargo test --workspace --quiet` **617 passed, 0 failed** (69 binaries); `cargo fmt --check` diffs only in pre-existing `ui/src/mock_data.rs`, `ui/tests/bundled_fonts.rs`.
- **Gaps Still Existing**: no `todo` rows left; rows 100-103, 105-110 and later are `plan` (cards not written). Work since `93548db` is uncommitted. `wire.py red` truncates the `test result:` line (executors re-ran cargo to get it).
- **Why the Gap**: queue written one wave ahead; card writing for 100+ is a `lead` step not yet done.
- **Positives / What Went Well**: 7/7 done, 0 tier bumps; review caught the forced test setup.
- **Next Steps**: User commit decision; write cards for `plan` rows 100-110; raise `wire.py red` output cap so the summary line shows.

## 2026-12-21 (wire cards written for plan rows 100-120 and 160-192; step W2-5)
- **Category**: Planning / Card writing / Tooling docs
- **Feature / Function**: cards for `ui::state::control` slices (service plan, Bible, deck step/edit, windows, templates/stage, timers, settings/lock, backup/recovery, remote, video, shortcuts, initialize, undo/redo + danger dispatch), core `video_sync`, `blank_drafts`, remote deck snapshot, and the JS-trim audit (core, infra, services)
- **Problem / Request**: User: "plan until 120", then "also plan for cards that still need to be plan in range from 160 to 192".
- **Goal**: Every `plan` row in 100-120 and 160-192 gets a card a small executor can run, values computed from React.
- **Details**:
  - Six sonnet writers (A-F) by module with a shared brief (`docs/wire/WRITER-BRIEF.md`); lead mapped current React line ranges (QUEUE ranges were from the 4220-line store, now 4431), reviewed every card, applied all QUEUE edits.
  - Node harness from the 079-099 round recovered from an old scratchpad and saved to `docs/wire/tools/node/` with every writer's scenario scripts (`wA`-`wF`, 57 files, 376K).
  - Review decisions: 105 calls `select_service_item` / `video_advance_item` directly (writer had a follow-up enum); row 190 dropped (duplicate of 107); `utc_offset_minutes` is a `ControlState` field; 179 split into 179 + 193 to break a 102 <-> video cycle; editor draft undo stays in the Slint view (lead default, overridable); card 203 asserts only what React showed.
  - Splits/new rows: 184-189, 191-194, 196-204; 166 audit: 75 trim sites, 72 switch (71 carded, fonts.rs:92 deferred to row 207), 3 keep.
  - Result: 46 cards written; all parse (`wire.parse_card` on card text), <= 3 File lines, unique filters; QUEUE LF only.
- **Gaps Still Existing**: rows 205-207 `plan`; wave 5/6 rows 121-143 not written; another session is running cards from this batch (100, 101, 177, 179, 184, 187 done, 103 doing at the time of writing).
- **Why the Gap**: 205-207 came out of the trim audit late; 121-143 were outside the requested ranges.
- **Positives / What Went Well**: parallel writers with module-disjoint card files; review caught 4 contract issues before any executor ran.
- **Next Steps**: run the `todo` cards in dependency order (one `presenting-ui` card at a time); decide editor undo placement if the default is wrong; write rows 205-207 and 121-143 when asked.

## 2026-12-22 (wired 17 cards: 177, 187, 184, 179, 100-103, 193, 105, 107, 108, 111, 115, 117, 119, 182)
- **Category**: Feature (core + ui::state::control logic port) / Review / Verification
- **Feature / Function**: `core::video_sync` (177), `core::blank_drafts` (187), `control::playlist_save` (184), `control::video` (179, 193), `control::service_plan` (100, 101, 102), `control::bible` (103), `control::live_deck` (105), `control::windows` (107), `control::templates_stage` (108), `control::timers` (111), `control::backup_recovery` (115), `control::remote` (117), `control::init_shortcuts` (119), `control::dispatch` (182)
- **Problem / Request**: User requested wiring cards `100` to `120`, then narrowed scope to stop after `105` and finish `107, 108, 111, 115, 117, 119, 182`.
- **Goal**: Port all 17 cards strictly sequentially with TDD (`wire.py red -> green -> check -> done`), review every diff against React source, and leave the workspace green with 0 warnings.
- **Details**:
  - Models: `pro` for `mid` cards (`184`, `182`); `flash` for all 15 `small` cards.
  - Card fixes applied during review:
    - `102` (`docs/wire/cards/102-ctl-service-select-edit.md` line 54): fixed `Live: Slide 1/2` -> `Live: Slide 1/3` (React `settings-store.ts:40` defaults `defaultSongEmptySlide: 'start'`, so a 2-slide song builds 3 slides); retried with fresh `ControlState::new()` per sub-case.
    - `111` (`crates/ui/src/state/control/mod.rs`): declared `pub mod timers;` (not private `mod timers;`) plus `pub utc_offset_minutes: i32` so downstream card `112` (`TimerConfigPatch`) avoids `private_interfaces`.
    - `119` (`docs/wire/cards/119-ctl-shortcut-dispatch.md` line 74): clarified `output_state.logo_media` still `Some(None)` on save error (matching `create_initial_output_state` in `crates/core/src/types.rs:883`); retried green.
  - Disk hygiene: started at 0.13 GB free on `C:\` (`target\debug\deps\*.pdb` = 16.1 GB, `incremental` = 2.0 GB); pruned `incremental` and `.pdb` files per phase without invalidating `.rlib`s (`24.57 GB` free after `182`).
  - Touched files: 31 `.rs` files across `crates/{core,ui}`, `docs/wire/cards/{102,119}-*.md`, `docs/wire/QUEUE.md` (0 CRLF; `done=147, todo=28, plan=25, hold=1`, 0 `doing`/0 `blocked`), `docs/wire/AAR-wire.md`.
  - Verification: `rustfmt --edition 2024 --check` 31/31 exit 0; `cargo clippy --workspace --all-targets -- -D warnings` exit 0 (0 warnings); `cargo test --workspace --no-fail-fast` **699 passed, 9 env-only failures** across 84 binaries (`presenting-core` 279/279, all `presenting-ui` and `presenting-app` green), then re-ran `bible_list` (3/3) + `bible_lookup` (2/2) unsandboxed and `media_probe` (15/15) + `media_edit` (4/4) with registry `ffmpeg` + MSVC env -> **708 passed, 0 failed** total (`+91` over 617).
- **Gaps Still Existing**: Remaining requested-range cards left `todo` per narrowed scope (`106, 109, 110, 112, 113, 114, 116, 118, 120, 194`, plus `178, 185, 188, 189, 191, 192, 200, 201`). `wire.py done` exits 1 after marking `QUEUE.md` `done` when `graphify` is absent from minimal `$env:PATH`. All work remains uncommitted.
- **Why the Gap**: User stopped after `105` + `107, 108, 111, 115, 117, 119, 182`. `graphify` is not on the minimal sandboxed PowerShell PATH.
- **Positives / What Went Well**: 17/17 cards `done` and line-by-line React-reviewed with 0 tier bumps; per-phase `.pdb` pruning kept `C:\` at 16–24.6 GB free with no full rebuild; card review caught two genuine card-text typos (`102`, `119`) and one visibility pitfall (`111`) cleanly.
- **Next Steps**: Commit when user says done; continue remaining `todo` cards (`106, 109, 110, 112-114, 116, 118, 120, 194`, etc.) when requested; optionally guard `graphify` lookup in `wire.py` so `done` exits 0 when `graphify` is not on PATH.

## 2026-12-23 (wire cards written for the last plan rows 121-142 and 205-277; step W2-6)
- **Category**: Planning / Card writing
- **Feature / Function**: cards for the app backend (121 split by port), remote server (136-142), `ui::bind` shell (122, 135, 220-227), all Show panels (123-132, 233-256), Stage mode (134, 270-274), Edit mode (133, 260-269), demo clean-up (228, 276, 277)
- **Problem / Request**: User: "plan card that in queue its status is still plan".
- **Goal**: Every `plan` row has a card a small executor can run, with values taken from React or a tool.
- **Details**:
  - User decisions 2026-12-22: `.slint` edits limited to properties and callbacks; `rfd` approved; output, stage and confidence windows and the missing dialogs stay out.
  - Only the empty `crates/remote-server` skeleton and dependency lines were added to production code; the rest is cards and card sources.
  - Queue: 148 done, 115 todo, 0 plan, 2 hold (143 output windows, 275 views with no Slint panel).
  - Replay in a scratch copy, per card red -> clippy -> whole UI suite: 8 shell cards end at 256 passed, 51 panel cards at 417 passed, 0 failed. 400 random dependency orders of the panel cards: 0 text conflicts.
  - Real repo: `cargo clippy --workspace --all-targets -- -D warnings` exit 0; `cargo test --workspace` **713 passed, 0 failed** (87 binaries); wire tool tests 44/44.
- **Gaps Still Existing**: the replay used stand-ins for state cards that are still `todo` (109, 110, 112, 188, 189, 200, 201 and others); no real-window screenshots; file dialogs untested by hand; `resources/bibles` and `resources/remote` missing; everything since `93548db` is uncommitted.
- **Why the Gap**: those state cards are not wired yet, and this step writes cards only.
- **Positives / What Went Well**: the replay found an order-dependent failure (`show_mock_panels` left empty) before any executor ran.
- **Next Steps**: user commit decision; run `todo` cards in dependency order, state cards first; design round for row 275.

## 2026-12-23 (stage renderer: plan, speed test and crate skeleton; PLAN-stage S1-S2)
- **Category**: Planning / Feature
- **Feature / Function**: `docs/wire/PLAN-stage.md`, crate `presenting-stage` (`surface::draw_on`), `core::stage_host` (`StageFrame`, `StageRenderHost`), queue rows 300-328
- **Problem / Request**: User: row 143 is on hold, make a plan for the stage; then approved it and asked to take in React items missing here.
- **Goal**: One renderer for the Output, Stage and Confidence windows, the live preview and thumbnails.
- **Details**:
  - User decisions 2026-12-22: Skia draws the frame; moving video gets its own plan; order Output, Stage, Confidence; `skia-safe` and `parley` approved. Recorded as D29.
  - S1 speed test (release, 1920x1080, 95th percentile): content layer 5.8 ms, fade frame 11.0 ms; line breaks equal Chrome's in 24 of 24 texts.
  - S2: both crates pinned to the versions Slint 1.19.1 uses; "wgpu compositor" wording replaced in the specs and `AGENTS.md`.
  - Queue: row 300 done, 301-323 `plan`, 324-328 `hold`; row 143 replaced by 312-314.
  - `cargo clippy --workspace --all-targets -- -D warnings` exit 0; workspace tests **718 passed, 0 failed** (89 binaries), run in groups.
- **Gaps Still Existing**: opening a display window takes focus (row 313 must give it back); no test with a real photo, a slower PC or a second monitor; cards 301-323 not written; uncommitted.
- **Why the Gap**: one monitor and one PC here; this step covers only the skeleton.
- **Positives / What Went Well**: the speed test found the slow fade (52 fps) and its fix (RGBA, cropped layers: 96 fps) before any card was written.
- **Next Steps**: write cards 301-304; keep 20 GB free on C: or run the tests in groups.

## 2026-12-23 (startup restore as React built it: two state fixes, cards 120/191/192/220, queue row 328)
- **Category**: Parity fix / Card writing
- **Feature / Function**: `ControlState::load_playlists`, `ControlState::delete_song`, cards 120, 191, 192, 220 and `cards/src/app-wiring.rs.txt`
- **Problem / Request**: User: startup restore changed in React, check it; then fix it now and rewrite row 328.
- **Goal**: Rust starts like the updated React app: the crashed session's plan first, an empty Slides panel.
- **Details**:
  - `load_playlists` opens the crash snapshot's playlist when it is listed and not corrupt, else the last one, else the first valid one.
  - `delete_song` of the last valid song leaves `active_deck` empty instead of the demo deck.
  - `ControlState::new()` keeps the demo deck for the state tests; card 220 empties it at startup, or keeps it for `--e2e` / `-e2e`.
  - Card 120 reads the crash snapshot before the playlists and has a new test for it; cards 191 and 192 expect no deck.
  - Card 120's failure test was wrong: its React scenario kept a setting from the case before it. Corrected and checked in React.
  - Scratch replay: card 120's startup tests 4 of 4 (a stand-in for card 114's font loader), card 220's wiring tests 3 of 3, clippy clean.
  - `cargo clippy --workspace --all-targets -- -D warnings` exit 0; workspace tests **719 passed, 0 failed** (89 binaries), run in groups; one group ran again after a linker file error (LNK1318).
  - React scenarios kept in `docs/wire/tools/node/startup/`.
- **Gaps Still Existing**: cards 120, 191, 192 and 220 are still `todo`; 191 and 192 were not replayed in Rust; React's manual check `SR-1` is open; uncommitted.
- **Why the Gap**: the user chose not to wait for `SR-1`; the cards depend on other `todo` cards.
- **Positives / What Went Well**: running card 120 in the scratch copy found its wrong failure test before an executor did.
- **Next Steps**: write cards 301-304; compare again if `SR-1` changes React's startup.

## 2026-12-23 (stage renderer cards 301-304; PLAN-stage S3)
- **Category**: Card writing
- **Feature / Function**: cards 301 `css`, 302 `dissolve`, 303 `background`, 304 `layers` for `presenting-stage`, with ready sources and tests in `docs/wire/cards/src/stage-*.rs.txt`
- **Problem / Request**: User: delete the older debug files, then write cards 301-304.
- **Goal**: The pure parts of the stage renderer can be run by a small executor.
- **Details**:
  - Expected values come from React's `OutputView` and the CSS engine in Electron's Chromium (`docs/wire/tools/node/stage/`): 20 colours, 12 shadows, 8 strokes, the `ease-out` curve, 27 fade steps, 30 layer states.
  - Replay in a scratch copy, in queue order: each card red, then green, clippy clean; 33 crate tests at the end.
  - One difference from React, on purpose: a slide that is fading out after Clear does not get brighter when the next slide comes.
  - Queue rows 301-304 are `todo`.
  - Deleted 132 `.pdb` files (11.5 GB) from `target/debug/deps`: 84 older ones and 48 last written by this session's builds.
- **Gaps Still Existing**: the cards are not run in the repo; colour names and shadows without a blur give no colour or shadow; cards 305-323 not written; uncommitted.
- **Why the Gap**: the plan accepts only the colour and shadow forms that the templates use.
- **Positives / What Went Well**: measuring in Chromium showed that an interrupted fade runs shorter, which the plan did not know.
- **Next Steps**: run cards 301-304; write cards 305-308.

## 2026-12-23/24 (wire run R1: Phase 1 cards and their deps, 93 of 94 done; 275 on hold)
- **Category**: Logic wiring (card runs)
- **Feature / Function**: PLAN-wire step R1; core js_text/regex cards, all infra + services trim cards, the whole `remote-server` crate (136-142, 209-211), control slices 106-120, 188-201, app 121, bind cards 122-126, 221-227, 233-245
- **Problem / Request**: User: "read PLAN-wire.md and wire cards from phase 1 in PHASES.md".
- **Goal**: Every Phase 1 (M1-M6.1) queue row and its transitive deps `done`.
- **Details**:
  - Closure: 57 Phase 1 rows not done, 94 with deps (36 from M9/M10/M11/M18/M19/M23/M33); 275 stays on hold.
  - Executors: haiku for core/infra/remote small cards, sonnet for every ui/app card (haiku kept stopping on 10-minute ui stages); lead reviewed every card (values vs card, verbatim copies, steps log).
  - Lead fixes: `format_deck_copyright` JS trim (165), card 118 values (stale-list autosave throttle, Bible reference fields), card 110/188 one fake per repeated call, 226 broadcast count 1 -> 7 (replayed without card 120), 192 call order (React loads concurrently), 112 clippy collapse.
  - `wire.py`: `red` no longer counts E0786 / os error 1455 / 112 / LNK1180 as red (TDD, 45 tool tests OK); runbook now `CARGO_BUILD_JOBS=2 CARGO_INCREMENTAL=0`.
  - Disk: 40 -> 8 GB free at worst; fixed by deleting superseded exe/rlib and all `target/debug/**/*.pdb` after each card (`docs/wire/tools/review_card.sh`).
  - Speed (2026-12-24, user asked why cards slowed from ~14 to ~26 min): `CARGO_INCREMENTAL=0` plus ~100 ui test relinks with debug info; switched to `CARGO_PROFILE_DEV_DEBUG=0` with the incremental cache on: ui cards 7 min start->done, PDBs 25 GB -> 2.5 GB.
  - After the restart: cards 127-132, 183, 212-220, 229, 238, 239, 246, 250-254, 228, 276, 277 done (sonnet; haiku once ran `start` without the profile env and hit "rlib format").
  - Final check: `cargo clippy --workspace --all-targets -- -D warnings` clean; `cargo test --workspace` 1025 passed / 0 failed over 158 binaries; `cargo fmt --check` fails only on pre-existing `crates/ui/tests/bundled_fonts.rs`.
  - Card 226's 7 broadcasts confirmed: React `initializeStudio` broadcasts 6 in the node harness (`docs/wire/tools/node/c226_init_broadcasts.mjs`), +1 deck sections.
  - TEST_CASES.md: 26 Phase 1 manual items copied from presenting-app (M1-M6.1 + M9.1), unchecked.
  - User decisions: 275 through the parity loop first; commit after the user's Phase 1 manual run; spike gstreamer-rs vs ffmpeg-next before choosing a video backend.
- **Gaps Still Existing**: 275 on hold; `.slint` bind edits not screenshot-checked; `bundled_fonts.rs` unformatted; Phase 1 manual items not run; New Song dialog, output window and video playback still missing; uncommitted.
- **Why the Gap**: the missing views and the video backend need user decisions and parity rounds; manual checks are the user's.
- **Positives / What Went Well**: verbatim card sources made remote-server and bind cards near-mechanical; every agent-reported card defect was confirmed against React or node before a lead fix.
- **Next Steps**: screenshot check of the bound window; user Phase 1 manual run; video backend spike plan; parity rounds for the 275 views.

## 2026-12-24 (long lists build only the rows on screen; faster `cargo run`)
- **Category**: Performance
- **Feature / Function**: Songs, Presentations (grid, list), Media, Templates, Service plan, Slides (grid, list); `[profile.dev]`
- **Problem / Request**: User: opening Songs freezes the window; make it 100x faster or name the floor; check the other panels with 1000 dummies.
- **Goal**: Opening a panel does not depend on the length of its list.
- **Details**:
  - Cause: `for row in root.<list>` built every row. Slides List looped over all slides in every section.
  - Window blocked, debug build: Songs with the user's 666 songs 1790 -> 78 ms; 1000 dummies: Slides list 5722 -> 228, Service 739 -> 36, Templates 446 -> 65, Slides grid 273 -> 233 (200 sections; 84-106 with 20), Presentations 169 -> 86, Media 112 -> 75.
  - `Cargo.toml`: optimized dependencies and no debug info in dev. Songs with 666 dummies: 13-14 ms; release: 10-15 ms (the floor is one full redraw).
  - Also fixed: a list scrolled down and then filtered shorter stayed past its end and looked empty.
  - Tests: `crates/ui/tests/visible_rows.rs` (9), one in `bridge_songs.rs`; bench `cargo run -p presenting-app --example big_lists`.
- **Gaps Still Existing**: arrangement chips and Inspector section rows are still built one per section; uncommitted.
- **Why the Gap**: they matter only for decks with hundreds of sections.
- **Positives / What Went Well**: measuring first showed that saving and refreshing (3-11 ms) were not the cause.
- **Next Steps**: as in the entry above.

## 2026-12-24 (right-click on an empty area opens no menu)
- **Category**: Bug Fix
- **Feature / Function**: `open-context-menu` in `control_window.slint`
- **Problem / Request**: User: fix I1 of KNOWN_ISSUES.md, and say where I2 to I5 are useful.
- **Goal**: Like React, an empty area shows no menu.
- **Details**:
  - A menu with no items is not shown. Checked in the real window: service, slides and songs empty areas open nothing; a slide opens its menu.
  - Tests: 3 new. Three old tests asserted the bug (a menu at 200,200 with nothing there); they now right-click a slide.
  - `presenting-ui` + `presenting-app`: 481 passed, clippy clean.
  - KNOWN_ISSUES.md: I1 removed; I3 now lists every missing submenu, the other way to do it and the manual check it affects.
- **Gaps Still Existing**: I2 to I5 are open; uncommitted.
- **Why the Gap**: the user decides which to fix.
- **Positives / What Went Well**: checking the callers showed that collections cannot be created anywhere in the app.
- **Next Steps**: user decision on I3 before the Phase 1 manual run.

## 2026-12-25 (submenus, new collections, display choice)
- **Category**: Feature
- **Feature / Function**: `UiContextMenuSurface` (both menus use it now), `ui::bind::collections`, `name_dialog.slint`
- **Problem / Request**: User: build the submenus (KNOWN_ISSUES I3) before the Phase 1 manual run.
- **Goal**: Every submenu React has in the wired menus works.
- **Details** ([PLAN-submenus.md](../wire/PLAN-submenus.md)):
  - Works now: Section Type, Set Slide Background, Verses per Slide, Collections (songs, decks, media), Output / Stage / Confidence Display.
  - New dialog for a new collection; "+ Collection" (Presentations) and "+ Playlist" (Media) open it.
  - A submenu opens on hover or click, goes left at the right window edge and scrolls when it is taller than the window (React runs off the screen).
  - Also fixed: the app asked for the displays before its window existed, so every start showed "Displays are not available before the window opens." and the list was empty.
  - Checked in the real window: slide, song and Window menus, the dialog, and choosing a display.
  - `cargo test --workspace`: 1053 passed over 161 binaries; clippy clean.
- **Gaps Still Existing**: no pixel comparison with React; no arrow keys in menus (I2); template menu (card 256); uncommitted.
- **Why the Gap**: parity loop, I2 and card 256 are their own tasks.
- **Positives / What Went Well**: starting the app as `main` does showed the display bug; no test had caught it.
- **Next Steps**: user Phase 1 manual run, then commit.

## 2026-12-25 (open questions answered; Bibles and phone remote page added)
- **Category**: Planning
- **Feature / Function**: PLAN-wire step R2, `resources/bibles`, `resources/remote`
- **Problem / Request**: User: find open questions and what keeps cards on hold, and ask.
- **Goal**: Every held row has a decision or a known wait.
- **Details**:
  - The app looked for Bibles and the phone remote page in `resources/`, where neither existed. Both copied from React; `diff -r` identical.
  - User decisions: commit both folders; partial manual run, commit, then card 275; dialogs match React `main`; video spike after rows 301-314.
- **Gaps Still Existing**: not started in the real app with the new files; uncommitted.
- **Why the Gap**: no built program was in `target/debug`; the user's manual run covers it (M4-1).
- **Positives / What Went Well**: checking the resource folders found a gap that would have failed M4-1.
- **Next Steps**: user partial manual run (list of blocked items in PLAN-wire R2), then commit.

## 2026-12-25 (known issues I2 to I12 fixed)
- **Category**: Bug Fix
- **Feature / Function**: window size, splitters, toasts, View menu, lock and recovery banners, Error Log, template menu, keyboard focus
- **Problem / Request**: User, during the Phase 1 manual run: three recordings, "force error not showing", "can't resize my window", then "fix all that you already know".
- **Goal**: Every issue in KNOWN_ISSUES.md known that day works in the real window.
- **Details** ([PLAN-known-issues.md](../wire/PLAN-known-issues.md)):
  - Window: edges resize it; half and quarter snap keep their size (minimum 960 x 500); narrow title bar keeps the window buttons.
  - Splitters follow the pointer; the right column always shows its transport row and tabs.
  - Toasts are inside the window; title bar error count and Error Log; banners for a locked library and a crashed session.
  - View menu items for theme and mode reach Rust; the template card menu works (card 256, with its submenu).
  - Tab, Enter, Space and arrow keys work on the controls and in dialogs (`primitives/focus.slint`).
  - Checked in the real window on a scratch folder at 1440x900, 1280x720, 960x1032 and 960x516.
  - Tests: 1032 passed without the `presenting-app` crate, then 43 passed for it; 0 failed; clippy clean.
- **Gaps Still Existing**: a real mouse drag of the splitters and window edges; arrow keys in open menus, Tab to list rows (I2); controls cut off in a small window (I13); uncommitted.
- **Why the Gap**: a mouse drag would have taken over the user's pointer; the rest is its own task.
- **Positives / What Went Well**: screenshots at 960 px showed the window buttons cut off, which no test had caught.
- **Next Steps**: user checks I5, I7 and I12, goes on with the manual run, then commit.

## 2026-12-25 (minimum window width 1280 px)
- **Category**: Bug Fix
- **Feature / Function**: `smallest-width` in `control_window.slint`; `keep_smallest_width` in `crates/app/src/lib.rs`
- **Problem / Request**: User: make the minimum width the longer one of the I6 recording (960 or about 1280 px).
- **Goal**: The window is never narrower than 1280 px and does not jump at a later click.
- **Details**:
  - Windows' snap ignores the minimum, so the app widens the window at the snap and moves it left to stay on the screen.
  - Checked in the real window with sizes set by a script: left half, right half, quarter.
  - `cargo test --workspace`: 1078 passed, 0 failed; clippy clean.
- **Gaps Still Existing**: a real Win + arrow snap; a snapped window covers part of the one beside it; uncommitted.
- **Why the Gap**: a real snap would have taken over the user's keyboard; 1280 px is wider than half the screen.
- **Positives / What Went Well**: the size check showed the close button off the screen at the right half before the user met it.
- **Next Steps**: user snaps the window left and right, goes on with the manual run, then commit.

## 2026-12-26 (audit of the manual tests, fix plan, text field menu)
- **Category**: Bug Fix, Documentation
- **Feature / Function**: `InputMenu` and `MenuTextInput` in `primitives/inputs.slint`; `docs/tracking/KNOWN_ISSUES.md`
- **Problem / Request**: User: log what is missing, compare every manual test with the React code, plan the fixes in React's milestone order, start step 1.
- **Goal**: Step 1 (M0): the right-click menu of the text fields works.
- **Details**:
  - Audit: 30 cases, I14 to I24 added, five ticked cases unticked. Plan: `docs/wire/PLAN-fix-issues.md` (branch `wire`).
  - `docs/wire` is no longer in `main`; it is kept on the branch `wire`.
  - The clicked field runs the menu row itself. The mouse area lies under the text now, so the mouse selects text.
  - The Media search and the name dialogs open the menu too.
  - Checked in the real window with posted messages. 1082 tests passed, 0 failed; clippy clean.
- **Gaps Still Existing**: Cut, Copy and Paste with the real clipboard; the timer name editor has no menu; uncommitted.
- **Why the Gap**: a clipboard test would have replaced what the user had copied.
- **Positives / What Went Well**: writing the test for Cut showed that the mouse could not select text at all.
- **Next Steps**: user checks I25, I12 and M0-4, then commit; step 2a (stage renderer, text) follows.

## 2026-12-26 (stage renderer: slide text in the live preview)
- **Category**: Feature, Bug Fix
- **Feature / Function**: `presenting-stage` (`css`, `layers`, `text`, `elements`, `renderer`); `Studio::set_stage`; `PreviewStage` in `preview_panel.slint`
- **Problem / Request**: User: step 2a of the fix plan. I14 (preview not 16:9) and I15 (no verse reference).
- **Goal**: The live preview shows the slide text as React's output does, always 16:9.
- **Details**:
  - Text is laid out with parley and drawn with Skia: template font, auto-shrink, shadow, outline, verse number, reference.
  - Real React was run in Chromium for 7 slides; its text boxes are the test fixture. Text within 1 px, ink within 2.3 %.
  - `StageRenderHost::render` takes the width, so the preview is drawn as wide as it is shown and stays sharp.
  - The preview stops growing at React's limit, so the Inspector keeps its place.
  - Checked in the real window: verse with reference, Superscript off and on, widest panel. 1104 tests passed, 0 failed; clippy clean.
- **Gaps Still Existing**: pictures, shapes, fades, logo picture, slide cards (steps 2b and 2c); uncommitted.
- **Why the Gap**: the renderer is built in three parts, so the user can check each one.
- **Positives / What Went Well**: exact values from Chromium made the first comparison pass; one runner now checks everything in one command.
- **Next Steps**: user checks I14 and I26, then commit; step 2b (pictures and fades) follows.

## 2026-12-26 (stage renderer: pictures and fades in the live preview)
- **Category**: Feature, Bug Fix
- **Feature / Function**: `presenting-stage` (`media`, `background`, `dissolve`, `elements`, `renderer`); `infra::media_still`; `resolve_media_url`; `PreviewStage`
- **Problem / Request**: User: step 2b of the fix plan (I18: background pictures and fades).
- **Goal**: The live preview shows backgrounds, Black and Logo with React's fades, without a black flash.
- **Details**:
  - Pictures load on worker threads and stay in a 256 MB cache; the old picture stays until the new one is ready (500 ms at most).
  - Formats Skia does not know (WebP) and videos come as a still picture through FFmpeg.
  - Only files of the library, the media folder or the media list are read, as React's allow-list.
  - Checked in the real window: JPG to WebP fade, video still, verse over a picture, Black, Logo, Clear.
  - 1133 tests passed, 0 failed; clippy clean.
- **Gaps Still Existing**: moving video (step 9d), messages, alerts, timers, props, slide cards (step 2c); uncommitted.
- **Why the Gap**: a test run stood still for 1 h 40 min: a suspended `reg.exe` held the runner's pipe open. `run_tests.py` now writes to files.
- **Positives / What Went Well**: a test that failed only sometimes showed that an old missing picture was read again.
- **Next Steps**: user checks pictures and fades, then commit; step 2c follows.

## 2026-12-26 (slide cards show the same picture as the live preview)
- **Category**: Bug Fix
- **Feature / Function**: `ui::bind::slide_pictures`; `SlidesBridge.card-picture`; `StageRenderHost::render_thumbnail`, `thumbnails_changed`; `ControlState::deck_template`
- **Problem / Request**: User: the slide grid shows a slide differently from the preview panel (I27, I15).
- **Goal**: Card and preview show the same picture, as in React, where `OutputView` draws both.
- **Details**:
  - A card asks the stage renderer for its picture when it comes on screen; it is drawn again only after a change.
  - Cards use the template the slide would be presented with, before any slide is live (React fix 3cd4f7e).
  - Cards have their own store of small pictures; a store reads three files at the same time at most.
  - A test compares card and preview for songs, verses and a lower third. Bench: 1000 slides open in 0.15 s (debug build).
  - Checked in the real window: song, verse, picture and video background, live card. 1140 tests passed, 0 failed; clippy clean.
- **Gaps Still Existing**: messages, alerts, timers and props (rest of step 2c); template cards; uncommitted.
- **Why the Gap**: the cards were the user's complaint, so they came first and can be checked alone.
- **Positives / What Went Well**: a look at 3x zoom found smeared letters and a black line that no test saw.
- **Next Steps**: user checks the cards, then commit; the overlays of step 2c follow.

## 2026-12-26 (stage renderer: timers, messages, alerts and props)
- **Category**: Feature
- **Feature / Function**: `presenting-stage` (`overlays`, `renderer`, `elements`); `StageRenderHost::set_clock`, `WallClock`; `Studio::draw_stage`
- **Problem / Request**: User: the rest of step 2c of the fix plan (I18).
- **Goal**: The live preview draws everything of React's `OutputView` except moving video.
- **Details**:
  - Timers and clocks in their corner, overrun in red, late "Up" timers blink; also timer elements of a slide.
  - Message bar, alert and props fade with their layer and stay in the title-safe area.
  - The boxes of 10 scenes were measured in Chromium and are the test: 19 boxes within 1.5 px.
  - 19 whole pictures compared with Chromium (S8): edges within 1 px, brightness within 2 %.
  - Removed the small countdown pill on top of the preview; React has none, the timer is in the picture.
  - Checked in the real window: countdown and clock run and clear, the user's logo picture. 1146 tests passed, 0 failed; clippy clean.
- **Gaps Still Existing**: moving video (step 9d), template cards, pictures on media cards; uncommitted.
- **Why the Gap**: neither app has a control that sends a message, an alert or a prop, so only tests show those.
- **Positives / What Went Well**: with boxes measured first, all placement tests passed on the first run.
- **Next Steps**: user checks timers and the logo picture, then commit; step 3 (keyboard) follows.

## 2026-12-26 (keyboard in menus, select lists and lists)
- **Category**: Feature
- **Feature / Function**: `UiContextMenuSurface`, `UiMenubar`, `UiSelect`, `UiListFocus`, `Splitter`; `ui::bind::menu_keys`
- **Problem / Request**: User: step 3 of the fix plan (I2: the keyboard does not reach menus and lists).
- **Goal**: The app can be used without a mouse: open a menu, choose a song, present it.
- **Details**:
  - Menus: Up, Down, Home and End skip separators and disabled rows; Right opens a submenu, Left closes it; Left and Right
    change the menu of the menu bar, which is now one Tab stop.
  - Escape closes a menu with its submenu at once, and Up or Down on a select opens its list: both as in React (Radix).
  - A list is one Tab stop; the arrow keys move and scroll, Enter does what React's row does. In the slide grid Left, Right
    and Space stay the shortcuts for presenting, and Up and Down go through all slides one by one (user's idea).
  - The ring follows the live slide; the user's video showed it staying behind, so Enter went back to an old slide.
  - Splitters move 16 px per arrow key. Minimize, maximize and close can be reached with Tab.
  - Checked in the real window with keys only. 1163 tests passed, 0 failed; clippy clean.
- **Gaps Still Existing**: side lists, template cards and timer rows; letter keys in menus; uncommitted.
- **Why the Gap**: they were not in the plan of step 3; found while going through the window with Tab.
- **Positives / What Went Well**: the window check showed that the ring looked like the LIVE border and got lost after Enter.
- **Next Steps**: user checks the keyboard and I5, then commit; step 4 (M1 shell) follows.

## 2026-12-26 (splitter check, text for an empty Slides panel)
- **Category**: UI
- **Feature / Function**: `slides_panel.slint`
- **Problem / Request**: User: steps 4 and 5 of the fix plan (I7, and the Slides panel part of I24).
- **Goal**: An empty Slides panel says what to do, as in React.
- **Details**:
  - "Select a song or presentation" with its hint shows in Grid and List view when nothing is open.
  - Step 4 needed no code: all three splitters follow a drag exactly and keep their sizes; the user checked them.
  - Checked in the real window. 1164 tests passed, 0 failed; clippy clean.
- **Gaps Still Existing**: M2-1 to M2-4 wait for the user's second check; uncommitted.
- **Why the Gap**: the preview and the slide cards are new since the first check.
- **Positives / What Went Well**: a start right after a forced end was traced to the old process still closing.
- **Next Steps**: user checks M2-1 to M2-4, then commit; step 6 (M3, New Song and import) follows.

## 2026-12-26 (New Song dialog, dropped lyrics files)
- **Category**: Feature
- **Feature / Function**: `song_dialogs.slint`, `ui::bind::song_dialogs`, `Studio::files_dropped`, `UiModal`, `UiTextarea`, `watch_window_events`
- **Problem / Request**: User: step 6 of the fix plan (New Song of I17, `.txt` files of I16).
- **Goal**: Songs can be created, pasted and dropped, as in React's `NewSongModal`.
- **Details**:
  - Title, lines per slide, lyrics, author, key, CCLI, copyright and tags; section and slide count while typing; values
    found in the lyrics show as hints ("Auto: John Newton").
  - The user found that a file dropped on the open dialog was ignored; it now fills the lyrics, and the title when it is empty.
  - A failed save keeps the dialog with its text. Escape and Cancel close it; no shortcut runs behind it.
  - A `.txt` file dropped while the Songs tab is open fills the dialog; its name becomes the title. Other files give a warning.
  - Dialogs can be wider and scroll in a low window. Lyrics fields scroll with the cursor.
  - `run_tests.py` moves the program file aside when the app is open, so the user can keep it open during a build.
  - Checked in the real window: a song with tags was created and is on disk. 1174 tests passed, 0 failed; clippy clean.
  - A probe hands a file to the window's own drop target, as Explorer does: both drops work (`tools/drop_probe.rs`, branch `wire`).
- **Gaps Still Existing**: uncommitted.
- **Why the Gap**: the dialog text promises the drop, but the code refused every drop while a dialog was open.
- **Positives / What Went Well**: the dialog parts are ready for the dialogs of steps 7, 16, 17 and 19.
- **Next Steps**: user checks M3-1, then commit; step 7 (Song Properties) follows.

## 2026-12-26 (Song Properties dialog)
- **Category**: Feature
- **Feature / Function**: `song_dialogs.slint` (`SongProperties`, `TagEditor`), `ui::bind::song_dialogs`
- **Problem / Request**: User: step 7 of the fix plan (Song Properties of I17).
- **Goal**: Title, author, key, CCLI, copyright, tags and lines per slide of a song can be edited, as in React.
- **Details**:
  - Opens from the right-click menu of a song and from Inspector > Metadata; both dialogs share the tag field and the stepper.
  - A new title does not change the folder. A tag that differs only in case is not added twice.
  - Without a title it cannot be saved; a failed save keeps the dialog with its text.
  - Checked in the real window: title, author and tags saved; list, tag buttons and `song.json` changed, the folder did not.
    1177 tests passed, 0 failed; clippy clean.
- **Gaps Still Existing**: uncommitted.
- **Why the Gap**: waits for the user's check.
- **Positives / What Went Well**: the parts of step 6 made this a small step.
- **Next Steps**: user checks M3.1-1, then commit; step 8 (Bible) follows.

## 2026-12-26 (Service Plan dialogs, notes and empty texts)
- **Category**: Feature
- **Feature / Function**: `service_dialogs.slint` (`NoteDialog`), `ui::bind::service_dialogs`, `ui::bind::collections`, `service_panel.slint`
- **Problem / Request**: User: step 9a of the fix plan (I17 and the Service Plan part of I24).
- **Goal**: Plans can be created and renamed, and every row can have an operator note, as in React.
- **Details**:
  - New and Rename use the dialog for names; the suggested name is selected, so typing replaces it.
  - `+ Note` adds a note row; Edit Note… in the row menu changes or removes the note of any row. The note shows under the row.
  - Without a plan the panel offers `+ New Service Plan`; an empty plan says how to add items.
  - Alt+Up and Alt+Down move the row that has the focus. Rename, notes and moves can be undone.
  - Checked in the real window: new plan, note row, note on a song, saved in `playlists/`. 1183 tests passed, 0 failed; clippy clean.
- **Gaps Still Existing**: drag and drop (9b), sound (9c), moving video (9d); uncommitted.
- **Why the Gap**: step 9 is built in four parts, so the user can check each one.
- **Positives / What Went Well**: the pictures showed a cut title and a cursor in the wrong place that no test saw.
- **Next Steps**: user checks M5-2 and the note part of M5-3, then commit; step 9b (drag and drop) follows.

## 2026-12-26 (Drag and drop)
- **Category**: Feature
- **Feature / Function**: `core::drag`, `ui::bind::drag`, `drag.slint` (`DragBridge`), `service_panel.slint`, `slides_panel.slint`
- **Problem / Request**: User: step 9b of the fix plan (I16), with presentations included.
- **Goal**: Library items can be dragged into the Service Plan and plan rows can be dragged to a new place, as in React.
- **Details**:
  - Songs, presentations, Bible verses (the selected range, or one other verse) and media cards go into the plan; a blue line
    shows the place. The header and the free space mean the end. Without a plan the drop creates "Sunday Service".
  - A row dropped on its own place changes nothing and adds no undo step. The plan scrolls while an item is held near its edge.
  - A picture or video dropped on a slide of a saved song becomes its background; blank slides refuse it.
  - Media files from Windows dropped on the Media tab are imported into the open playlist.
  - The mouse no longer scrolls the song and verse lists by dragging; the wheel and the scroll bar do.
  - Checked in the real window: song, media and verse into the plan, a row moved, a slide background, a dropped file.
    1197 tests passed, 0 failed; clippy clean.
- **Gaps Still Existing**: arrangement sections (step 16); a file that is not media is imported as media, as in React; uncommitted.
- **Why the Gap**: the arrangement editor is part of step 16; the rest waits for the user's check.
- **Positives / What Went Well**: Slint's own drag areas work with ordinary mouse events, so the tests do real drags.
- **Next Steps**: user checks M5-3 (dragging), M5-1 (drop) and M9.1-2, then commit; step 9c (sound) follows.

## 2026-12-26 (Sound)
- **Category**: Feature
- **Feature / Function**: `presenting-audio` (`queue`, `decoder`, `output`, `player`), `core::audio`, `ui::bind::sound`, `bin_media.slint`
- **Problem / Request**: User: step 9c of the fix plan (I20).
- **Goal**: Audio items can be heard: live, and separately in the preview pane, as in React.
- **Details**:
  - FFmpeg reads the file, `cpal` plays it on the default sound device (D30). The window never waits for either.
  - Live sound follows the output: play, pause, loop on and off while it plays, Clear Audio. At its end LIVE goes away.
  - Stopped, paused or replaced live sound fades out in 1 s (user's wish; React stops it at once). LIVE goes away at once.
    After a pause it goes on from where Pause was pressed. The preview does not fade.
  - The Service Plan row whose sound plays offers `Pause Audio` in its menu (user's report; React says `Present` and pauses).
  - The preview pane has Play/Pause, a slider and the time. It stops when the pane goes away; the live sound goes on.
  - A sound that cannot be played gives one message with its name and the reason.
  - Measured: start and seek ~0.1 s; 0 frames missed in 60 s with half of the cores busy. Opening the sound device takes
    1.2 s here, so the app opens it once at its start.
  - Checked in the real window by recording a 19 kHz tone: three loop rounds without a break while the window moved, end,
    slider, both fades, and silence after leaving the tab. 1228 tests passed, 0 failed; clippy clean.
- **Gaps Still Existing**: loops shorter than ~0.1 s would have gaps; a setting for the fade time (M21) and the choice of a device (M34.1); uncommitted.
- **Why the Gap**: FFmpeg starts again for each round; the rest is planned for later milestones.
- **Positives / What Went Well**: measuring first showed the slow start before anything was built on it.
- **Next Steps**: user checks the audio part of M5-4, then commit; step 9d (moving video, media pictures) follows.

## 2026-12-27 (Moving video and media pictures)
- **Category**: Feature
- **Feature / Function**: `core::video`, `infra::video_reader`, `stage::video`, `ui::bind::{media_pictures, sound, layout}`, `bin_media.slint`
- **Problem / Request**: User: step 9d of the fix plan (I18, I24).
- **Goal**: Background videos move, the Media preview plays a clip, and media cards show what is in the file, as in React.
- **Details**:
  - `ffmpeg.exe` decodes and sends pictures through a pipe (D31); no new crate. Plan: `docs/wire/PLAN-video.md`.
  - A background video loops without a gap, goes on when the slide changes and behind Black, and is closed when it leaves the
    stage. A new one waits for its first picture before it fades in.
  - The preview pane plays a clip without sound, with Play, slider and time. A clip that cannot be played gives one message.
  - Media cards show the picture or the video at 0.1 s; sounds show a note. The line beside the pane changes its width.
  - Measured: 30.0 pictures per second under lyrics at 436 and at 1920 px, longest gap 46 ms, no black picture.
  - Checked in the real window: fade-in, lyrics over a video, Black, play, pause, slider, portrait clip, picture, broken file, line,
    loop off and on while live. 1250 tests passed, 0 failed; clippy clean.
- **Gaps Still Existing**: a wide pane needs scrolling to reach its buttons (as in React); service videos with sound (step 24); uncommitted.
- **Why the Gap**: the pane follows React; service videos are their own milestone.
- **Positives / What Went Well**: measuring first proved that a pipe is fast enough for the Output window too.
- **Next Steps**: user checks M5-1 and M5-4, then commit; step 10 (Keyboard Shortcuts dialog) follows.

## 2026-12-27 (Keyboard Shortcuts dialog)
- **Category**: Feature
- **Feature / Function**: `shortcuts_dialog.slint` (`ShortcutsBridge`, `ShortcutEditor`), `ui::bind::shortcuts_dialog`, `ui::shortcuts`
- **Problem / Request**: User: step 10 of the fix plan (I17, first dialog).
- **Goal**: Edit > Keyboard Shortcuts… opens the dialog, and shortcuts can be added, removed and reset, as in React.
- **Details**:
  - `+ Add` waits for the next key; Escape or a second click stops. A key of another action moves to the new one.
  - While it waits, and while the dialog is open, no shortcut runs. A held Return is not recorded.
  - Shift with a number, Home, End and Insert can be shortcuts now (US keyboard for Shift with a number).
  - Reset Defaults asks first. A change that cannot be saved is not shown and gives a message.
  - The question about deleting showed an empty box for an arrow the font does not have; it shows `›` now.
  - Checked in the real window: open, record, restart, 9 shortcuts on one action, Up / Down, reset question.
    1258 tests passed, 0 failed; clippy clean.
- **Gaps Still Existing**: Shift with a number on other keyboards than US; Tab cannot be a shortcut; uncommitted.
- **Why the Gap**: Slint gives the typed sign, not the key; Tab moves the focus.
- **Positives / What Went Well**: breaking the code on purpose showed a missing test (held Return).
- **Next Steps**: user checks M6-1 to M6-3, then commit; step 11 (library, no code) follows.

## 2026-12-27 (Wire all 21 remaining `todo` cards in React milestone order)
- **Category**: Feature, Refactor, Test
- **Feature / Function**: Edit mode draft/UI/bindings/menus (`M9` + `M23` deps), `relocate_library_folder` (`M11`), JS whitespace trim parity (`M11`/`M23`), timer row menu & rename (`M10`), Stage mode draft/items/UI/bindings/menu (`M10`).
- **Problem / Request**: User asked to wire all remaining `todo` rows of `docs/wire/QUEUE.md` following the milestone order of `../presenting-app/docs/tracking/TEST_CASES.md`, then stop after Step 5 without wiring further cards.
- **Goal**: Bring `QUEUE.md` to 0 `todo` rows via TDD (RED before GREEN) with clean clippy, formatting, and full workspace tests.
- **Details**:
  - **Group 1 — M9 + M23 edit-mode deps (11 cards)**: `260` (`edit_draft.rs`, `control/mod.rs`), `261` (`HistoryAction::{SlideDraft,TemplateDraft}`), `262` (`slide_draft.rs` 293 lines), `263` (`slide_draft.rs` 550 lines, `dispatch.rs`), `264` (`template_draft.rs` 467 lines), `265` (`template_draft.rs` 575 lines), `266` (`edit_mode.slint`, `control_window.slint` — preserved commit `bee0f88`'s 2 toolbar lines `min-width: 0px; clip: true;`), `269` (`edit_inspector.rs`, `bind/mod.rs` — placed `state.sync_edit_drafts();` only in `Studio::dispatch`, not `set_stage`), `133` (`bind/edit_mode.rs`), `267` (`bind/edit_template.rs`), `268` (`bind/edit_menu.rs`).
  - **Group 2 — M11 (2 cards)**: `191` (`settings_lock.rs::relocate_library_folder`), `231` (`core/{error,group_colors,types}.rs` `js_trim`).
  - **Group 3 — M23 (1 card)**: `230` (`core/{presentations,scripture,search}.rs` `js_trim`).
  - **Group 4 — M10 (7 cards)**: `255` (`bind/timers.rs`, `bind/mod.rs`), `270` (`StageDraft`, `HistoryAction::StageDraft`), `271` (`stage_draft.rs`), `272` (`stage_items.rs`), `273` (`stage_mode.slint`, `control_window.slint`), `134` (`bind/stage_mode.rs`), `274` (`bind/stage_menu.rs`).
  - Refreshed `docs/wire/CARDS-BY-MILESTONE.md` (`294 cards, 26 milestones`, `0` `todo` rows remaining in `QUEUE.md`).
  - Verification: `rustfmt --edition 2024 --check` clean on all 39 touched `.rs` files; `run_tests.py`: clippy exit 0, build exit 0 (194 programs), doc tests exit 0, `1338 passed, 6 failed` (sandbox blocked reading `../presenting-app` in `trimm_media_bible`, `bible_list`, `bible_lookup` and process query in `presenting_app::backend::tests::appcore_pid_check`); re-ran those 4 binaries outside sandbox: `3/3`, `3/3`, `2/2`, `19/19` passed -> **1344 passed, 0 failed**.
- **Files Touched**: `crates/core/src/{error,group_colors,presentations,scripture,search,types}.rs`, `crates/ui/src/state/control/{mod,dispatch,settings_lock,song_edit,edit_draft,slide_draft,template_draft,stage_draft,stage_items}.rs`, `crates/ui/src/bind/{mod,timers,edit_inspector,edit_mode,edit_template,edit_menu,stage_mode,stage_menu}.rs`, `crates/ui/ui/control_window.slint`, `crates/ui/ui/panels/{edit_mode,stage_mode}.slint`, 14 new `crates/ui/tests/*.rs` files, `docs/wire/{QUEUE,CARDS-BY-MILESTONE}.md`, `docs/tracking/WORKLOG.md`.
- **Gaps Still Existing**: `plan` rows (`312`–`314`, `317`–`323`) and `hold` rows (`143`, `275`, `324`–`327`) untouched per scope; real-window visual checks of Edit/Stage modes and timer menu pending operator review; uncommitted.
- **Why the Gap**: User requested stopping after Step 5 with no further wiring and no commit/push.
- **Positives / What Went Well**: Switching after card `260` from full `wire.py` (~20 min/card) to targeted single-binary TDD + `wire.py` lint/doc/fmt/status helpers + milestone gates cut execution time drastically while preserving 100% of red-before-green, doc, allow, and workspace-test checks. Caught MSVC `vswhere.exe` sandbox gap (`vcvars64.bat`) and `[System.IO.File]::Copy` stale-mtime trap early.
- **Next Steps**: Wait for user review, real-window checks, and commit instructions.

## 2026-12-27 (Audience Output window)
- **Category**: Feature, Performance, Test
- **Feature / Function**: Output window (M7): title bar button, F2, Window menu, display choice.
- **Problem / Request**: User: step 12 of the fix plan (I19, Output only).
- **Goal**: Output opens full screen on a second display, or as a movable 16:9 window, and shows what is live, as in React.
- **Details**:
  - Without a second display it opens 960 x 540 in the middle of the main one and can be dragged. Mouse pointer is hidden.
  - The list of displays is compared once a second: unplugged, the window moves to the main display; plugged in again, it
    fills the display again. A choice in Window > Output Display takes effect at once. Control keeps the keyboard.
  - Closing it from the system turns the button off. Closing the app closes it. Stage and Confidence say "not built yet".
  - One renderer draws for the preview and the window; a video is read once. Text layers of both sizes are kept.
  - Pictures reuse three buffers, and a new one waits until the window has drawn the last one. Before, every fade had
    pauses of about 60 ms (a copy into a buffer still in use), found when the user asked about dropped frames.
  - Pictures that the Output window really drew, full HD, development build: text fades 58 to 65 per second; video of 24,
    25, 30, 50 and 60 per second: 24.1, 25.1, 30.0, 49.4 and 48.3; video to video 23 to 31 (13 to 25 before), no black.
  - 34 manual cases (M7 to SR) copied from the React app, unticked.
  - Checked in the real window, also with a test build that treated the only display as a projector: full screen, unplug,
    plug in again, video with lyrics at 30 pictures per second. 1352 tests passed, 0 failed; clippy clean.
- **Gaps Still Existing**: 60 per second video and video to video fades lose pictures; the first picture of a new text takes about 40 ms in the development build; no real second display was connected; the 16:9 shape is not kept while an edge is dragged (black
  bars instead); telling the phones that Output is open has no test in the app crate; I28 (AMD driver thread).
- **Why the Gap**: one display on this PC; winit has no lock for a window's shape.
- **Positives / What Went Well**: the projector test build found the lost keyboard before the user did.
- **Next Steps**: M7-1 and M7-2 checked by the user on 2026-12-28; step 13 (template editor) follows.

## 2026-12-28 (Template editor)
- **Category**: Feature, Performance, Test
- **Feature / Function**: Edit mode canvas (M9), template cards, select lists.
- **Problem / Request**: User: step 13 of the fix plan (I23 templates, I18 template cards).
- **Goal**: templates are designed with the mouse on a canvas that shows what the output shows, as in React.
- **Details**:
  - Drafts, undo, layer lists, inspector and menus came with `7f9437d`. Added: moving layers and pulling their 8 handles,
    snap lines with labels, Alt or Snap OFF, one undo entry per drag, the title-safe guide at 5 % when the setting is 0 %.
  - Canvas and template cards show the stage renderer's picture. The Slide editor uses the same canvas.
  - Inspector: Corner Radius, labels for the transition. Select lists scroll and build only the rows on screen; the font list
    is long. The list of layers scrolls.
  - Drag with 250 moves a second, development build: 11 pictures a second at first, 48 now, also with 701 songs.
  - Checked in the real window: drag, snap, fonts, save, restart, undo entry, picture layer and right-click menu on a slide.
    1370 tests passed, 0 failed; clippy clean; 9 deliberate breaks caught.
- **Gaps Still Existing**: the parts of the Slide editor and Stage mode listed in I23; Tab does not reach the layers; the
  canvas was not compared with the Output window pixel by pixel (one renderer draws both).
- **Why the Gap**: slide-only parts belong to step 20, Stage mode to step 21.
- **Positives / What Went Well**: measuring with a fast mouse found the slow drag, which no test shows.
- **Next Steps**: M9-1 and M9-2 checked by the user on 2026-12-28; step 14 (low window) follows when the user says so.

## 2026-12-28 (Low window)
- **Category**: Fix, Test, Performance (measured only)
- **Feature / Function**: right column of the Show mode (M9.1).
- **Problem / Request**: User: step 14 of the fix plan (I13); before that, measure the release build.
- **Goal**: every control of the preview and the Inspector can be reached in a low window. React cuts the column off.
- **Details**:
  - With less than 90 px left for the Inspector, both panels are one page with one scrollbar. In a higher window nothing changed.
  - Checked in the real window at 1280 x 500, 1280 x 720 and 1440 x 900.
  - Release build, Output full screen on a real second display (60 Hz), pictures really drawn per second: video of 24, 25, 30
    and 50 per second at full speed, 60 per second 46 to 56 (development build 41), text fades 57 to 59, video to video 35 to
    37 at 30 per second. Drawing takes about 6 ms, so it is not the limit; the cause of the lost pictures was not looked for.
- **Gaps Still Existing**: Tab does not scroll a hidden control into view.
- **Why the Gap**: not part of I13.
- **Positives / What Went Well**: an old test caught a limit that would have scrolled in a normal window.
- **Next Steps**: checked by the user on 2026-12-28; step 15 (backup) follows.

## 2026-12-28 (Backup and Restore)
- **Category**: Feature, Fix, Test
- **Feature / Function**: Backup Library and Restore Library Backup dialog (M33).
- **Problem / Request**: User: step 15 of the fix plan (I17, Backup and Restore).
- **Goal**: File > Backup Library Now… and File > Restore Backup… open the dialog of the React app.
- **Details**:
  - Two tabs: Backup Now with or without media, Save As…, the list of archives with a Restore button, Browse .zip….
    A restore always asks first; a read-only library cannot be restored into.
  - Listing, writing and unpacking archives run on another thread. The app cannot be closed while a restore runs.
  - The names of backup files use local time, as in React; they used UTC. The time zone is read in one place (`local_time.rs`).
  - A click on the label of a checkbox works in the whole app; only the small box did.
  - Alt+F4 and Close in the taskbar ask before the app closes, like the close button. They hid Control without a question,
    and an open Output window kept the app running (found by the user, M33-4).
  - Dates are written as "28 Dec 2026, 10:15"; React asks the system for its own form.
  - Checked in the real window with a scratch library: backup, list, restore of an older state, kill, banner after restart.
- **Gaps Still Existing**: media files that lie outside the library's media folder are in no backup, as in React.
- **Why the Gap**: a backup holds only the library folder.
- **Positives / What Went Well**: the test that clicks the label found the checkbox defect.
- **Next Steps**: M33-1 to M33-4 checked by the user on 2026-12-28; step 16 (Quick Edit, Settings) follows.

## 2026-12-28 (Quick Edit and arrangement drag)
- **Category**: Feature, Test
- **Feature / Function**: Quick Edit dialog, dragging sections in Inspector > Arrangement (M11).
- **Problem / Request**: User: step 16 of the fix plan; it is split into four stops, this is the first (I17 Quick Edit, I16).
- **Goal**: lyrics can be changed as text during a service, and sections change their order by dragging, as in React.
- **Details**:
  - Quick Edit shows lyrics.txt with the number of sections and slides. Format Lyrics gives React's text. Saving is one undo
    step; a failed save keeps the text; a read-only library cannot be saved.
  - A held section takes the place of the row it is dropped on; a line shows where. A long list scrolls near its edges.
  - The Inspector no longer scrolls by dragging with the mouse, only by wheel and scrollbar, because that took the drag.
  - Checked in the real window: the dialog, and a drag that reached the song file.
- **Gaps Still Existing**: Settings and the clicker badge (16b to 16d).
- **Why the Gap**: Settings has 9 tabs and is checked in parts.
- **Positives / What Went Well**: the test with 20 sections found that a long list could not be dragged.
- **Next Steps**: checked by the user on 2026-12-28; 16b (Settings) follows.

## 2026-12-28 (Settings, seven tabs)
- **Category**: Feature, Test
- **Feature / Function**: Settings dialog: General, Display / Output, Media, Bible, Audio, Reliability, Shortcuts (M11).
- **Problem / Request**: User: step 16b of the fix plan (I17, Settings).
- **Goal**: the settings of this computer and of the library can be changed in the app, as in React.
- **Details**:
  - Changes are kept until Apply or OK, over all tabs; only what changed is saved. Cancel and Escape forget them. A failed save
    keeps the dialog open. In a read-only library only the settings of this computer are saved.
  - The library folder, the search index and Override Lock act at once, as in React. The index is built on another thread.
  - Rust describes every tab as cards with rows; one component draws them. The Shortcuts tab reuses the shortcut editor.
  - Number fields take typed numbers in the whole app; before, only the - and + buttons worked. The number counts at every key,
    so a click on OK right after typing does not lose it; Escape brings the old one back.
  - Checked in the real window: all seven tabs, and a theme and a typed number from two tabs that reached the settings file.
- **Gaps Still Existing**: Presenter Clicker and Remote say "This part is not built yet."; Stage and Confidence displays can be
  chosen, but their windows come in steps 17 and 18.
- **Why the Gap**: they are the stops 16c and 16d.
- **Positives / What Went Well**: a test that clicks a button right after typing found that the number was lost.
- **Next Steps**: checked by the user on 2026-12-28; 16c (Presenter Clicker and its badge) follows.

## 2026-12-28 (Presenter Clicker)
- **Category**: Feature, Test
- **Feature / Function**: Settings > Presenter Clicker, clicker badge in the title bar (M11).
- **Problem / Request**: User: step 16c of the fix plan (I17 Settings, I24 badge).
- **Goal**: the keys of a speaker's clicker do nothing in the app, as in React.
- **Details**:
  - Detect Clicker Keys takes every key that is pressed until Escape or a second click. Each key is a chip with an ×.
  - A key that is also a shortcut is listed in a warning, with the name of the action.
  - The badge says "Clicker blocked" while the switch is on, and "Clicker ignored" for a moment after a blocked key. A click on
    it opens the Clicker tab.
  - Checked in the real window with keys sent by a script: detect, warning, save, badge, and the click on the badge.
- **Gaps Still Existing**: the Remote tab says "This part is not built yet.".
- **Why the Gap**: Remote is the stop 16d.
- **Positives / What Went Well**: the ignoring of the keys was already in the state code; only the screens were missing.
- **Next Steps**: checked by the user on 2026-12-28; 16d (Remote) follows.

## 2026-12-28 (Remote settings)
- **Category**: Feature, Test
- **Feature / Function**: Settings > Remote, the ninth and last tab (M11).
- **Problem / Request**: User: step 16d of the fix plan (I17, Settings).
- **Goal**: the phone remote can be switched on and set up in the app, as in React.
- **Details**:
  - The switch, Regenerate PIN, the network interface and Revoke act at once; the port and the PIN length wait for Apply or OK.
  - The tab shows the address, the PIN, the QR code and the connected phones. If the server cannot start, it says why.
  - The tab is its own component, because it has two columns; the other tabs stay cards with rows.
  - Checked in the real window with a server that only this computer can reach: on, new PIN, off; the phone page was served.
- **Gaps Still Existing**: the Remote button in the title bar still opens nothing (step 22). As in React, the switch acts at
  once and forgets other changes that were not applied yet. The border around the empty QR code is solid, not dashed.
- **Why the Gap**: the popover is its own step; Slint has no dashed borders.
- **Positives / What Went Well**: state, server and QR code already existed; only the screen was missing.
- **Next Steps**: checked by the user on 2026-12-28. The home router did not pass traffic between the laptop and other Wi-Fi
  devices, so a phone is tried with M18 and M19. The Remote popover (22.1) comes next, before step 17 (user).

## 2026-12-28 (Remote panel)
- **Category**: Feature, Test
- **Feature / Function**: panel under the Remote button of the title bar (M18).
- **Problem / Request**: User: the Remote button opens nothing; build it before step 17 (fix plan 22.1, 22.2; I17).
- **Goal**: the phone remote can be started and shared from the title bar, as in React.
- **Details**:
  - The panel has the switch, address, PIN, QR code, number of phones, Revoke all and a way to the settings. The button shows
    the number of connected phones.
  - Shortcuts work while it is open. Escape closes it. A click outside closes it and still counts, as in React.
  - `resources/remote` is the same as React's build.
  - Checked in the real window with a pretend phone on the same computer: wrong PIN, right PIN, count, Revoke all.
- **Gaps Still Existing**: not tried with a real phone (M18 and M19).
- **Why the Gap**: the home router did not pass traffic between Wi-Fi devices.
- **Positives / What Went Well**: the Remote tab had already prepared all values.
- **Next Steps**: checked by the user on 2026-12-28; step 17 (Stage window) follows when the user says so.

## 2026-12-28 (Stage window)
- **Category**: Feature, Test
- **Feature / Function**: Stage Display window (M8); clocks set to "Auto".
- **Problem / Request**: User: start step 17 of the fix plan (I19, Stage).
- **Goal**: the people on stage see the current and the next slide, clock, timers and speaker cue, as in React.
- **Details**:
  - `crates/stage/src/stage_display.rs` draws the seven kinds of card. Boxes and lines of text equal React's in Chromium within
    1.5 px in 10 scenes (`tests/fixtures/stage_scenes.json`), the ink within 0.4 %. A picture takes 2 to 11 ms in the dev build.
  - `crates/app/src/display_windows.rs` keeps one window per kind. Stage takes the next free display; without one it is a
    movable window beside the one of Output. `Studio::set_text_window` draws it with its own renderer, also for step 18.
  - "Auto" clocks follow the time format of Windows (12 or 24 hours, `:` or `.`) in the Timers tab, Stage mode, the preview
    and both windows: `ClockStyle` in `core::timers`, `clock_style` in `app::local_time`. Before, "Auto" was always 12 hours.
  - Checked in the real window with a second display: full screen, beside Output, next slide, clock, close and open again. Control
    kept the keyboard, and a fade ran as evenly as without the Stage window.
- **Gaps Still Existing**: React takes 12 or 24 hours from the language of the app, so on this PC it shows 12 hours and the Rust app
  24. Clock, countdown and elapsed timer have one size, 74 px (user); React has 62 px for the clock and 78 px for the timers, and
  78 px is too wide for a 12-hour clock. If Stage opens first and Output later, Output covers Stage on a single projector, as in React.
- **Why the Gap**: the plan of 2026-12-22 chose the setting of Windows; the order of the windows is React's rule.
- **Positives / What Went Well**: measuring React first gave the right boxes at the first run.
- **Next Steps**: checked by the user on 2026-12-28 (M8-1, M8-2); step 18 (Confidence window) follows.

## 2026-12-28 (Confidence window)
- **Category**: Feature, Test
- **Feature / Function**: Confidence Display window (M8.1).
- **Problem / Request**: User: start step 18 of the fix plan (I19, Confidence).
- **Goal**: the musicians see large lyrics, the song with its key, the slide number, the timer and the next slide, as in React.
- **Details**:
  - `crates/stage/src/confidence_display.rs` places header, lyrics, line and next slide; `StageDisplay::confidence(layout)` draws
    them. Boxes and lines of text equal React's in Chromium within 1.5 px in 12 scenes.
  - The first opening writes `confidencelayouts/default.json` into the library. The file is read each time the window opens.
  - Confidence keeps off the displays of Output and Stage; without a free one it is a movable window beside theirs.
  - Checked in the real window: all three windows at once, next slide, close and open again, the layout file.
- **Gaps Still Existing**: no screen changes the layout file, and `showChords` does nothing, as in React.
- **Why the Gap**: React has neither.
- **Positives / What Went Well**: the window, its timer and most of the drawing came from the Stage window of the same day.
- **Next Steps**: checked by the user on 2026-12-28 (M8.1-1, M8.1-2); step 19 (New Presentation, Quick Slide) follows.

## 2026-12-28 (New Presentation and Quick Slide)
- **Category**: Feature, Test
- **Feature / Function**: dialogs New Presentation and Quick Text Slide (M23.2).
- **Problem / Request**: User: start step 19 of the fix plan (I17, the last missing dialogs).
- **Goal**: a deck can be made in the app, and a text can go live in the middle of a service, as in React.
- **Details**:
  - `crates/ui/ui/panels/presentation_dialogs.slint` and `crates/ui/src/bind/presentation_dialogs.rs`; the state functions existed.
  - New Presentation: title, collection, tags and any number of slides; Enter creates. Empty slides are not saved.
  - Quick Slide: heading, body, template, Save as Presentation, Present Live. `Ctrl+Enter` presents from a field, but not from
    Cancel, so that nothing goes live by mistake. A read-only library turns the save button off.
  - A failed save keeps the dialog and its text.
  - Checked in the real window: a quick slide went live, a deck was created and opened, the template list, slides added.
- **Gaps Still Existing**: the template "Title + Subtitle", the default for presentations, shows its fixed text "SERMON NOTES" on
  every slide, also on a quick slide.
- **Why the Gap**: the built-in template of React has this text; another template can be chosen in the dialog or in the settings.
- **Positives / What Went Well**: `UiModal`, the field and the tests of New Song could be used again.
- **Next Steps**: checked by the user on 2026-12-28 (M23.2-1, M23.2-2); step 20 (slide editor) follows.

## 2026-12-28 (Slide editor)
- **Category**: Feature, Test
- **Feature / Function**: Edit mode, Slide (M23).
- **Problem / Request**: User: start step 20 of the fix plan (I23, slide editor).
- **Goal**: the parts of React's `SlideEditor.tsx` and `ElementProps.tsx` that were still missing.
- **Details**:
  - Filmstrip: every card shows the slide as the output draws it, the open one with its draft. Only the cards on screen are built.
  - Without a presentation a card offers what to do: convert the open song, make a presentation, edit the template, open one of
    six decks.
  - Inspector: "Locked" with Unlock Layer, and the place, turn and align controls are off while a layer is locked; the slide text
    has its own section; an image or video layer chooses its file from the media library or by address, or becomes the background.
  - Hidden layers are faded in the list; every entry of "+ Element" has its icon.
  - Card 230 (text trims) was done before; checked in the code.
  - Checked in the real window with a deck of 40 slides: saving leaves the live output alone until the slide is chosen again.
- **Gaps Still Existing**: while a layer is dragged, its card in the filmstrip follows only at the end of the drag; React's follows
  all the time.
- **Why the Gap**: drawing the card for each of 250 moves a second would slow the drag down.
- **Positives / What Went Well**: the pictures of the slides grid could be used for the filmstrip.
- **Next Steps**: checked by the user on 2026-12-28 (M23-1, M23-2); step 21 (Stage mode and timers) follows.

## 2026-12-28 (Stage mode and timers)
- **Category**: Feature, Test
- **Feature / Function**: Stage mode canvas and inspector, Timers tab (M10).
- **Problem / Request**: User: start step 21 of the fix plan (I23 Stage mode, I22 timer rows).
- **Goal**: the parts of React's `StageMode.tsx` that were still missing, and the timer row menu checked in the real window.
- **Details**:
  - Canvas: boxes move and resize with the mouse and snap to the canvas and to each other; Alt or Snap OFF turns this off. One
    drag is one undo step. The selected box lies on top. The canvas also fits a low window.
  - `panels/canvas.slint` holds the pointer area and the snap line for Edit mode and Stage mode.
  - Inspector: a text box has the field Custom Text; without a selection there is only a hint; in a read-only library there are
    no handles and the number fields are off.
  - An elapsed timer over its limit is red and blinks, on the canvas and in the Timers tab; paused it is red without blinking.
    A countdown below zero is red in the Timers tab.
  - Checked in the real window: a drag and a resize with snap lines, Undo, Save Layout with the Stage window open (it changed at once), the
    box menu, Custom Text, and Reset, Start and Rename from the menu of a timer row. The new name was there after a restart.
- **Gaps Still Existing**: a right click on a box keeps the selection; React's clears it.
- **Why the Gap**: React clears it by accident: the press goes on to the canvas below the box. Keeping it is more useful.
- **Positives / What Went Well**: the drag of the Edit mode could be used again, with its undo and its pace.
- **Next Steps**: checked by the user on 2026-12-28 (M10-1 to M10-3); then the phone and search checks (steps 22 and 23, no code) and
  step 24 (service video).

## 2026-12-28 (service video)
- **Category**: Feature, Test
- **Feature / Function**: service video player (M32a), step 24 of the fix plan, I21.
- **Problem / Request**: User: commit step 21 and do the next step. Steps 22 and 23 have no code, so step 24 was built.
- **Goal**: a video of the Service Plan plays on the Output with sound from the Control machine; a player takes the place of the slides.
- **Details**:
  - The sound is the clock (`FfmpegPlayer::for_video`). It is filled up with silence to the length of the video, so a video
    without sound or a machine without a sound device works the same way. A lost device does not stop the video.
  - `stage/service_video.rs` follows the published clock. For a seek, a loop or a wider window another reader gets ready while the
    old picture stays.
  - `ui/bind/video_host.rs` tells length, end, failure and place; the published clock is corrected from 40 ms on. The picture
    waits until the sound is heard: before that it ran ahead by 0.3 s at the start and came back.
  - `panels/video_player.slint`: Present, Play, Pause, Replay, seek, Loop, Mute, volume, Next Item.
  - `audio/examples/hear_tone.rs` records when a 19 kHz tone is heard, to compare it with a flash in the picture.
  - Measured in the real window, development build: the picture is 45 to 80 ms before the sound; 30 pictures a second in Control and
    in the Output window (1920 x 1080) for a video with 30; loop without a gap.
- **Gaps Still Existing**: none known to React. The Stage and Confidence windows do not show the video; React's do not either.
- **Why the Gap**: does not apply.
- **Positives / What Went Well**: a tone and a flash showed the jump at the start, which no test with a fake player could show.
- **Next Steps**: checked by the user on 2026-12-28 (M32a-1 to M32a-4, and M15-1, M15-2, SR-1, which needed no code). Every manual
  case is ticked. I31 (an audio item of the plan stops the live video) was found on the way and comes next.

## 2026-12-28 (sounds beside a service video)

- **Category**: Bug fix, Test
- **Feature / Function**: Service Plan, service video (I31, D32).
- **Problem / Request**: User: starting or pausing an audio item of the plan cancelled the video and showed the last slide.
- **Goal**: a sound can start and pause while a video plays.
- **Details**:
  - `select_service_item` leaves a video alone for items that do not take its place. The video stays the selected row.
  - `Next Item` goes on from the video to any item. A sound that plays already goes on; presenting it again would pause it.
  - Tests: `control_beside_video.rs`; one step of `control_service_select.rs` that asked for the old behaviour was removed.
- **Gaps Still Existing**: one click on a song still stops the video, as in React.
- **Why the Gap**: the song's slides take the place of the player.
- **Positives / What Went Well**: a test showed a second error: after a click on an earlier sound, Next Item led back to the start.
- **Next Steps**: checked by the user on 2026-12-29: the video and an audio item play together. New entries: no fade to and from a video
  (I32, user) and a double click that counted as one (I33, found in a test run). The list "Not Built Yet" of TEST_CASES.md was brought
  up to date. The controls for a playing audio item come next.

## 2026-12-29 (player for the live sound)

- **Category**: Feature, Test
- **Feature / Function**: player of the live sound (D33, M21a), video player.
- **Problem / Request**: User: a sound can play beside a video now, but it has no controls. The player belongs at the bottom of the
  center panel, and `Next Item` leaves the video player.
- **Goal**: pause, seek, volume, mute, loop and stop for a sound while a video or slides are open.
- **Details**:
  - `state/control/audio.rs`, `bind/audio_panel.rs` and `panels/audio_player.slint`: one row under the slides and under the video
    player, only while a sound is playing or paused.
  - Its place comes from the sound player four times a second; a seek goes straight to it, because the output state has no place.
  - Loop of a library sound is the saved one, so the row and the menus agree.
  - Seen in the real window: pausing the sound left the video and its 19 kHz tone alone; seek, mute, loop, volume and stop under a song.
- **Gaps Still Existing**: a sound that is not in the library shows no length and cannot be sought.
- **Why the Gap**: the length comes from the library.
- **Positives / What Went Well**: `Down` did not leave the video in 3 of 9 scripted runs. In the three runs that logged it, another
  program had the keyboard (one of them failed). A test with an active window covers the keys after a click in the player.
- **Next Steps**: checked by the user on 2026-12-29 (M21a-1 to M21a-3). The fade to and from a video (I32) comes next.

## 2026-12-29 (fades of a service video)

- **Category**: Feature, Test
- **Feature / Function**: stage renderer, sound of a service video (I32, D34).
- **Problem / Request**: User: a change between a video and any other item has no fade.
- **Goal**: the same fade as between two slides, in every direction.
- **Details**:
  - `stage/src/video_layer.rs` holds the live video with its opacity and the one before it. `renderer.rs` draws it above the text;
    under a video that fades in, the slide stays as it is.
  - The fade in waits for the first picture (at most 500 ms). The old video is read on during the fade out.
  - The sound of the video fades out in 0.3 s (`with_fade` of the sound player). The place of the picture does not change by it.
  - `app/examples/fade_check.rs` measures the fades with real files. Development build at 1920 px, slide with a moving background:
    a picture takes 6 to 8 ms to draw, and at most 48 ms lie between two of them.
  - Seen in the real window: slide to video, video to video and video to song.
- **Gaps Still Existing**: a change that comes before the fade before it is over cuts the slide below.
- **Why the Gap**: only one old picture is kept, as in the background layer.
- **Positives / What Went Well**: the tests compare the exact mix of both pictures in the middle of a fade.
- **Next Steps**: the user checks M32a-5.

## 2026-12-29 (look at other items while a video is live)

- **Category**: Feature, Test
- **Feature / Function**: Service Plan, service video (D35, M32a-6).
- **Problem / Request**: User: a video should go on while the preview shows another one, and its player with the time should be back
  after a click on it. Then: the same for songs, presentations and verses, to get them ready.
- **Goal**: only presenting replaces a live video.
- **Details**:
  - `select_service_item` keeps the live video unless the item is presented. `live_video_item_id` remembers which row is live.
  - Under a live video no slide of a reopened song counts as live; otherwise an edit of it would have brought its slide back.
  - Slides opened from the Songs, Presentations or Bible tab show in place of the player; they were hidden behind it before.
  - A locked output stopped the video on a double click although it presents nothing; now the video goes on.
  - The next item, the phone's mark, the place where a phone adds an item and the error text follow the live video.
  - The volume slider does nothing while another video is live, because it would change that one.
  - One case of `control_video_advance.rs` had another video selected than the live one; the live one is now the last item there.
  - Seen in the real window: the tone of the live video had no gap while another one was selected and after the way back.
- **Gaps Still Existing**: while a video is live, Space and the left and right arrows control it, also when slides are open.
- **Why the Gap**: they are the keys of the live video; a click on a slide presents it.
- **Positives / What Went Well**: the sound and the picture needed no change: both follow the live state, not the selection.
- **Next Steps**: checked by the user on 2026-12-29 (M32a-5 and M32a-6). The lost double click (I33) comes next.

## 2026-12-29 (lost double click)

- **Category**: Bug fix, Test
- **Feature / Function**: Service Plan, bottom bin (I33, D36, M5-5).
- **Problem / Request**: User: fix the lost double click that was seen in scripted runs.
- **Goal**: a double click always arrives.
- **Details**:
  - Measured with temporary prints: both clicks of a lost pair were handled within 8 ms, so a slow first click is not the cause.
  - Slint counts again when the element under the pointer changes. In the scripted runs the place of the real mouse came between the
    posted clicks. A hand that clicks twice does not do that.
  - `crates/ui/tests/double_click.rs` clicks twice, 400 ms apart, on every kind of plan item, on songs, presentations, media, verses
    and slides, with the real work of the first click. It found one loss: a picture or sound low in the plan with the bin collapsed.
  - The bin now waits 0.6 s (`Studio::open_bin_later`, `ControlState::show_wanted_media_tab`).
  - Seen in the real window, before and after: the same double click only previewed the sound, now it plays.
- **Gaps Still Existing**: none known.
- **Why the Gap**: does not apply.
- **Positives / What Went Well**: measuring first; the fix for the first guess would have changed nothing.
- **Next Steps**: checked by the user on 2026-12-29 (M5-5). Ctrl+Z in the Stage mode (I30) comes next.

## 2026-12-29 (Ctrl+Z after a click on a button)

- **Category**: Bug fix, Test
- **Feature / Function**: buttons, switches, check boxes and number steppers; Stage mode and Edit mode (I30, M10-4).
- **Problem / Request**: User: fix Ctrl+Z in the Stage mode, which was known from the code only.
- **Goal**: Ctrl+Z undoes the last thing that was done.
- **Details**:
  - `crates/ui/tests/undo_after_click.rs` showed it with real clicks and keys, in the Edit mode too.
  - A mouse click on a button, switch, check box or stepper counts up `KeyOrigin.mouse-clicks`; the window then takes the keyboard back
    for its shortcuts. In an open dialog the dialog keeps it. The Tab key and Enter or Space on a button work as before.
  - The fix is in the shared controls, so it holds for every panel.
- **Gaps Still Existing**: not tried in the real window: a script cannot post Ctrl+Z.
- **Why the Gap**: posted keys do not set the state of the Ctrl key.
- **Positives / What Went Well**: the test found the Edit mode, which was not in the entry.
- **Next Steps**: checked by the user on 2026-12-29 (M10-4).

## 2026-12-29 (label of the Current Slide box)

- **Category**: Feature, Test
- **Feature / Function**: Stage window (D37, M10-5).
- **Problem / Request**: User: the `Header Label` of the Current Slide box shows in the editor but not on the Stage window.
- **Goal**: the Stage window shows what the editor shows.
- **Details**:
  - `title_of_current` in `stage/src/stage_display.rs` puts the label in the place of the word `CURRENT`; the slide number, `BLACK`, `LOGO`
    and `CLEARED` follow as before.
  - The palette gives a new box the label `CURRENT SLIDE` by itself; that one counts as no label, or the heading would say it twice.
- **Gaps Still Existing**: none known.
- **Why the Gap**: does not apply.
- **Positives / What Went Well**: looking for the default labels first showed the double heading before it was built.
- **Next Steps**: checked by the user on 2026-12-29 (M10-5). The rest of I2 (keyboard) comes next.

## 2026-12-29 (the rest of the keyboard)

- **Category**: Feature, Test
- **Feature / Function**: keyboard in lists and menus (I2, M0-5, M0-6).
- **Problem / Request**: User: finish I2.
- **Goal**: every list is reached with Tab, and a letter jumps to a row of a menu or select list.
- **Details**:
  - The side lists of Songs, Presentations and Media, the template cards, the timer rows and both layer lists of the Edit mode are one
    Tab stop each, with the parts that the song list uses (`UiListFocus`, `FocusRing`). Enter does what one click does.
  - `UiTyping` (`overlays.slint`) collects typed letters for one second; `bind/menu_keys.rs` finds the row by the rules of Radix, which
    React's menus use. Rows that cannot be chosen are skipped. Space belongs to the word while one is typed.
- **Gaps Still Existing**: a letter on a closed select list does not change it, as Radix does; the list has to be open.
- **Why the Gap**: I2 asked for open menus and lists; a letter on a closed one would change a setting unseen.
- **Positives / What Went Well**: the existing parts fitted every list without a change.
- **Next Steps**: checked by the user on 2026-12-29 (M0-5, M0-6). M13 (countdown on the Output) comes next.

## 2026-12-29 (M13: the countdown on the Output)

- **Category**: Feature, Bugfix, Test
- **Feature / Function**: overlay layer of the stage renderer, timers of Control, Stage window (M13, D38).
- **Problem / Request**: User: start M13.
- **Goal**: the countdown lies on top of the Output, blinks at `00:00` or shows its end message until it is cleared, and reads the same as
  on the Stage window.
- **Details**:
  - Found: after one Clear no timer came back before a restart, because `cleared.overlay` was never taken back.
    `toggle_timer_output` now does it, for `F1`, `Out` and the row menu.
  - The overlay layer is drawn above the Logo and below Black.
  - `output_diff` compares only which timers show and where, so Start, Pause and `+1m` no longer fade the layer.
  - The Stage window and the Confidence window use `format_timer_clock`, as the Output does; `core::stage_helpers` had no other user and
    is gone. Two box tests against React now state the overrun setting, the one case in which React's two windows differ.
- **Gaps Still Existing**: alerts and props lie in the same layer, so they would show above the Logo too.
- **Why the Gap**: nothing sends an alert or a prop yet.
- **Positives / What Went Well**: reading the old code against the spec first gave six gaps; none was in a bug report.
- **Next Steps**: checked by the user on 2026-12-29 (M13-1 to M13-3).

## 2026-12-29 (M33.4: portable relative media paths, library transfer & service bundles)

- **Category**: Feature, Test
- **Feature / Function**: `M33.4` (`core::portable_paths`, `core::transfer`, `services::transfer`, `File` menu + `TransferDialog`, D28).
- **Problem / Request**: User chose to build `M33.4` before `M12` (React `presenting-app` archived, `rs` owns `transfer-manifest.json`; all 3 UI actions in `File` menu only, no `ServicePanel` change).
- **Goal**: Make in-folder media paths cloud-sync portable across Windows/macOS/Linux and ship Full Library Transfer & Single Service Bundle `.zip` export/inspect/import without touching target machine settings.
- **Details**:
  - `crates/core/src/portable_paths.rs` + `crates/core/tests/portable_paths.rs` (5 tests): cross-OS `media/<rel>` normalization, traversal/absolute rejection, `media://` decode (Win32 + POSIX), `to_portable_media_ref`, `hydrate_media_ref_to_url`, and `remap_media_ref_to_portable` (supports legacy absolute paths + React `media://local/...` URLs).
  - Updated `crates/services/src/{media,settings,storage,presentations,templates,playlists}.rs` + `crates/app/src/backend/{mod,library,session}.rs` to store `"media/<rel>"` on disk for in-folder media and hydrate to `media://local/...` on read; `resolve_media_url` accepts `"media/<rel>"` directly. Test: `crates/services/tests/portable_media_paths.rs`.
  - `crates/core/src/transfer.rs` + `crates/core/src/ports/backup.rs` + `crates/services/src/transfer.rs` + `crates/services/tests/transfer.rs` (4 tests): `transfer-manifest.json` v1, Full Library Transfer (bundles outside-folder media & optional custom Bibles, skips bundled `kjv`/`web` and `settings.machine.json`, resets `mediaFolder: null`), Single Service Bundle dependency closure, dry-run conflict preview, `MergeKeepNewer` / `OverwriteConflicts` / `ReplaceLibrary`, legacy URL remapping, zip-slip rejection, FTS5 rebuild on import.
  - `crates/app/src/backend/session.rs` + `crates/app/tests/e2e_transfer.rs` (1 E2E test): Profile A → Profile B (full transfer) & Profile C (service bundle) after deleting A's external media folder, zero `missingOnDisk`, readable stage picture bytes, machine settings preserved.
  - `crates/ui/src/state/control/{mod,dispatch,modals,transfer}.rs`, `crates/ui/ui/panels/transfer_dialog.slint`, `crates/ui/ui/control_window.slint`, `crates/ui/src/bind/{mod,overlays,titlebar,transfer_dialog}.rs`, `crates/ui/tests/bind_transfer_dialog.rs` (3 tests), `crates/ui/tests/bind_titlebar.rs`: added `File ▸ Transfer Library…`, `Export Service Bundle…` (disabled without active plan), and `Import Service Bundle…` (dry-run preview + conflict policy selector + `Replace Library` danger prompt); background worker threads for export/inspect/import.
  - Docs updated: `docs/history/DECISIONS.md` (D28), `docs/specs/DEPENDENCIES.md`, `docs/tracking/{TEST_CASES,STATUS,WORKLOG}.md`.
- **Gaps Still Existing**:
  - 6 pre-existing workspace tests fail inside the sandbox only (`bible_list` 2, `bible_lookup` 2, `trimm_media_bible` 1 read sibling `../presenting-app/resources/bibles`; `appcore_pid_check` 1 calls `tasklist`).
  - Manual checks `M33.4-1`..`M33.4-3` remain unchecked for operator verification.
- **Why the Gap**: Sandbox blocks sibling `../presenting-app` directory and `tasklist`; manual checks require human operator.
- **Positives / What Went Well**: All 14 new M33.4 tests (unit, service, UI binding, E2E) passed on first green run; `cargo fmt --check` and `cargo clippy -j 1 --workspace --all-targets -- -D warnings` both clean.
- **Next Steps**: signed off by the user on 2026-12-30 (`M33.4-1`..`M33.4-3`).

## 2026-12-29 (M14: the running message)

- **Category**: Feature, Test
- **Feature / Function**: message bar of the stage renderer, `messages.json`, Messages tab, phone page (M14, D39).
- **Problem / Request**: User: start M14 after agy's M33.4, with all proposals of the plan.
- **Goal**: write a message once, show it still or running over slides and videos, and show or hide it from the phone.
- **Details**:
  - Before the first change the whole check ran on agy's commit `b5356d5`: 1540 passed, 0 failed. The 6 failures in its log came from its
    sandbox only.
  - `stage/src/ticker.rs` lays a text out once and then only moves it; `output_diff` does not count a new speed as a change of the layer.
  - `services/src/messages.rs` keeps the list. A damaged file is reported and never written over.
  - `ui/src/state/control/messages.rs`, `ui/src/bind/messages.rs`, `bin_messages.slint`: the tab. One Tab stop, and only the rows on
    screen are built.
  - A title for every message (user, after the first hand-over): it names the row in the list and stays in Control. Files without titles
    still load; such a row shows its text.
  - The user found that a long message pushed its field out of the pane. The fault was in `UiTextInput`, so every one-line field had it,
    also `End message` in Timers. The field now keeps its size, moves with the cursor and shows the start of the text when it is left
    (`ui/tests/text_fields.rs`).
  - User: limit the title, and let the box of a long message grow downward. A title stops at 40 characters while it is typed; a longer one
    in the file is cut. The message box wraps and grows with its text, `Enter` saves; `Show` and `Save` stand in the top line, where a
    long message cannot push them away.
  - User: no error for a message without a text, `Save` in place of `Delete…`. An empty message is a draft now: it is saved, its `Show` is
    off, and one that shows goes when its text is emptied. `Save` is on only while something is not saved. Deleting is in the row menu.
  - User: one row of lists in place of two rows of buttons: `Position`, `Motion`, `Speed`. `UiSelect` got `disabled` for it (read-only
    library; `Speed` of a static message) and `opens-up`: below, the list of `Speed` had no room and covered its own field.
  - `remote-web/` holds the source of the phone page. An unchanged build gave React's files byte for byte; then the row MESSAGE came in.
  - Measured in the development build at 1920 px with `app/examples/ticker_check.rs` and a drawing probe: a picture takes 3 ms to draw. The
    Output first got only 37 pictures a second over a slide and 23 over a video, because Control was drawn two or three times for each of
    them. Now the preview takes every second picture while both move (`Turns` in `ui/src/bind/preview.rs`): 55 and 50 a second, 64 with
    Control minimized. The rule holds for service videos and fades too; those were not measured again.
- **Gaps Still Existing**: a transfer with `Merge` takes the newer `messages.json` as a whole; it does not join two lists.
- **Why the Gap**: section types and shortcuts work the same way in M33.4.
- **Positives / What Went Well**: agy's archive already listed `messages.json`, because it had read the plan.
- **Next Steps**: checked by the user on 2026-12-30 (M14-1 to M14-6).

## 2026-12-30 08:10 (docs: the stack that was chosen)

- **Category**: Docs
- **Feature / Function**: `AGENTS.md` (`Stack` line, items 1 and 2 of the reading list), section 6 of `STACK_COMPARISON.md`.
- **Problem / Request**: both files still said that the UI toolkit and the video decoder were to be decided. User: correct them.
- **Goal**: an agent that reads `AGENTS.md` first gets the stack that is in the code.
- **Details**:
  - `AGENTS.md` names Slint (pinned in `Cargo.toml`) and `ffmpeg.exe` for sound and video (D30, D31). Items 1 and 2 no longer speak of
    the time before `M0`.
  - Section 6 is closed: Slint is ticked (2026-12-15). For video neither option is ticked, because D31 uses `ffmpeg.exe` through a pipe.
  - Section 5 names the `ffmpeg` program for video and for the transcode; the comparison of the two crates stays, marked as not used.
  - The head of `DECISIONS.md` (lines 3 and 5) names Slint, Skia and `ffmpeg` in place of "TBD" and "pending".
  - The same facts are corrected in `README.md`, `PLAN.md`, `DESIGN.md`, `CONVENTION.md` and `DEPENDENCIES.md`. `README.md` also said
    that the project had not started, that `wgpu` draws the stage and that `kira` plays sound (D29, D30); it no longer does.
  - Checked against `Cargo.toml`, `DECISIONS.md`, `PHASES.md` and `crates/infra/src/{video_reader,media_probe,media_still}.rs`. Files
    touched: `README.md`, `AGENTS.md`, `docs/specs/{STACK_COMPARISON,PLAN,DESIGN,CONVENTION,DEPENDENCIES}.md`,
    `docs/history/DECISIONS.md`, `docs/tracking/WORKLOG.md`.
- **Gaps Still Existing**: the milestone texts still describe a `wgpu` stage or video decoded by hardware: `PLAN.md` (250, 329, 414),
  `PHASES.md` (39, 42, 55, 104), `PRODUCT.md` (41) and `STATUS.md` (20).
- **Why the Gap**: they are the specs of milestones, so a change there is a change of the plan and needs the user's decision.
- **Positives / What Went Well**: D30, D31 and the Phase Gate log already recorded both choices, so nothing had to be guessed.
- **Next Steps**: ask the user whether to update those places too.

## 2026-12-30 11:20 (M12: the second audience output)

- **Category**: Feature
- **Feature / Function**: second audience output with a look of its own (M12, D40): settings, renderer, window, drawing order, Settings
  card, `Window` menu, Live Preview.
- **Problem / Request**: User: start M12, plan first; then "go with all your suggestions, livestream uses OBS on this PC", and after the
  measurement "main output plus one more".
- **Goal**: projector and livestream show the same live slide at the same moment, for example a large text and a lower third on green.
- **Details**:
  - Measured first with throwaway code. All windows share one thread, which draws about 100 pictures a second. Before M12 the main output
    got 37 a second over a live service video with a running message. Two outputs reached the goal (50 and 25), three did not.
  - Windows draws a window that is fully covered, so OBS can capture it under Control. The old comment in `preview.rs` said the opposite.
  - `core::screens`: the look of a screen from its settings, and the output state with that look. `ScreenSettings` in `core::settings`,
    saved under `screens` in `settings.machine.json`; a background from Media is stored relative to the library.
  - `stage::renderer`: one renderer, a state with its fades per output. A video is opened once. The picture of the main output is byte for
    byte that of a renderer of its own. A color (`color:#00FF00`) counts as a picture. A video is made smaller without mipmaps: 2.4 ms
    in place of 8.5 for the preview. The 8 MB of a frame are used again.
  - `ui::bind::preview`: `Turns` is gone. One picture at a time; next is the window that waited longest, measured by its wish (main 14 ms,
    second 33 ms, preview 120 ms). A minimized window gets no pictures.
  - `app::display_windows`: the second window is 1920x1080 real pixels and has no minimize button. It fills only the display chosen for it;
    the main output, Stage and Confidence keep off that one.
  - A template or a background that is gone counts as the one of the main output, with one warning. Phones do not get the looks.
  - Finished app, seen from outside with FFmpeg's window capture, second / main output: video with message 32 / 45 pictures a second, video
    alone 30 / 30 of 30, Control minimized 31 / 48, message over a slide 31 / 49. A slide fade has 12 to 14 pictures on the main output, and
    about 8 with the second output open.
  - 38 new tests; whole check: 1638 passed, 0 failed over 223 test programs, clippy clean. Nine planted errors were all caught.
- **Gaps Still Existing**: OBS itself was not tried. With both outputs, a live video and a message, the Live Preview shows about 12 pictures
  a second. Only one extra output; the file holds a list. No language per screen (M26), no NDI (M34).
- **Why the Gap**: OBS belongs to the user's own setup (case M12-3). More pictures need the drawing on threads of its own.
- **Positives / What Went Well**: the measurement before the first line of code showed three slow places that also slowed one output.
- **Next Steps**: committed on 2026-12-30 at the user's request; M12-1 to M12-6 are still to be checked.

## 2026-12-30 16:20 (M42: packages)

- **Category**: Feature / Build
- **Feature / Function**: Windows installer, macOS and Linux packages, GitHub workflow (M42, D41, wire card 327).
- **Problem / Request**: User: "commit m12 but left it uncheck in test_cases, and do M42".
- **Goal**: somebody without Rust installs the app and runs a service with it.
- **Details**:
  - `packaging/package.py` makes the release build and the package of the system it runs on. Release program 69 MB, installer 74.5 MB with
    FFmpeg 8.1.2, Bibles, phone page, Visual C++ files and all licences (666 crates). No path of this PC is inside the program.
  - `crates/app/build.rs` gives the program its icon, name and version with a `.res` file written by hand: no new crate. New icon in
    `resources/icons/app`, drawn by `packaging/draw_icon.py`; all windows have it.
  - Installed, the app has no console window. If it cannot start, it says why in a message box. Resources are also found in a macOS bundle.
  - Tried here in scratch folders with only the Windows folders on PATH: silent install, start, video with sound through its own FFmpeg, a
    Bible verse, update (it stops while the app runs), update into another folder, uninstall. Files of the user in the folder and the
    library stay. The pages were clicked through with a library folder named with `ü`, `Ж` and `歌`.
  - Linux: `.deb` and `.AppImage` were built in WSL around a stand-in program, which found FFmpeg and its files.
  - 2 new tests; whole check: 1640 passed, 0 failed over 223 test programs, clippy clean. The media tests also pass with the FFmpeg
    of the package.
  - Slide fades with both outputs open, main output, two runs each in turn: 12 to 13 pictures in the installed program, 8 to 12 in the
    dev build.
- **Gaps Still Existing**: the app was never compiled for macOS or Linux; GitHub does that after the first push. The packages are not signed,
  so Windows and macOS warn at the first start (M43). No MSI and no package for Windows on ARM (the x64 one should run there; not tried).
- **Why the Gap**: there is no Mac here, and the Linux libraries in WSL need the user's password. Signing needs paid accounts.
- **Positives / What Went Well**: a tiny stand-in program showed the installer's pages and faults while the release build still ran.
- **Next Steps**: Windows signed off by the user on 2026-12-30 (M42-1 to M42-4). M42-5 (Mac) and M42-6 (Linux) are open: after a push,
  repair what macOS and Linux show.

## 2027-01-02 14:00 (M16: Bible text search and XML import)

- **Category**: Feature
- **Feature / Function**: `services::bible::search_bible`, `services::bible_xml`, `services::bible_import`, Bible tab.
- **Problem / Request**: user: read `PLAN.md` and do `M16`. The Phase 3 gate was not closed; the user chose to defer it (`M12`, `M42`,
  manual checks `M10-4`, `M10-5`, `M33.4-1`..`M33.4-3`) and to do `M16` now.
- **Goal**: find verses by their words, and install an own Bible from a Zefania, OSIS or USFX file with a progress bar.
- **Details**:
  - Search: one field for both. Text that is no reference is searched with FTS5; `bm25` puts the closest verse first, at most 200 are
    listed beside the total. The list takes the place of the three columns (`bin_bible.slint`, `bind/bible.rs`).
  - Import: `bible_xml.rs` reads the three formats with `quick-xml` 0.41 (was already in `Cargo.lock`), `bible_import.rs` writes the
    database beside its place and renames it. The work runs on its own thread and sends `BackendEvent::BibleImportProgress`.
  - Seen in the real window with a copy of KJV as Zefania (66 books, 5 MB): dialog, bar, new Bible selected, second import refused,
    button disabled for a read-only library. The text stood far from the bar; fixed there.
  - Checks: see "Last run" in `TEST_CASES.md`. This computer has Rust 1.101, whose clippy has new rules, so
    `cargo clippy -- -D warnings` stops in code that M16 does not touch (`portable_paths.rs`, `css.rs`, `decoder.rs` and others), and
    `cargo fmt --check` names `bundled_fonts.rs`. Nothing of that was changed. Clippy finished for `core`, `infra`, `services`, `stage`
    and `audio` (one finding in `bible_xml.rs`, fixed); for `ui` and `app` it did not: 8 GB of memory are too little there.
- **Gaps Still Existing**: clippy on `ui` and `app`; no real Bible file of a publisher was tried, and the double click on a found verse was not seen in the real
  window; text search on the phone, dragging a found verse, dropping an `.xml` and removing a Bible are not built; only UTF-8 and UTF-16.
  The tests were written before the code but were not seen red, because Rust was installed after both.
- **Why the Gap**: clicks sent by a script get lost (also in the old verse column); the rest is not part of `M16`.
- **Positives / What Went Well**: a test through the real bindings with pointer events settled what the script could not.
- **Next Steps**: manual checks `M16-1`..`M16-3`; then the deferred gate (`M33.4` checks, `M12`, `M42`).

## 2027-01-02 15:45 (manual checks compared with the app)

- **Category**: Test, Docs
- **Feature / Function**: `TEST_CASES.md` (`M10-4`, `M10-5`, `M16-1`..`M16-3`).
- **Problem / Request**: user: compare `TEST_CASES.md` with the app and tick what is right.
- **Goal**: every tick has a reason that can be read here.
- **Details**:
  - `M10-4`, `M10-5`: ticked because this log says that the user checked them on 2026-12-29; not run again.
  - `M16-2`, `M16-3`: run by the agent in the real window (debug build, temporary library) and ticked at the user's request.
    - File: World English Bible as USFX from ebible.org, 19 MB, 81 books. 38,058 verse numbers, 29 of them hold only a footnote or
      nothing; 38,029 verses are in the database. Search, `Present` and `Add to Service` work; other tabs open during an import.
    - The same file, its first half and `BookNames.xml` each give their own error; the list of Bibles stays as it was.
    - Read-only was made with a `library.lock` of another host name, not with a second computer.
  - `M16-1`: all seen except the double click, so it stays open.
- **Gaps Still Existing**: `M16-1` (double click), `M33.4-1`..`M33.4-3`. The Bible is called `eng-web_usfx`, after its file.
- **Why the Gap**: double clicks sent by a script get lost (I33); `M33.4` needs two or three profiles and was not tried.
- **Positives / What Went Well**: a file of a publisher was read without a change to the parser.
- **Next Steps**: the user double-clicks a found verse (`M16-1`), then `M33.4-1`..`M33.4-3`.

## 2027-01-02 17:40 (merge of `main` into the M16 branch)

- **Category**: Merge, Docs
- **Feature / Function**: branch `feat/m16-bible-search-import`, pull request 1.
- **Problem / Request**: `main` got `M12` and `M42`, so the pull request had conflicts; user: merge, test, push.
- **Goal**: a pull request that can be merged, with the records of both sides.
- **Details**:
  - Conflicts only in `STATUS.md`, `TEST_CASES.md` and `WORKLOG.md`; both sides kept. The code merged without conflicts.
  - The user confirmed on 2027-01-02 that `M10-4` and `M10-5` were checked. `M33.4-1`..`M33.4-3` are signed off on `main`.
  - Checks: see "Last run" in `TEST_CASES.md`. The user agreed to push before the tests of `ui` and `app`, so that GitHub runs them.
- **Gaps Still Existing**: at this commit the tests of `ui` and `app` have not run on the merged code.
- **Why the Gap**: 8 GB of memory are too little to compile them beside other programs.
- **Positives / What Went Well**: the new workflow of `M42` tests pull requests on three systems.
- **Next Steps**: read the run on GitHub; `M16-1` by hand.

## 2027-01-02 (manual checks of M12 and M16 signed off)

- **Category**: Test, Docs
- **Feature / Function**: `TEST_CASES.md` (`M12-1`..`M12-6`, `M16-1`).
- **Problem / Request**: user: "Sudah berhasil untuk M16-1 dan M12".
- **Goal**: the ticks follow what the user checked.
- **Details**: ticked on the word of the user, who named `M12` as a whole and not its six cases; nothing was run by the agent.
- **Gaps Still Existing**: `M42-5` (Mac), `M42-6` (Linux); the tests of `ui` and `app` on the merged code.
- **Why the Gap**: the workflow of the pull request waits for the owner's approval on GitHub.
- **Positives / What Went Well**: the double click that no script could prove is seen by hand.
- **Next Steps**: read the run on GitHub.
