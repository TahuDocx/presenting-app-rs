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

Last run: 2027-01-02 (merge of `main` with `M12` and `M42` into the M16 branch, 8 GB computer, Rust 1.101) — `core`, `infra`, `services`, `stage`: **695 passed, 6 failed** over 64 test programs, the same 6 as in the run below; `cargo fmt --check` clean. The tests of `ui` and `app` did **not** run there (memory; `cargo check` of both is clean), nor did those of `audio` or clippy: GitHub Actions runs them for the pull request.

Previous run: 2027-01-02 (M16, Bible search and import, on another computer: Rust 1.101, 8 GB) — whole workspace: **1613 passed, 6 failed** over 231 test programs; no failure comes from M16: 5 read the sibling `../presenting-app/resources/bibles`, which is not there (`bible_list`, `bible_lookup`, `trimm_media_bible`), and `stage_frames_read_only_a_few_pictures_at_the_same_time` depends on a 5 ms sleep (8 of 10 runs alone fail there, `crates/stage` is unchanged). Two click tests were added after it and pass. Clippy did not finish for `ui` and `app` (memory).

Previous run: 2026-12-30 (M42, packages) — whole workspace: **1640 passed, 0 failed** over 223 test programs; clippy clean.

Previous run: 2026-12-30 (M12, second audience output) — whole workspace: **1638 passed, 0 failed** over 223 test programs; clippy clean.

Previous run: 2026-12-30 (M14, running message) — whole workspace: **1600 passed, 0 failed** over 221 test programs (`text_fields` corrected and run again on its own); clippy clean.

Previous run: 2026-12-29 (M33.4 transfer & portable media paths) — `cargo fmt --check` clean, `cargo clippy --workspace --all-targets -- -D warnings` clean; `cargo test --workspace --no-fail-fast`: **1534 passed, 6 failed** (all 6 sandbox-only: 5 read sibling `../presenting-app/resources/bibles`, 1 `tasklist` in `appcore_pid_check`; **14/14 new M33.4 tests green**).

Previous run: 2026-12-29 (M13, countdown on the Output) — whole workspace: **1526 passed, 0 failed** over 211 test programs; clippy clean.

Previous run: 2026-12-29 (the rest of the keyboard) — whole workspace: **1521 passed, 0 failed** over 211 test programs; clippy clean.

Previous run: 2026-12-29 (label of the Current Slide box) — whole workspace: **1514 passed, 0 failed** over 211 test programs; clippy clean.

Previous run: 2026-12-29 (Ctrl+Z after a click on a button) — whole workspace: **1513 passed, 0 failed** over 211 test programs; clippy clean.

Previous run: 2026-12-29 (lost double click) — whole workspace: **1510 passed, 0 failed** over 210 test programs; clippy clean.

Previous run: 2026-12-29 (other items while a video is live) — whole workspace: **1505 tests** over 209 test programs: 1504 passed, 1 failed (`stage_video`, a test that depended on the speed of a thread); that program passed after the test was fixed, also in 320 parallel runs; clippy clean.

Previous run: 2026-12-29 (fades of a service video) — whole workspace: **1500 passed, 0 failed** over 209 test programs; clippy clean.

Previous run: 2026-12-29 (player for the live sound) — whole workspace: **1494 tests** over 209 test programs: 1493 passed, 1 failed (an error in the new test itself), and that program passed after the fix; clippy clean.

Previous run: 2026-12-28 (sounds beside a service video) — whole workspace: **1488 passed, 0 failed** over 209 test programs; clippy clean.

Previous run: 2026-12-28 (service video) — whole workspace: **1484 passed, 0 failed** over 208 test programs; clippy clean.

Previous run: 2026-12-28 (Remote panel) — whole workspace: **1419 passed, 0 failed** over 201 test programs; clippy clean.

Previous run: 2026-12-28 (Quick Edit, arrangement drag) — whole workspace: **1391 passed, 0 failed** over 198 test programs; clippy clean.

Previous run: 2026-12-28 (Backup and Restore) — whole workspace: **1382 passed, 0 failed** over 197 test programs; clippy clean.

Previous run: 2026-12-28 (low window) — whole workspace: **1371 passed, 0 failed** over 196 test programs; clippy clean.

Previous run: 2026-12-28 (Template editor) — whole workspace: **1370 passed, 0 failed** over 196 test programs; clippy clean.

Previous run: 2026-12-27 (Output window) — whole workspace: **1352 passed, 0 failed** over 194 test programs; clippy clean.

Previous run: 2026-12-27 (Keyboard Shortcuts dialog) — whole workspace: **1258 passed, 0 failed** over 178 test programs; clippy clean.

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
| A4 | `presenting-core` `portable_paths` (5) | [crates/core/tests/portable_paths.rs](../../crates/core/tests/portable_paths.rs) | Cross-OS `media/<rel>` normalization, traversal/absolute rejection, `media://` decode (Win32 + POSIX), `to_portable_media_ref`, legacy absolute/URL remapping |
| A5 | `presenting-services` `portable_media_paths` (1) & `transfer` (4) | [crates/services/tests/transfer.rs](../../crates/services/tests/transfer.rs) | Relative `media/<rel>` disk storage across `media.json`, `settings.library.json`, `song.json`, `presentation.json`, `templates/*.json`, `playlists/*.json`; full library transfer (bundles external media + custom Bibles, omits `settings.machine.json` & bundled Bibles); single service bundle dependency closure; `MergeKeepNewer`/`OverwriteConflicts`/`ReplaceLibrary`; legacy URL remapping & zip-slip rejection |
| B6 | `presenting-ui` `bind_transfer_dialog` (3) | [crates/ui/tests/bind_transfer_dialog.rs](../../crates/ui/tests/bind_transfer_dialog.rs) | `File` menu entries (`Transfer Library…`, `Export Service Bundle…` disabled without plan, `Import Service Bundle…`), full library export with custom Bibles, dry-run preview & `Replace Library` danger prompt |
| A6 | `presenting-services` `bible_import` (9) & `bible_search` (3) | [crates/services/tests/bible_import.rs](../../crates/services/tests/bible_import.rs), [bible_search.rs](../../crates/services/tests/bible_search.rs) | Zefania, OSIS (both verse forms, book names of another language) and USFX without notes and headings; UTF-16 and UTF-8 mark; a damaged file or one of another kind leaves nothing behind; a Bible is never replaced; progress only grows to 100. Search: closest verse first, total beside the 200 shown, any text is safe |
| B7 | `presenting-ui` Bible search & import (`bind_bible` 6 new, `bridge_bible` 1 new, `visible_rows` 1 new) | [crates/ui/tests/bind_bible.rs](../../crates/ui/tests/bind_bible.rs), [bridge_bible.rs](../../crates/ui/tests/bridge_bible.rs) | Words that are no reference are searched, click selects, double click presents, a new translation searches again; import: progress, one at a time, cancel, failure, read-only |
| C2 | `appmedia_imports_and_searches_a_bible` (1) | [crates/app/tests/backend_media.rs](../../crates/app/tests/backend_media.rs) | File dialog, import with progress events, search in the new Bible, refused when read-only |
| E4 | `e2e_transfer_full_library_and_service_bundle_across_clean_profiles` (1) | [crates/app/tests/e2e_transfer.rs](../../crates/app/tests/e2e_transfer.rs) | Profile A → Profile B (full transfer) & Profile C (service bundle) after deleting A's external media folder: zero `missingOnDisk`, readable stage picture bytes, target `settings.machine.json` monitor preserved, service bundle auto-opened |

---

## 🔲 Manual — Operator Checklist

### M0 — Rust Workspace Scaffold & Native Desktop Chrome `[manual]`
- [x] **M0-1** `cargo run -p presenting-app` opens the Control window with custom dark window chrome (no generic OS/browser bar).
- [x] **M0-2** Startup writes a rotating log file under `appData/logs/`.
- [x] **M0-3** Launching a second instance focuses the existing Control window instead of opening a second copy. *(2026-12-15 operator: no second copy, but first window not raised → fixed via winit `focus_window()`; repro script PASS 2/2; operator re-check PASS 2026-12-15)*
- [x] **M0-4** Right-clicking anywhere in the window **never** opens a generic browser/OS popup; `Ctrl/Cmd+F5` reaches the app as Countdown Start/Pause (bare `F5` reaches the app but never reloads or starts the countdown); dragging across UI chrome does not highlight labels. *(2026-12-15 operator: right-click pass; shortcut label clipped → fixed, screenshot shows full `Ctrl+F5`; operator re-check PASS 2026-12-15)*
- [x] **M0-5** Without the mouse: press `Tab` until the ring is on the side list of `Songs` (`All Songs`), move with `↑` / `↓` and press `Enter`: the list on the right follows. The same in `Presentations` and `Media`, where the last row is `+ Collection` / `+ Playlist`; on the cards of `Templates` (`←` / `→` too); on the rows of `Timers`; and on the layers of `Edit` mode.
- [x] **M0-6** Open a menu and type the first letters of a row: that row is highlighted, `Enter` runs it. The same letter again goes to the next row with that letter. The same in a right-click menu and in a long select list, for example the fonts in `Edit` mode.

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
- [x] **M5-5** Collapse the bottom panel and double-click a sound or picture near the bottom of a long Service Plan: it plays or shows at once and the panel stays closed. Click it once: the item is selected, and after about half a second the panel opens with its preview.

### M6 — Show States, Per-Layer Fade Transitions & Rebindable Keyboard Shortcuts `[manual]`
- [x] **M6-1** Present lyrics over a background, then toggle `Ctrl+B` Black, `Ctrl+L` Logo (after Media `Set as Logo` on an image), `Clear`, and `Ctrl+K` Clear All: each state switches and restores cleanly with fades and no black dip; Preview right-click `Clear Logo Media` falls back to the built-in LOGO badge.
- [x] **M6-2** Step slides and swap backgrounds: the background fades in on top of the old one (old removed only once the new is solid) while lyrics cross-dissolve independently; both look smooth and distinct.
- [x] **M6-3** Open `Edit ▸ Keyboard Shortcuts…`: record a second binding for an action, remove one, switch `Prev / Next arrows` to `Up / Down`, `Reset Defaults`, restart and confirm persistence; confirm shortcuts never fire while typing in search/text fields or while recording.

### M6.1 — Library Organization & Folder Watcher `[manual]`
- [x] **M6.1-1** Add tags (Song Properties) and collections (row right-click `Collections ▸`, `New Collection…`), then use the `All · Recent · Flagged · <tag>` pills and the Collections list; present a song and confirm it appears first under `Recent`, also after a restart.
- [x] **M6.1-2** With a song open (and live), edit its `lyrics.txt` in an external text editor and save: the library and the open deck update within about a second, Output keeps the projected slide until you present again, and saving inside the app does not trigger an extra reload.

### M7 — Real Audience Output Window & Monitor Routing `[manual]`
- [x] **M7-1** Press `F2` or click `Output` on a dual-monitor setup to open a frameless fullscreen Audience Output on the secondary display with no titlebar or cursor clutter (on single-monitor setups, confirm it opens as a movable 16:9 window); present slides and confirm live mirroring, then close via `F2` or OS close and confirm the titlebar toggle resets.
- [x] **M7-2** Open `Window ▸ Output Display ▸`, switch between `Automatic` and a connected display, restart to verify persistence, and unplug/disconnect the target display while Output is open to confirm fallback to a movable 16:9 window (and return to fullscreen when reconnected).

### M9 — Template Layout Model & Edit Mode `[manual]`
- [x] **M9-1** Open TopBar `Edit` mode in `cargo run -p presenting-app`: drag and 8-handle resize elements with snapping guides, toggle `Safe Area` and adjust `Safe %`, add/reorder/delete layers, tweak Typography / Auto-Shrink (`Auto-Shrink` shrinks long lyrics cleanly inside a narrow box), click `Save Template`, and verify inline Preview and the Audience Output window match pixel-for-pixel (also after restart).
- [x] **M9-2** Open Bottom Bin `Templates`: verify the 5 seeded templates render 16:9 thumbnails (incl. `Top Half Centered`), click a template card to apply live, double-click to edit, create/duplicate/delete (with `confirmOnDelete` guard), and use right-click `Set as Default for ▸` (`Song`, `Scripture`, `Presentation`, `Media Text`) to confirm Songs and Bible passages pick up their assigned default templates automatically.

### M33 — Reliability: Full Undo/Redo, Autosave, Backup/Restore & Crash Recovery `[manual]`
- [x] **M33-1** In `EditMode` (`cargo run -p presenting-app`), drag/resize an element, add/delete/reorder a layer, and tweak inspector typography: press `Ctrl/Cmd+Z` to undo step-by-step (one entry per completed drag gesture), press `Ctrl/Cmd+Shift+Z` or `Ctrl+Y` to redo, and verify `Edit ▸ Undo <action>` / `Edit ▸ Redo <action>` in the TitleBar Menubar updates labels/enabled states and executes cleanly (while `Ctrl/Cmd+Z` inside text inputs keeps native text undo).
- [x] **M33-2** In `ServicePanel` (`cargo run -p presenting-app`), make 10 edits (add items, drag/button reorder, duplicate, edit note, rename service plan, remove item): press `Ctrl/Cmd+Z` and `Ctrl/Cmd+Shift+Z` to step backward/forward cleanly, then open `File ▸ Backup Library Now…` (test text/JSON-only and `+ Include media`), mutate a song or service plan, and run `File ▸ Restore Backup…` (confirm danger prompt restores library cleanly without altering computer monitor/window settings).
- [x] **M33-3** Present a slide live mid-service in `cargo run -p presenting-app`, then force-kill the app (Task Manager / `taskkill /F`) without clean exit; relaunch `cargo run -p presenting-app` and confirm the Service Plan auto-restores and the amber Crash Recovery banner offers one-click **`Resume Last Output`** (and clean-closing writes a rotating `backup-*.zip` under `<appData>/backups/` and removes `session.recovery.json`).
- [x] **M33-4** In `cargo run -p presenting-app`, present a slide (and optionally open Output `F2`): click `×` (or `Alt+F4` / `File ▸ Close Window`), confirm the `Close Presenting App?` prompt warns about active Output/Remote, click `Stay Open` (app stays open); click `×` again and click `Close App` (app exits cleanly, relaunch shows NO Crash Recovery banner); repeat by presenting a slide and force-killing the app from Task Manager / terminal without confirming the prompt — relaunch shows the amber `Previous session ended unexpectedly` Crash Recovery banner.

### M11 — Quick-Edit, Song Arrangements, Settings Modal & Library Lock `[manual]`
- [x] **M11-1** In `cargo run -p presenting-app`: open `Quick Edit Lyrics…` (from `SlidesPanel` `Quick Edit` button or Song/Slide `<ContextMenu>`), edit lyrics & click `Format Lyrics` (`serializeLyrics`), save and verify `Ctrl/Cmd+Z` undoes it cleanly; in `Inspector ▸ Groups`, reorder/repeat sections via `Arrangement` chips (`+ Chorus`, move left/right, drag, `Reset Order`) and confirm jump pills & slides expand in order; open `Edit` mode and pick both a bundled and an installed OS system font in `FontPicker`.
- [x] **M11-2** Open `File ▸ Settings…` (`Ctrl/Cmd+,`): inspect all 9 tabs (`General · Display / Output · Media · Bible · Audio · Remote · Reliability · Shortcuts · Presenter Clicker`) with machine vs portable scope badge/footer, relocate `Library Folder` via `Change Folder…`, test `library.lock` read-only banner + `Override Lock` by seeding a `library.lock` file before launch, and drag a Media card onto a song slide card (plus `Set/Clear Slide Background` context menu) then present it with `Background Priority` set to `slide` vs `media`.
- [x] **M11-3** In `Settings ▸ Presenter Clicker`: plug in a real wireless presenter clicker, click `Detect Clicker Keys`, press its buttons (check conflict warnings if it overlaps `shortcuts.json`), toggle `Ignore Presenter Clicker Keys` ON, save, then press the clicker during a live song — confirm nothing advances and the TitleBar `"Clicker ignored"` indicator flashes.

### M8 — Stage Display Window `[manual]`
- [x] **M8-1** Press `F3` (or click `Stage` in the TitleBar) in `cargo run -p presenting-app`: on a multi-monitor setup confirm Stage Display opens fullscreen on the next free non-primary display without displacing Audience Output (on single-monitor setups, confirm it opens as a movable 16:9 window cascaded from Output); present slides and confirm Current (amber border, slide counter, section badge), Next, OS-locale 12h/24h Clock, Countdown, Elapsed Timer, and Speaker Cue bar match the React app and update live without stealing Control focus.
- [x] **M8-2** Open `Window ▸ Stage Display ▸` (and `Settings ▸ Display / Output ▸ Stage Display`) to route Stage between `Automatic` and a connected display, restart to verify persistence, and switch `Settings ▸ Display / Output ▸ Stage Cross-Item Next Preview` between `Show next service item preview` and `Show blank at item end` on the last slide of a service item to confirm Stage updates immediately.

### M8.1 — Confidence Display Window `[manual]`
- [x] **M8.1-1** Press `F4` (or click `Confidence` in the TitleBar) in `cargo run -p presenting-app`: verify the Confidence Display window opens independently alongside Output (`F2`) and Stage (`F3`) (fullscreen on next free non-primary monitor, or movable 16:9 window cascaded on single-monitor setups), matches the React app (color-coded section badge, `<Title> · Key of <Key>`, `Slide N / M`, amber timer/clock, huge bold white current lyrics, hairline divider, muted `NEXT · <SECTION>` + next lyrics), dims lyrics in Clear mode with `· CLEARED`, and never steals Control focus.
- [x] **M8.1-2** Open `Window ▸ Confidence Display ▸` (and `Settings ▸ Display / Output ▸ Confidence Display`) to route Confidence between `Automatic` and a connected display, restart to verify persistence, and confirm `confidencelayouts/default.json` exists in the library folder.

### M23.2 — Generic Presentations & Quick Text Slide `[manual]`
- [x] **M23.2-1** Open Bottom Bin `Presentations` in `cargo run -p presenting-app` (matching the React app): create a multi-slide sermon/announcement deck via `+ New Presentation` (or `File ▸ New Presentation` `Ctrl/Cmd+Shift+N`), filter by Collection/Tag/Search, switch `Grid | List`, drag or click `+ Service` to add it to Service Plan, right-click a Song in `Songs` and run `Convert to Presentation…`, then restart to verify decks persist cleanly under `presentations/<slug>/presentation.json`.
- [x] **M23.2-2** Press `Ctrl/Cmd+Shift+T` (or click `+ Quick Slide` in `SlidesPanel` / `PresentationsTab`) mid-service: type a heading/body, choose a template, click `Present Live` (or `Ctrl/Cmd+Enter`) to verify instant live presentation on Output/Stage/Confidence, then test `Save as Presentation` to save an ad-hoc slide into the Presentations library.

### M23 — Rich Slide Editor `[manual]`
- [x] **M23-1** Open a Presentation slide in `SlideEditor` (`Edit Slide` button or right-click `Open in Slide Editor`, matching the React app): add shapes, styled text, image/media, timer, and copyright layers; drag/resize with snapping guides & `Safe Area`; test layer z-order (`Bring Up` / `Send Down` / right-click `Bring to Front` / `Send to Back`), `Lock`, `Hide/Show`, `Duplicate`, and `Ctrl/Cmd+Z` / `Ctrl/Cmd+Shift+Z` Undo/Redo; click `Save Slide Override` while that slide is live on Audience Output (`F2`) and verify live Output does NOT change until you return to `Show` and re-select the slide, then matches pixel-for-pixel and persists across restart; confirm `Reset Slide to Template` restores template layout.
- [x] **M23-2** With a Song selected, switch to `Edit` → `Slide` (or right-click a Song slide card) and confirm Songs stay template-driven with `"Convert to Presentation…"` unlocking per-slide editing; switch `Slide | Template` in the left Edit header and confirm `M9` Template editing still works cleanly alongside `SlideEditor`.

### M10 — Stage Layout Editor & Countdown Engine `[manual]`
- [x] **M10-1** Open Stage Display (`F3`), switch Control to TopBar `Stage` mode (matching the React app): drag/resize boxes with magnetic snapping guides, add/remove a `Custom Text` box from the left palette, tweak Style Inspector bounds/colors/radius/font, test `Ctrl/Cmd+Z` / `Ctrl/Cmd+Shift+Z` Undo/Redo, duplicate/create/delete a layout (with danger confirmation prompt), and click `Save Layout` — verify the open Stage Display window updates live immediately without restart and persists in `stagelayouts/*.json` across restart.
- [x] **M10-2** Open Bottom Bin `Timers` (matching the React app): verify all 4 fixed timers (`Pre-Service`, `Start 10:00`, `Sermon`, `System Clock`), test Start/Pause/Reset, `-1m`/`+1m`/`+5m` nudges, mode switch (`CD | To Time | Up | Clock`), corner placement (`Top-Right`..`Bottom-Left`), `Out`/`Stg`/`Overrun` pills + `End message`, `Sermon` elapsed `Limit:` threshold turning red + blinking while running (solid red when paused), `Hide`, and keyboard shortcuts (`Ctrl/Cmd+F5` Start/Pause, `Ctrl/Cmd+Shift+F5` Reset, `F1` Toggle Countdown Overlay) — verify live Stage Display and Audience Preview/Output countdown stay in sync with zero drift or flicker.
- [x] **M10-3** Bottom Bin `Timers`: double-click a timer name, or right-click the row and pick `Rename…`, to rename any of the four timers; `Enter` saves, `Escape` cancels, an empty name restores the default, and the name is still there after restart.
- [x] **M10-4** In `Stage` mode type a letter into `Header Label`, click an align button, press `Ctrl/Cmd+Z`: the box goes back and the letter stays. Type a letter and press `Ctrl/Cmd+Z` without a click: the letter goes. The same in `Edit` mode with a text field, an align button and the `Auto-Shrink` switch.
- [x] **M10-5** In `Stage` mode select the `Current Slide` box, type a `Header Label`, press `Save Layout` and open the Stage window (`F3`) with a song slide live: the heading reads `<LABEL> · SLIDE 2 OF 5`. Empty the label and save: it reads `CURRENT · SLIDE 2 OF 5` again.

### M18 — Wireless Server & PIN-Gated Remote `[manual]`
- [x] **M18-1** Open `cargo run -p presenting-app`, enable Wireless Phone Remote via TitleBar `Remote` QR popover (or `File ▸ Settings… ▸ Remote`, matching the React app), verify the server starts off by default, inspect the LAN URL / NIC interface switcher / QR code / Access PIN, scan the QR code on a real phone on the same Wi-Fi network, confirm wrong PIN shows attempt feedback, enter the live PIN, and drive `‹ Prev` / `Next ›` / `Next Section »`, `Program / Black / Clear / Logo`, and `Layer Clear` buttons while verifying Control Preview and Audience Output (`F2`) mirror live with zero lag.
- [x] **M18-2** In Control (`Remote` popover and `Settings ▸ Remote`), confirm the connected phone appears in the count/list, click `Regenerate PIN` (verify new PIN required on fresh joins), click `Revoke all remote sessions` (verify the connected phone immediately locks back to the PIN screen), and toggle the server OFF to verify the LAN port stops serving cleanly.

### M19 — Remote Service Plan, Add Song/Bible & Countdown `[manual]`
- [x] **M19-1** On a real phone over Wi-Fi (`cargo run -p presenting-app`, Remote on), run a full service from the phone only: in `Service` tap an item (goes live on slide 1 in Control Preview and Audience Output `F2`); in `Song` search a title and `+ Add` it (lands after the live item, slot label `AFTER NN` correct, Control `Ctrl/Cmd+Z` undoes it); in `Bible` type `John 3:16-18`, pick a translation, preview, and add (one playlist item); in `Control` start/pause/reset the countdown and confirm Stage/Output timers follow; confirm `Prev`/`Next`/`Sections` stay visible on every tab; on a tablet / desktop (>= 1024px) confirm the Service plan sits left of the monitor with the icon rail on the right, `+ Song` / `+ Bible` open prompts that close after adding (and on `Esc` / backdrop / `×`); on a portrait tablet (700–1023px) confirm the Service plan sits under the monitor.
- [x] **M19-2** On a real phone/tablet over Wi-Fi (`cargo run -p presenting-app`, Remote on), select a multi-section song, tap `Arrange` in `SECTIONS`, repeat a section (`+ Chorus`), reorder via up/down arrows (and drag on desktop/tablet), remove a section, confirm both Remote `SECTIONS` pills and Control `Slides` / `Inspector ▸ Arrangement` update live (and Control `Ctrl/Cmd+Z` undoes it), tap `Reset Order`, and verify `Arrange` hides when switching to a Bible passage.
- [x] **M19-3** On a real phone/tablet over Wi-Fi (`cargo run -p presenting-app`, Remote on), load a song, a Bible passage, and a presentation in turn: the remote tab/panel reads `Lyrics` / `Verses` / `Slides`; the grouped list matches Control `Slides` List view (colored section bars, repeated sections in playback order); tapping any row goes live in Control Preview and Audience Output (`F2`) and the amber `LIVE` row follows `Prev` / `Next` and scrolls into view inside the list without moving the Current / Next monitor; editing the song arrangement updates the list live; on a phone the tab bar fits 5 tabs on one line, and on a tablet / desktop the list sits below `SECTIONS`.

### M12 — Second Audience Output `[manual]`
- [x] **M12-1** `Settings ▸ Display / Output`, card `SECOND AUDIENCE OUTPUT`: `Add Output`, choose the template `Lower-Third Bar`, `OK`. Press `F2`: two output windows open. Go through a song: both change together, each with its own look. A presentation slide that you laid out yourself in Edit mode keeps its layout on both.
- [x] **M12-2** Give the second output the background `Green`, then a picture or video from Media, and another title-safe inset: the main output stays as it was. `Clear` and `Clear All` leave the green, `Black` covers both.
- [x] **M12-3** In OBS add a `Window Capture` of `Audience Output 2` (capture method `Windows 10 (1903 and up)`). Maximize Control over it, play a service video and show a running message: the picture in OBS goes on smoothly, also with Control minimized. With the green background, a `Color Key` or `Chroma Key` filter in OBS leaves the lyrics over your camera.
- [x] **M12-4** `Output`, `F2` and `Window ▸ Toggle All Outputs` open and close both; `Window ▸ Toggle Main Output` and `Window ▸ Toggle Livestream` only one. Close the app: the question names both. Start again: name and look are still there. Switch `Open together with the main output` off: `F2` opens only the main one.
- [x] **M12-5** With a second display: choose it under `Window ▸ Livestream Display`. The second output fills it, and the main one (`Automatic`) becomes a window or takes another display. Unplug the display and plug it in again: the outputs find their places, and the keyboard stays with Control.
- [x] **M12-6** The small `1 | 2` at the top of the Live Preview shows the main output or the second one, also while a video plays. Without a second output it is not there.

### M13 — Global Countdown Overlay `[manual]`
- [x] **M13-1** Start the app with the Logo as the first picture and open the Output (`F2`) and the Stage window (`F3`). Press `F1` and `Ctrl/Cmd+F5`: the countdown runs above the Logo. Present a slide and a video: it stays on top. `Black` hides it, and it is back after `Black`. `-1m` / `+1m`, Pause and Start change the time without a fade; `F1` fades it out and in. Output, Stage window and the `Timers` tab always read the same.
- [x] **M13-2** Set the countdown to `0:10` and start it. At the end `00:00` blinks on the Output, the Stage window and in the `Timers` tab until `Reset`. With an `End message` that text stands still instead. With `Overrun` it counts on in red below zero.
- [x] **M13-3** Switch `Out` on for `Pre-Service` and `System Clock`, then `Clear All` (`Ctrl/Cmd+K`): both go, and both `Out` buttons are off. `F1` (or `Out`) brings back only the countdown. In the Inspector, tab `Overlays`, the row `Countdown` runs with it, reads `Live`, and its `Clear` takes the countdown away.

### M14 — Running Message `[manual]`
- [x] **M14-1** Bottom tab `Messages`: `+ New Message`, type a title, `Enter`, type the message, `Enter`, `Show`. The title stops at 40 characters. The box of a long message grows downward line by line; `Show` and `Save` stay at the top. The title stands in the list and nowhere else: not on the Output, the Stage window or the phone. With the Output open the text runs from right to left at the bottom, over a slide and over a playing video, without jerks. Try `Top`, `Static` and the three speeds while it shows: a new speed goes on from the same place. `Hide` fades it out. The Stage window shows the text as `SPEAKER CUE`.
- [x] **M14-2** Show a message, then `Clear All` (`Ctrl/Cmd+K`): it goes and its button reads `Show` again. `Show` brings it back, the slide stays cleared. `Black` and `Logo` hide it; it runs on afterwards.
- [x] **M14-3** Save three messages, change one, delete one (right-click, it asks first), restart the app: the list is right. Make a backup, delete a message, restore the backup: it is there again.
- [x] **M14-4** On a real phone, tab `Control`: after the first `Show` there is a row `MESSAGE` with the text. Its button hides and shows the message, on the Output too.
- [x] **M14-5** `+ New Message` and choose `Top` before writing anything: no error, the row is called `New message` and its `Show` is off. Write a text: `Save` lights up, saves, and goes dark again. Right-click the row: `Delete…` is there and asks first.
- [x] **M14-6** Under the message stand three lists in one row: `Position`, `Motion`, `Speed`. Each opens fully inside the window and changes the message, also while it shows. With `Static` the list `Speed` is off. Choose another message: the lists show its values.

### M15 — Instant Full-Text Search (SQLite FTS5) `[manual]`
- [x] **M15-1** In `cargo run -p presenting-app`, press `/` or `Ctrl/Cmd+F` outside text inputs to focus the library search bar (never opening browser find), search songs by a phrase inside the **lyric body** (not the title) and with/without diacritics (`kasih` vs `kásih`), verify sub-50ms filtering with title matches ranked ahead of lyric-only matches, switch to `Presentations` and search by text inside a slide, then open `File ▸ Settings… ▸ General` and click `Rebuild Search Index` to confirm the rebuild toast completes cleanly.
- [x] **M15-2** Enable Wireless Phone Remote (`M18`/`M19`), open the `Song` tab (or `+ Song` modal) on a phone/browser, and type a lyric-only phrase to confirm phone remote song search now returns matches by lyric body via FTS5.

### M32a — Service Video Player `[manual]`
- [x] **M32a-1** In `cargo run -p presenting-app`, add a real video with sound (MP4) to a service, open the Audience Output (`F2`), single-click the item (the center panel becomes the player showing the first frame, nothing goes live, no sound), then `Present`: the video fills the Output (letterboxed on black, never behind lyrics), you hear it once from the Control machine (no echo or doubled audio), and the Live badge shows.
- [x] **M32a-2** While it plays, drag the seek bar, pause / resume, change `Volume`, `Mute`; the Output picture follows within a fraction of a second after each action and the elapsed / total labels match. Repeat with Output on a second monitor; the picture never freezes or skips visibly.
- [x] **M32a-3** Let the video end: the Output freezes on the last frame and the button reads `Replay`; `Replay` restarts it. Turn `Loop` on (same row as the time bar): it restarts by itself with no black flash; turn it off mid-play and it freezes at the end.
- [x] **M32a-4** While a video is live: `Space` plays/pauses, `←` / `→` seek 5 s, `Next` / `Prev` slide keys do nothing, `↓` moves to the next service item; `Clear All` (`Ctrl/Cmd+K`) removes the video, `Black` hides the picture but sound continues, double-clicking a song or Bible verse stops the video and returns the slide grid.
- [x] **M32a-5** With the Audience Output open: present a song slide, then a video, then another video, then the song again. Every change fades, on the Output and in the live preview; there is no black flash, and the slide does not shine through between the two videos. The sound of the video fades out when you leave or pause it.
- [x] **M32a-6** While a video is live, click another video, a song, a presentation and a verse of the plan once each, and a song in the `Songs` tab: the live video goes on, picture and sound, while the center panel shows the clicked item. Click the live video's row: its player is back with the right time. Open the song again and click one of its slides: the slide fades in and the video stops. While you look at another item, `↓` goes to the item after the live video.

### M21a — Player for the Live Sound `[manual]`
- [x] **M21a-1** Present a video of the Service Plan, then double-click an audio item: a row with the sound's name appears at the bottom of the center panel, under the video's own controls. Pause, resume, drag its seek bar, change its volume, `Mute`: only the sound changes, the video goes on. `Stop` (`×`) takes the row away.
- [x] **M21a-2** Play an audio item, then present a song: the same row stands under the slides and works there. Turn `Loop` on: the sound starts again at its end, and `Loop Playback` in the item's right-click menu is ticked. Turn it off: the row goes away when the sound ends.
- [x] **M21a-3** The video player has no `Next Item` button. While a video is live, `↓` still goes on to the next item.

### SR — Startup: Last Service Plan, Empty Slides `[manual]`
- [x] **SR-1** In `cargo run -p presenting-app`: open a Service Plan and select a song, close via the window `×` and `Close App`, relaunch: the same Service Plan is open, no item is selected, the center Slides panel reads `No item selected` (no Amazing Grace), nothing is live. Turn off `Settings ▸ General ▸ Reopen last Service Plan on startup`, relaunch: no Service Plan open, Slides panel empty. Force-kill the app (Task Manager) mid-service, relaunch: the crash recovery banner shows and its Service Plan is the one open. Run `cargo run -p presenting-app -- --e2e`: Slides panel shows Amazing Grace on startup, nothing live.

### M33.4 — Portable Machine Transfer, Relative Media Paths & Service Bundles `[manual]`
- [x] **M33.4-1** Prep a Service Plan on Profile/Computer A with a song (slide background), presentation (background element), and outside-folder media item; run `File ▸ Transfer Library… ▸ Export Transfer…` (try with & without custom Bibles), then on a clean Profile/Computer B run `File ▸ Import Service Bundle…` (or `Transfer Library… ▸ Import Archive ▸ Browse .zip…`) — confirm dry-run preview counts/conflicts, import completes with zero missing media, stage/preview renders every image/video, and Computer B's display/monitor settings stay untouched.
- [x] **M33.4-2** With a Service Plan open, run `File ▸ Export Service Bundle…`, confirm disabled when no plan is open; import the bundle onto a Profile/Computer C with existing songs via `File ▸ Import Service Bundle…` — confirm only referenced items arrive, existing songs stay untouched, `Replace Library` is hidden for bundles, and the imported Service Plan opens automatically.
- [x] **M33.4-3** Inspect newly saved `media.json`, `settings.library.json`, `song.json`, `presentation.json`, `templates/*.json`, and `playlists/*.json` for in-folder media: confirm entries use portable `"media/<rel>"` (forward slashes), not OS absolute paths.

### M42 — Packages `[manual]`
Windows file: `target/packages/presenting-app-rs-0.1.0-windows-x64-setup.exe`. It uses your real library, the same one as `cargo run`; close that one first.
- [x] **M42-1** Run the setup file to the end. The start menu has `Presenting App RS`; it opens without a console window, with the icon in the taskbar, and with your library. Play a video with sound and look up a Bible verse. Switch the phone remote on: Windows asks for the network once, and the phone opens the page.
- [x] **M42-2** Leave the app open and run the setup file again: it asks you to close the app, and goes on after `Retry`. Settings, library and desktop shortcut are still there.
- [x] **M42-3** `Settings ▸ Apps` of Windows: remove `Presenting App RS`. The library is still there, and React's `presenting-app` still starts.
- [x] **M42-4** On a Windows PC without Rust and FFmpeg: install, choose another library folder on the page `Library folder` (it comes only when the app has no settings yet), then run a short service with a song, a video, the Output on a projector and the phone.
- [ ] **M42-5** On a Mac: open the `.dmg`, drag the app to `Applications`, start it (`Privacy & Security ▸ Open Anyway`), then the same short service. `Cmd` works in the place of `Ctrl`.
- [ ] **M42-6** On Linux: the same with the `.deb` or the `.AppImage`.

### M16 — Bible Text Search & XML Import `[manual]`
- [x] **M16-1** Bible tab: type `shepherd want` and press `Enter`. A list replaces the columns, Psalms 23:1 is at the top and selected. One click selects another verse, a double click presents it, a right-click opens the verse menu, `Back to Chapters` shows its chapter. `John 3:16` and `Enter` still goes to the verse.
- [x] **M16-2** `Import Bible…` with a real Zefania, OSIS or USFX file: the bar moves to 100 % and the window stays usable, then the new Bible is selected with its own book names. Look up, search, present and add a verse to the service.
- [x] **M16-3** Import the same file again, a file cut in half, and a `.xml` that is no Bible: each gives a clear error and the list of Bibles stays as it was. With the library open on another computer (read-only), `Import Bible…` is disabled.

---

## ⬜ Not Built Yet

Updated 2027-01-02. Open problems in what is built are in [KNOWN_ISSUES.md](KNOWN_ISSUES.md).

- **Phase 0 (MVP)**: none (`M0`, `M0.1`, `M0.2` are built; the live preview does the work of the planned dev harness).
- **Phase 1 (MVP)**: none (`M1` to `M6.1` are built; every manual case is ticked).
- **Phase 2 (MVP)**: none (`M7` to `M11`, `M23`, `M23.2` and `M33` are built; every manual case is ticked).
- **Phase 3 (MVP)**: the macOS and Linux half of `M42` (written, never compiled there). `M12` to `M15`, `M18`, `M19`, `M33.4` and the Windows package of `M42` are built; every manual case of them is ticked.
- **Post-MVP (Phases 4–10)**: `M16.1–M17.2` (`M16` is built, every manual case is ticked), `M20–M22`, `M23.1`, `M24–M31`, the rest of `M32` (trim points, speed; the service video player `M32a` is built), `M32.1`, `M33.1–M33.3`, `M34–M41`, `M43–M45` (including `M38.2` OBS/Adobe-style dockable & floating workspace panels).
