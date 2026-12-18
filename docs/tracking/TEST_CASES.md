# TEST_CASES.md

Living test status tracker for [PLAN.md](../specs/PLAN.md).
Each milestone's `Verify` items are tagged:
- `[auto]` — Rust unit, integration, headless `crates/stage`, and `crates/ui` primitive tests (`cargo test --workspace`).
- `[auto-e2e]` — Multi-window / integration harness tests (`cargo test --workspace --test "*e2e*"`).
- `[manual]` — Human operator verification across Windows (primary), macOS, and Linux.

Legend:
- ✅ **Automated — verified green** (`cargo test --workspace`)
- 🔲 **Manual — operator runs & checks** (never pre-checked by an agent!)
- ⬜ **Not built yet**

Last run: 2026-12-15 — `cargo test --workspace`: **83 passed, 0 failed** (core 24 · infra 26 · ui 10 + 8 + 4 · app 8 + E2E 3 test fns = 5 mirrored `m0-lockdown` checks); `cargo fmt --all -- --check` clean; `cargo clippy --workspace --all-targets -- -D warnings` clean (0 Rust + 0 Slint warnings); real `1440×900` Skia screenshots verified for Show Mode & `--ui-gallery`.

---

## How to Maintain This File

1. **Automated tests (`[auto]` / `[auto-e2e]`)**: Add a table row under `✅ Automated` with sequential ID (`A1`, `A2` for `core`/`infra`/`services`; `B1`… for `ui/primitives`; `C1`… for `stage`/state/features; `E1`… for multi-window/remote integration), test name, clickable file link, and what it asserts. List only tests that executed green.
2. **Manual checks (`[manual]`)**: Add unchecked `- [ ] **Mx-n** <observable behavior>` items under `🔲 Manual`. **Agents must never pre-check `[manual]` boxes (`[ ]`)** — before opening any next Phase Gate Review, agents must gatekeep by listing every unchecked `[manual]` item by ID and asking the operator to verify each one, marking `- [x]` only after explicit operator confirmation.
3. **`Last run:` header**: Refresh date and exact pass counts every time the test suites run.

## Commands (Valid from `M0` Onward)

| Suite | Command |
|---|---|
| Format check (`rustfmt`) | `cargo fmt --check` |
| Lint (`clippy`, zero warnings) | `cargo clippy --workspace --all-targets -- -D warnings` |
| All unit & integration tests | `cargo test --workspace` |
| Single crate suite | `cargo test -p presenting-core` / `presenting-infra` / `presenting-services` / `presenting-stage` |
| Multi-window / integration E2E suite | `cargo test --workspace --test "*e2e*"` |
| UI Primitive Gallery (manual) | `cargo run -p presenting-app -- --ui-gallery` |

---

## ✅ Automated — Verified Green

| ID | Suite / Test | File | Verifies |
|---|---|---|---|
| A1 | `presenting-core` unit (24) | [crates/core/src](../../crates/core/src) | `migrate_json` (8: current, step upgrades, too-new, corrupt cases); `output_diff` (9: ports of `output-diff.test.ts` + D21 clear-bg / shared-src, D22 media priority, D23 empty fallback); `types` (4: camelCase round-trip, `background: null`, D21 start `None`); `settings` (3: camelCase defaults) |
| A2 | `presenting-infra` integration (26) | [crates/infra/tests](../../crates/infra/tests) | `config` 6, `json` 6 (atomic write, self-write map), `logging` 4 (`Application started`, rotation), `paths` 5 (two-phase `DataPaths`), `sqlite_smoke` 5 (FTS5 `kasih` finds `Kásih`) |
| A3 | `presenting-core` `slug::tests` (5) | [crates/core/src/slug.rs](../../crates/core/src/slug.rs) | M3 pure part (wire card 001, ported by Qwen): `slugify_ascii` punctuation, accent folding, blank → `untitled-song`; `allocate_unique_slug` `-3` suffix and free slug (vectors from React `lyrics.test.ts`; 25-input differential vs React `slugifyAscii`: 0 diffs, 2026-12-18) |
| B1 | `presenting-ui` shortcuts unit (10) | [crates/ui/src/shortcuts.rs](../../crates/ui/src/shortcuts.rs) | `F5`, `Ctrl/Cmd+F5`, `Ctrl/Cmd+Shift+F5`, `Ctrl/Cmd+F` dispatch; `Ctrl/Cmd+R/Shift+R/P/zoom` blocked; macOS labels |
| B2 | `presenting-ui` headless window (8) | [crates/ui/tests/control_window.rs](../../crates/ui/tests/control_window.rs) | Real Slint key/pointer events: `F5`/`Ctrl+F`/`Ctrl+F5` labels, `Ctrl+R`/`Ctrl+Shift+R` no-op, right-click opens dark menu, outside click closes it; Studio Shell mock models, Dark/Light flip, slide selection + Next/Next Group preview sync, gallery & BottomBin toggles |
| B3 | `presenting-ui` resize unit (4) | [crates/ui/tests/resize.rs](../../crates/ui/tests/resize.rs) | `clamp_f32` NaN/inverted bounds, left/right column width clamping preserving 320px center floor, bottom bin height clamping preserving 220px top workspace |
| C1 | `presenting-app` unit (8) | [crates/app/src](../../crates/app/src) | single-instance lock acquire/fail, port file round-trip, E2E env gate, status file write |
| E1 | `launches_and_writes_startup_log` | [crates/app/tests/e2e_m0_lockdown.rs](../../crates/app/tests/e2e_m0_lockdown.rs) | Spawns real binary with `PRESENTING_APP_USER_DATA`; status `appDataDir` = tempdir; log contains `Application started` (mirrors `m0-lockdown.spec.ts:71`) |
| E2 | `second_instance_exits_quickly_while_first_stays_open` | same | Second launch exits `0` < 5 s, first still running, `focusRequests ≥ 1`, session token unchanged (`:97`) |
| E3 | `headless_m0_control_checks` (3 scenarios) | same | right-click → app menu (`:144`); `Ctrl+R`/`Ctrl+Shift+R` keep token (`:169`); `F5`/`Ctrl+F`/`Ctrl+F5` reach app, token unchanged (`:192`) — one test fn because Slint's testing backend and the tracing subscriber are process-global |

---

## 🔲 Manual — Operator Checklist

### M0 — Rust Workspace Scaffold & Native Desktop Chrome `[manual]`
- [x] **M0-1** `cargo run -p presenting-app` opens the Control window with custom dark window chrome (no generic OS/browser bar).
- [x] **M0-2** Startup writes a rotating log file under `appData/logs/`.
- [x] **M0-3** Launching a second instance focuses the existing Control window instead of opening a second copy. *(2026-12-15 operator: no second copy, but first window not raised → fixed via winit `focus_window()`; repro script PASS 2/2; operator re-check PASS 2026-12-15)*
- [x] **M0-4** Right-clicking anywhere in the window **never** opens a generic browser/OS popup; `Ctrl/Cmd+F5` reaches the app as Countdown Start/Pause (bare `F5` reaches the app but never reloads or starts the countdown); dragging across UI chrome does not highlight labels. *(2026-12-15 operator: right-click pass; shortcut label clipped → fixed, screenshot shows full `Ctrl+F5`; operator re-check PASS 2026-12-15)*

### M0.1 — Present-Loop Primitives & State Broadcast Hub `[manual]`
- [ ] **M0.1-1** Dev harness updates inline `OutputStage` cleanly with independent background/content fades, `Clear Background`, `Clear Slide`, `backgroundPriority` toggle, and `emptyBackground` (`black` / `logo` / `custom`) fallback cycling.

### M0.2 — Design Tokens, Offline Fonts & 22 UI Primitives `[manual]`
- [ ] **M0.2-1** Opening the dev `--ui-gallery` view renders all 22 primitives and the 7 bundled offline font specimens cleanly with no missing glyphs.
- [ ] **M0.2-2** Toggling Dark / Light mode in `--ui-gallery` updates UI surfaces while preserving clear contrast and visible 2px focus rings on keyboard navigation (`Tab`).
- [ ] **M0.2-3** Right-clicking `TextInput`, `Textarea`, and the sample Slide `Card` in `--ui-gallery` opens dark studio-styled `ContextMenu` overlays.

---

## ⬜ Not Built Yet

- **Phase 0 (MVP)**: `M0.1` remainder (`crates/stage` `wgpu` renderer + broadcast hub + dev harness; pure types/diff done), `M0.2` (design tokens + offline `.ttf`/`.otf` fonts + Tabler SVGs + 22 UI primitives).
- **Phase 1 (MVP)**: `M1` (ProPresenter-style studio shell + integrated titlebar/menubar + collapsible bottom bin), `M2` (`SlidesGrid` + `PreviewPanel` + context menus), `M3` (Songs + `core::lyrics` parser), `M3.1` (New song + Song Properties), `M4` (Pre-built SQLite FTS5 Bibles), `M5` (Media + native decode + optional FFmpeg transcode + Service Playlists), `M6` (Show states + shortcuts), `M6.1` (Tags/smart filters + `notify` folder watcher).
- **Phase 2 (MVP)**: `M7` (Output window), `M8` (Stage window), `M8.1` (Confidence window), `M9` (Template Edit mode + auto-shrink), `M23` (Rich Slide Editor), `M23.2` (Generic Presentations + Quick Text Slide), `M10` (Stage editor + countdown), `M11` (Quick-edit + arrangements + Settings modal + `library.lock`), `M33` (Undo/Redo + Autosave + Backup/Restore + Crash Recovery).
- **Phase 3 (MVP)**: `M12` (Multi-screen output), `M13` (Countdown overlay), `M14` (Running-message ticker), `M15` (SQLite FTS5 Search), `M18–M19` (LAN Wireless Phone Remote), `M42` (Windows + macOS + Linux packaging & verification).
- **Post-MVP (Phases 4–10)**: `M16–M17.2`, `M20–M22`, `M23.1`, `M24–M32.1`, `M33.1–M41`, `M43–M44` (including `M38.2` OBS/Adobe-style dockable & floating workspace panels).
