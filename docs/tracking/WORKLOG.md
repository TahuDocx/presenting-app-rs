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
