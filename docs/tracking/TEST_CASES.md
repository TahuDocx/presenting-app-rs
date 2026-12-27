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

Last run: 2026-12-27 (Keyboard Shortcuts dialog) — whole workspace: **1258 passed, 0 failed** over 178 test programs; clippy clean.

Previous run: 2026-12-27 (moving video) — whole workspace: **1250 passed, 0 failed** over 177 test programs; clippy clean.

Previous run: 2026-12-26 (sound) — whole workspace: **1228 passed, 0 failed** over 175 test programs; clippy clean.

Previous run: 2026-12-26 (drag and drop) — whole workspace: **1197 passed, 0 failed** over 173 test programs; clippy clean.

Previous run: 2026-12-26 (Song Properties dialog) — whole workspace: **1177 passed, 0 failed** over 171 test programs; clippy clean.

Previous run: 2026-12-26 (New Song dialog) — whole workspace: **1174 passed, 0 failed** over 171 test programs; clippy clean.

Previous run: 2026-12-26 (text for an empty Slides panel) — whole workspace: **1164 passed, 0 failed** over 170 test programs; clippy clean.

Previous run: 2026-12-26 (keyboard in menus and lists) — whole workspace: **1163 passed, 0 failed** over 170 test programs; clippy clean.

Previous run: 2026-12-26 (stage renderer, timers and overlays) — whole workspace: **1146 passed, 0 failed** over 168 test programs; clippy clean.

Previous run: 2026-12-26 (slide cards drawn by the stage renderer) — whole workspace: **1140 passed, 0 failed** over 167 test programs; clippy clean.

Previous run: 2026-12-26 (stage renderer, pictures and fades) — whole workspace: **1133 passed, 0 failed** over 166 test programs; clippy clean.

Previous run: 2026-12-26 (stage renderer, text) — whole workspace: **1104 passed, 0 failed** over 163 test programs; clippy clean.

Previous run: 2026-12-26 (text field menu) — all crates of the workspace, four groups at once: **1082 passed, 0 failed**; clippy clean.

Previous run: 2026-12-25 (minimum width 1280 px) — `cargo test --workspace`: **1078 passed, 0 failed** over 159 test binaries; clippy clean.

Earlier the same day (known issues I2 to I12) — `cargo test --workspace --exclude presenting-app`: **1032 passed, 0 failed** over 155 test binaries; clippy clean for the whole workspace. Then `cargo test -p presenting-app`, once the open app was closed: **43 passed, 0 failed**. Together 1075 passed, 0 failed.

Earlier the same day (submenus) — `cargo test --workspace`: **1053 passed, 0 failed** over 161 test binaries; `cargo clippy --workspace --all-targets -- -D warnings` clean; `cargo fmt --check` fails only on `crates/ui/tests/bundled_fonts.rs` (unformatted before the wire plan). Run with `CARGO_BUILD_JOBS=2 CARGO_PROFILE_DEV_DEBUG=0`. The automated table below still lists only the M0 suites.

Previous run: 2026-12-15 — `cargo test --workspace`: **83 passed, 0 failed** (core 24 · infra 26 · ui 10 + 8 + 4 · app 8 + E2E 3 test fns = 5 mirrored `m0-lockdown` checks); `cargo fmt --all -- --check` clean; `cargo clippy --workspace --all-targets -- -D warnings` clean (0 Rust + 0 Slint warnings); real `1440×900` Skia screenshots verified for Show Mode & `--ui-gallery`.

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
| B4 | `presenting-ui` text field menu (4) | [crates/ui/tests/input_menu.rs](../../crates/ui/tests/input_menu.rs) | Undo, Redo, Cut, Copy, Paste, Paste as Plain Text and Select All change only the clicked field; the search follows; the mouse selects text and a right-click keeps the selection |
| B5 | `presenting-ui` preview frame (1) and 16:9 (1) | [crates/ui/tests/bind_preview.rs](../../crates/ui/tests/bind_preview.rs), [window_layout.rs](../../crates/ui/tests/window_layout.rs) | A new frame only when the output or the width changes; the stage is 16:9 at panel widths 340 to 860 px and leaves room for the Inspector |
| S1 | `presenting-stage` (20) | [crates/stage/tests](../../crates/stage/tests), [src](../../crates/stage/src) | CSS colours, shadows, outlines (4); visible layers (10); text (6): sizes, line breaks and positions equal React's `OutputView` in Chromium for 7 slides, reference and verse number, shadow, outline, odd input. `surface` unit tests (3) are counted extra |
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

<!-- Phase 1 items copied 2026-12-24 from presenting-app docs/tracking/TEST_CASES.md (same IDs; signed off
there, unchecked here). Wording changed only where Electron-specific: `npm run dev` -> `cargo run -p
presenting-app`, Chromium chrome -> OS chrome, FigCraft compare -> React app compare (rs Lesson
2026-12-15). M9.1 is Phase 1 here because rs folded Workspace Layout v2 into M1. -->

### M1 — Studio Shell, Integrated Titlebar/Menubar & Panel Architecture `[manual]`
- [x] **M1-1** Launching `cargo run -p presenting-app` renders the ProPresenter 7 studio layout cleanly (36px integrated dark TitleBar with 6-menu Menubar, Show/Edit/Stage switcher, Output/Stage/Confidence toggles, theme toggle, Left Library/Service column, Center Slides panel, Right Preview + switched `Groups | Metadata | Overlays` Inspector, and Collapsible Bottom Bin).
- [x] **M1-2** Dragging horizontal/vertical workspace splitters smoothly resizes panes without overflowing or trapping focus, and splitter sizes, theme choice, active bottom tab, and bottom-bin collapse state persist across restart.
- [x] **M1-3** Opening menus (`File · Edit · View · Presentation · Window · Help`), pressing `Ctrl/Cmd+J` to collapse/expand the Bottom Bin, pressing `F2`–`F4` to toggle Output/Stage/Confidence, and clicking window controls behave cleanly with dark menus/context menus and no native OS chrome.
- [x] **M1-4** Clicking `Help → Force Error Test` displays a non-blocking bottom-right error toast, updates the TitleBar error log badge (`Error Log` modal opens cleanly), and appends the error to `appData/logs/`.
- [x] **M9.1-1** At `1440×900`: Service Plan fills the top-left column, Slides sit center, Live Preview + Inspector right, and the Bottom Bin spans the full window width; compare against the React app at the same size.
- [x] **M9.1-2** Bottom Bin tabs read `Songs · Presentations · Media · Bible · Audio · Templates · Timers`; the `Songs` tab shows the `COLLECTIONS` sidebar (All Songs, collections, Recent, Flagged), search, tag pills, `+ New Song`, and the song table; `+ Service` and drag of a song row (and a Media card) into the Service Plan both add items; `Presentations` shows the M23.2 empty state.
- [x] **M9.1-3** At `1280×720`: nothing clips; the Inspector scrolls inside the right column; the Bottom Bin and left/right splitters still resize and persist after restart.

### M2 — Slides Grid, Live Preview, Transport & Context Menus `[manual]`
- [x] **M2-1** Clicking a slide card, pressing `Next ›` / `‹ Prev` / `Next Group »`, or pressing `←` / `→` / `Space` presents live into `PreviewPanel` with the amber `LIVE` ring (with Preview auto-hugging its controls cleanly above Inspector); `Output Lock (M2)` freezes live output while allowing slide browsing/selection until unlocked.
- [x] **M2-2** Right-clicking any slide card opens the dark `ContextMenu` with `Present Live`, `Duplicate Slide`, `Section Type ▸` submenu (recolors the thin top group bar live), and `Delete Slide`.
- [x] **M2-3** Right-clicking the `PreviewPanel` stage opens the dark canvas `ContextMenu` (`Clear Content`, `Clear Background`, `Clear All`, `Program / Clear / Black / Logo`, `Lock Output`), and the per-layer clear row (`Content`, `Bg`, `Msg`, `Overlay`, `Audio`) clears individual layers cleanly.
- [x] **M2-4** Switching `Grid ⇄ List` toggles card vs list layout cleanly, arrangement jump pills in `SlidesPanel` jump to sections, and switched Inspector tabs (`Groups | Metadata | Overlays`) edit section types, display deck metadata + `End of Deck` policy, and clear active overlays.

### M3 — Songs Library + Lyrics Parser `[manual]`
- [x] **M3-1** Clicking `+ New Song` in the Songs tab (or `File ▸ New Song`, `Ctrl/Cmd+N`) or dropping an OS `.txt` lyrics file on the open Songs tab opens `New Song`, prompts `Max lines per slide`, strips inline `[Chord]` markers from slides/output, and saves `songs/<slug>/lyrics.txt` + `song.json`.
- [x] **M3-2** Clicking a song row loads its slides cleanly into `SlidesPanel` (`Double-click` presents slide 1 live), and changing a section type in `InspectorPanel ▸ Groups` (or slide `Section Type ▸`) persists the section color across app restart.
- [x] **M3-3** Right-clicking a song row opens the dark `ContextMenu` (`Present`, `Duplicate`, `Reveal in File Manager`, `Delete…`) with confirmation dialog guard (`confirmOnDelete`), and a corrupt `song.json` is skipped & flagged without blocking startup.

### M3.1 — New Song + Song Properties Modal `[manual]`
- [x] **M3.1-1** Create a new song via `+` (`New Song`), `File ▸ New Song`, or `Ctrl/Cmd+N` (prompting `Max lines per slide`), edit properties/tags and rename title in `SongPropertiesModal` while keeping the disk folder `slug` immutable across restart, and delete with the confirmation modal guard.

### M4 — Bible Bin (Pre-Built SQLite FTS5 Bibles) `[manual]`
- [x] **M4-1** Open the Bottom Bin `Bible` tab to confirm `KJV` and `WEB` are ready immediately without a build step, type `John 3:16-18` / `Jude 24` / `Judges 6:12`, switch between `KJV` and `WEB`, and browse Book → Chapter → Verse columns (incl. `Shift+click` range select).
- [x] **M4-2** Present verses via `Present`, double-click, or right-click `ContextMenu` (`Present Verse(s)` · `Add to Service` · `Copy Reference & Text` · `Verses per Slide ▸`), and toggle `Verses / slide` and `Superscript` live in `SlidesPanel` and `PreviewPanel`.

### M5 — Media Bin, Native Video Decode & Service Playlists `[manual]`
- [x] **M5-1** Drop/import a `.mov`/`.mkv`/HEVC clip and an image/audio file outside the Media Folder into Bottom Bin `Media`: verify `! outside` warning badge, single-click scrubbable `PREVIEW · 1×` strip without pushing live, double-click live background behind lyrics, `Copy into Media Folder`, and `Transcode to MP4…` progress bar producing smooth playback.
- [x] **M5-2** Right-click media cards and service rows to verify dark `ContextMenu` actions (`Set as Background` / `Play Audio` / `Add to Service` / `Copy into Media Folder` / `Collections` / `Reveal in File Manager` / `Transcode to MP4…` / `Remove`; and `Present` / `Edit Note…` / `Move Up` / `Move Down` / `Duplicate Item` / `Remove from Service`).
- [x] **M5-3** Build a mixed Service Plan (Song + Bible passage + Media + Operator Note), drag or move items to reorder, set `Inspector ▸ Metadata ▸ End of Deck` = `Advance to next item` and step past the last slide to jump cleanly into the next item, then restart the app to confirm `reopenLastOnStartup` restores the service plan and notes.
- [x] **M5-4** Right-click a video and an audio item in `Media` (and in `Service Plan`), toggle `Loop Playback` on/off: confirm badge updates (`LOOP` ⇄ `VID`, `AUD` ⇄ `AUD · LOOP`), live playing video/audio updates without restarting, non-looping video/audio stops at end, still images omit `Loop Playback`, and the choice persists across restart.

### M6 — Show States, Per-Layer Fade Transitions & Rebindable Keyboard Shortcuts `[manual]`
- [x] **M6-1** Present lyrics over a background, then toggle `Ctrl+B` Black, `Ctrl+L` Logo (after Media `Set as Logo` on an image), `Clear`, and `Ctrl+K` Clear All: each state switches and restores cleanly with fades and no black dip; Preview right-click `Clear Logo Media` falls back to the built-in LOGO badge.
- [x] **M6-2** Step slides and swap backgrounds: the background fades in on top of the old one (old removed only once the new is solid) while lyrics cross-dissolve independently; both look smooth and distinct.
- [x] **M6-3** Open `Edit ▸ Keyboard Shortcuts…`: record a second binding for an action, remove one, switch `Prev / Next arrows` to `Up / Down`, `Reset Defaults`, restart and confirm persistence; confirm shortcuts never fire while typing in search/text fields or while recording.

### M6.1 — Library Organization & Folder Watcher `[manual]`
- [x] **M6.1-1** Add tags (Song Properties) and collections (row right-click `Collections ▸`, `New Collection…`), then use the `All · Recent · Flagged · <tag>` pills and the Collections list; present a song and confirm it appears first under `Recent`, also after a restart.
- [x] **M6.1-2** With a song open (and live), edit its `lyrics.txt` in an external text editor and save: the library and the open deck update within about a second, Output keeps the projected slide until you present again, and saving inside the app does not trigger an extra reload.

---

## ⬜ Not Built Yet

- **Phase 0 (MVP)**: `M0.1` remainder (`crates/stage` `wgpu` renderer + broadcast hub + dev harness; pure types/diff done), `M0.2` (design tokens + offline `.ttf`/`.otf` fonts + Tabler SVGs + 22 UI primitives).
- **Phase 1 (MVP)**: `M1` (ProPresenter-style studio shell + integrated titlebar/menubar + collapsible bottom bin), `M2` (`SlidesGrid` + `PreviewPanel` + context menus), `M3` (Songs + `core::lyrics` parser), `M3.1` (New song + Song Properties), `M4` (Pre-built SQLite FTS5 Bibles), `M5` (Media + native decode + optional FFmpeg transcode + Service Playlists), `M6` (Show states + shortcuts), `M6.1` (Tags/smart filters + `notify` folder watcher).
- **Phase 2 (MVP)**: `M7` (Output window), `M8` (Stage window), `M8.1` (Confidence window), `M9` (Template Edit mode + auto-shrink), `M23` (Rich Slide Editor), `M23.2` (Generic Presentations + Quick Text Slide), `M10` (Stage editor + countdown), `M11` (Quick-edit + arrangements + Settings modal + `library.lock`), `M33` (Undo/Redo + Autosave + Backup/Restore + Crash Recovery).
- **Phase 3 (MVP)**: `M12` (Multi-screen output), `M13` (Countdown overlay), `M14` (Running-message ticker), `M15` (SQLite FTS5 Search), `M18–M19` (LAN Wireless Phone Remote), `M42` (Windows + macOS + Linux packaging & verification).
- **Post-MVP (Phases 4–10)**: `M16–M17.2`, `M20–M22`, `M23.1`, `M24–M32.1`, `M33.1–M41`, `M43–M44` (including `M38.2` OBS/Adobe-style dockable & floating workspace panels).
