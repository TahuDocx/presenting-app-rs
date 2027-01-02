# PHASES.md

Authoritative phase-level contract and **Phase Gate Review** log for **`presenting-app-rs`** (Pre-`M0` + Phases 0–10).
- Stack comparison & Pre-`M0` UI/video selection: [STACK_COMPARISON.md](STACK_COMPARISON.md)
- Detailed milestone specifications: [PLAN.md](PLAN.md)
- Live milestone progress: [STATUS.md](../tracking/STATUS.md)
- Automated & manual verification tracker: [TEST_CASES.md](../tracking/TEST_CASES.md)

---

## Phase Transition Review Checklist

Before starting Phase 0 or transitioning from Phase *N* to Phase *N+1*, pause before writing any code and complete this review with the user:

0. **Manual Check Gatekeep (hard stop before Phase *N+1* review)**:
   - Inspect [TEST_CASES.md](../tracking/TEST_CASES.md) for any unchecked (`- [ ]`) `[manual]` items from Phase *N*.
   - If any remain unchecked, **stop before reviewing Phase *N+1***: list every unchecked `[manual]` item by ID and prompt the user to test and confirm each one. Mark `- [x]` only after the user explicitly confirms each item (unless the user explicitly waives/defers it).
1. **Review the current phase against what was decided**:
   - Audit completed milestones against [PLAN.md](PLAN.md), [STATUS.md](../tracking/STATUS.md), and this document.
   - Verify `[auto]` and `[auto-e2e]` suites in [TEST_CASES.md](../tracking/TEST_CASES.md) are green (`cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`).
   - Account for `[manual]` operator checks and explicitly surface any open items, deviations, or deferred decisions.
2. **Review the next phase**:
   - **Goal**: Confirm what completing the phase unlocks.
   - **What should be done**: Confirm ordered milestones and deliverables.
   - **What needs checking**: Confirm required `[auto]`, `[auto-e2e]`, and `[manual]` verification gates.
   - **Not the main focus**: Confirm explicit boundaries and deferred work that stay out of scope.
3. **Confirm & record**:
   - Log any approved scope/decision updates in the **Phase Review Log** below (and in [PLAN.md](PLAN.md) if milestone specs change) and get user confirmation before coding.

---

## MVP Phases (Pre-`M0` + Phases 0–3)

> **Recommended MVP Build Order:**
> `Pre-M0 Gate` → `M0` → `M0.1` → `M0.2` → `M1` → `M2` → `M3` → `M3.1` → `M4` → `M5` → `M6` → `M6.1` → `M7` → `M9` → `M11` → `M8` → `M8.1` → `M23.2` → `M23` → `M10` → `M33` → `M18` → `M19` → `M12` → `M13` → `M14` → `M15` → `M33.4` → `M42`

### Phase 0 — Foundation, Desktop Chrome & Design System (`M0`, `M0.1`, `M0.2`)

- **Goal:** Establish the Cargo workspace foundation (after locking `crates/ui` and video decode backend in the Pre-`M0` Gate), the one-way `OutputState` → `crates/stage` `wgpu` rendering pipeline (`Preview == Output`), and the complete offline token/font/22-primitive UI kit so feature work never fights platform quirks or ad-hoc styling.
- **What should be done:**
  - **`M0` — Rust Workspace Scaffold & Native Desktop Chrome:** Init Cargo workspace (`core`, `infra`, `services`, `audio`, `stage`, `remote-server`, `ui`, `app`); `crates/infra` (`error`, atomic `json` + `schemaVersion` migrators, two-phase `paths` with allow-listed canonical root checks, `config`, rotating `tracing` logs, `rusqlite` FTS5); single-instance lock; custom dark window chrome & shortcut routing (details in [PLAN.md](PLAN.md)).
  - **`M0.1` — Present-Loop Primitives & State Broadcast Hub:** `OutputState` & `SlideContent` in `crates/core` (`camelCase` JSON parity); `output_state` → `app::state` mirror & one-way secondary-window fan-out; `crates/stage` 1920×1080 `wgpu` stage renderer with per-layer fades keyed on `core::output_diff`.
  - **`M0.2` — Design Tokens, Offline Fonts & 22 UI Primitives:** Sync `../presenting-app/src/renderer/tokens.css` semantic tokens to `crates/ui` theme constants, bundle `.ttf`/`.otf` fonts in `resources/fonts/` and Tabler SVGs in `resources/icons/tabler/`, build & TDD-test all 22 `crates/ui/src/primitives/` controls (incl. dark `ContextMenu` on inputs and `Menubar`), and build dev `#ui` gallery.
- **What needs checking:**
  - `[auto]` JSON migrators, two-phase `DataPaths`, `rusqlite` FTS5 smoke test; `core::output_diff` + D21/D22/D23 + state broadcast tests; unit/widget tests for all 22 UI primitives.
  - `[auto-e2e]` App launches cleanly, second instance focuses first, `F5`/`Ctrl/Cmd+F5`/`Ctrl/Cmd+F` reach app shortcut handler.
  - `[manual]` Custom dark frame + startup log (`M0-1`..`M0-4`); dev harness updates inline `OutputStage` with independent bg/text fades; `#ui` gallery passes dark/light toggle, focus rings, reduced-motion, and right-click checks.
- **Not the main focus:**
  - Real studio workspace panels, content libraries (songs, Bibles, media, playlists), real secondary display windows, or production library persistence. Keep UI scoped to dev harness and `#ui` gallery.

---

### Phase 1 — ProPresenter-Style Control Studio (`M1` → `M6.1`)

- **Goal:** Deliver a usable single-window Control studio where an operator can import/manage songs, Bibles, media (native hardware playback + optional FFmpeg transcode), and service playlists, and drive the inline live preview with keyboard shortcuts and dark context menus.
- **What should be done:**
  - **`M1` — Studio Shell, Integrated Titlebar/Menubar & Panel Architecture:** Match the v2 Control Studio in `../presenting-app/src/renderer/views/control/`; build integrated dark `TitleBar` + `Menubar` and **Workspace Layout v2** `WorkspaceLayout` (full-height top-left `ServicePanel`, Center `SlidesGrid`, Right `PreviewPanel` + compact scrollable Inspector, full-width collapsible `BottomBin` with `Songs · Presentations · Media · Bible · Audio · Templates · Timers` tabs as registered empty panels; no Library panel — `presenting-app` `M9.1` folded in 2026-12-15) with persisted drag-resizable splitters and `PanelRegistry`, plus `settings_state`, `toasts_state`, and `control_state`.
  - **`M2` — Slides Grid, Live Preview, Transport & Context Menus:** `SlidesGrid` (16:9 `OutputStage` thumbnails, slide numbers, group-color headers, `Grid ⇄ List`, Slide Card `ContextMenu`), `core::group_colors` + `sectiontypes.json`, `PreviewPanel` (live canvas context menu, transport, per-layer clears, `Groups` & `Metadata` tabs, `endOfDeckAction`).
  - **`M3` — Songs Library + Lyrics Parser:** `core::lyrics` structured parser (strip inline `[Chord]` on output), `services::storage` (ASCII slugify with `-2`/`-3` collisions, corrupt-entry skip), Bottom Bin `SongsTab`, paste/`.txt` drop import, drag-to-service, Song row `ContextMenu`, per-section type picker.
  - **`M3.1` — New Song + Song Properties Modal:** `New Song` flow + `SongPropertiesModal` (`title / author / ccli / key / tags`), immutable slug on title renames, `confirmOnDelete` guard.
  - **`M4` — Bible Bin (Pre-Built SQLite FTS5 Bibles):** Copy pre-built `kjv.sqlite` + `web.sqlite` from `resources/bibles/` on first run, `services::bible` (translation-driven book tables, `parse_reference`), Bottom Bin `BibleTab` (translation selector, reference bar, Book → Chapter → Verse columns, `versesPerSlide`, superscript `showVerseNumbers`, verse `ContextMenu`).
  - **`M5` — Media Bin, Native Video Decode & Service Playlists:** `services::media` + `infra::media_probe` + `crates/stage` video playback + optional FFmpeg background transcode, `MediaTab` (playlists sidebar, 16:9 thumbnails, scrubbable preview strip, OS drop, `ContextMenu`, `mediaClickBehavior`), `services::playlists` + `ServicePanel` (mixed items, reorder, notes, `reopenLastOnStartup`).
  - **`M6` — Show States, Per-Layer Fade Transitions & Rebindable Keyboard Shortcuts:** `program / logo / black / clear` states (`settings.logo_media`; `Clear` hides only slide text), per-layer fades in `crates/stage` (background layer-over solid-then-remove; text simultaneous cross-dissolve; message/overlay & show-state fades — D25), `shortcuts.json` (multiple bindings per action + Prev/Next `Left/Right` vs `Up/Down` quick preset) + Shortcut Recorder UI, automatic suppression inside inputs/editors.
  - **`M6.1` — Library Organization & Folder Watcher:** Tags, collections/folders, smart filters (`All · Recent · Flagged` + one pill per tag, plus a Collections list; Songs/Presentations only — Media keeps its own collections, Bible has nothing to tag; `Recent` = `lastPresentedAt`), and `infra::watcher` (`notify` debounced recursive `LibraryChanged` reload).
- **What needs checking:**
  - `[auto]` State tests + splitter math (intrinsic min widths) + v2 layout resize/persistence; group-color registry + clear/end-of-deck logic; lyrics parser + slugify + song storage round-trips + stable-slug rename + section-type auto-recognition (EN/ID labels, `sectionTypes` override wins); Bible reference parser + SQLite queries + `verses_to_slides`; media path/codec detection + transcode command builder + playlist CRUD; keymap parser (multi-binding) + input-focus guard + action dispatch + `crates/stage` background layer-over (`0→100%` over solid `100%` outgoing, dropped after solid) and text simultaneous (`0→100%` / `100→0%`) cross-dissolve tests; smart-filter predicates + watcher debounce/dedup.
  - `[auto-e2e]` v2 layout bounding boxes (Bottom Bin edge-to-edge, Service Panel top-left).
  - `[manual]` ProPresenter shell matching v2 frames at `1440×900` and `1280×720`, menubar accelerators, collapsible bottom bin, forced error toast; click-to-live + dark context menus across slides/preview/songs/verses/media/playlists; paste & `.txt` song import + section-type recoloring; song create/edit/rename/delete; instant KJV/WEB lookup; `.mov`/HEVC playback behind lyrics; service playlist build/save/reopen; show states, smooth distinct background & lyric fades with no black dip, & shortcut input-focus guard; live reload on external `lyrics.txt` edits.
- **Not the main focus:**
  - Real Audience/Stage/Confidence monitor windows (Phase 2), visual Template or Rich Slide editors (Phase 2), full-text SQLite library search (`M15`, Phase 3), Bible XML import/FTS search (Phase 4), live output video trim/transport (Phase 7), or dockable/floating panels (`M38.2`, Phase 8).

---

### Phase 2 — Multi-Window Outputs, Layout & Rich Slide Editor (`M7` → `M11`, plus `M23.2`, `M23`, `M33`)

- **Goal:** Upgrade the studio into a multi-window live presentation system with real Audience, Stage, and Confidence displays, visual Template & Rich Slide editing, generic sermon/announcement decks, full Settings, and crash-safe Undo/Redo + Backup reliability.
- **What should be done:**
  - **`M7` — Real Audience Output Window & Monitor Routing:** Spawn/close frameless fullscreen `output-1` on secondary display (or movable 16:9 window on single-monitor setups), `settings.output_monitor`, `settings.initial_output` (`black` or `logo`).
  - **`M9` — Template Layout Model & Edit Mode:** TopBar `Edit` mode (`EditMode`) 16:9 interactive canvas (drag-move, 8-handle resize, snapping guides, `ElementProps`), text auto-shrink (`core::autofit` down to `autoShrinkMinPt`), `safeAreaPct`, `TemplatesTab` CRUD + per-content-type defaults (`song`, `scripture`, `presentation`, `mediaText`).
  - **`M11` — Quick-Edit, Song Arrangements, Settings Modal & Library Lock:** `serialize_lyrics` round-trip, `QuickEditModal`, visual Song Arrangement chip editor, `copyright` element, bundled + system Font Picker, tabbed Settings Modal (machine vs portable JSON split), advisory `library.lock` (read-only fallback + stale-lock override), per-slide song backgrounds (`slideBackgrounds`, drag a Media card onto a slide; D22 decides slide vs played media — D27), Presenter Clicker Rejection tier 1 (`Settings ▸ Presenter Clicker` toggle + Detect, ignored everywhere while on, conflict warning, "Clicker ignored" indicator — D26).
  - **`M8` — Stage Display Window:** `StageView` (`current`, `next`, `clock`, `countdown`, `timer`, `message`, `text`), OS-locale 12h/24h clock formatting, `settings.cross_item_next`.
  - **`M8.1` — Confidence Display Window:** `ConfidenceView` musician display (`confidencelayouts/*.json`, large current/next lyrics + section badge).
  - **`M23.2` — Generic Presentations & Quick Text Slide *(Pulled into MVP; ahead of `M23` so the Rich Slide Editor persists to real `presentation.json` decks)*:** `services::presentations` (`presentations/<slug>/presentation.json`), `PresentationsTab`, Song `"Convert to Presentation…"`, `QuickSlideBar` (instant live slide + optional "Save as Presentation"; `Ctrl/Cmd+Shift+T`).
  - **`M23` — Rich Slide Editor *(Pulled into MVP)*:** `SlideEditor` per-slide elements (`content | text | shape | image | media | timer | copyright`), z-order layers + right-click layer menu, custom fills/strokes/shadows/radii, per-slide overrides + reset to template, live edits commit on re-select.
  - **`M10` — Stage Layout Editor & Countdown Engine:** TopBar `Stage` mode and the built-in timer rows (anchor-timestamp `OutputState.timers`; details in [PLAN.md](PLAN.md)).
  - **`M33` — Reliability *(Pulled into MVP)*:** `history_state` bounded Undo/Redo stack (incl. all Service Plan mutations: add, remove, reorder, duplicate, note edit, rename), debounced Autosave (`autosaveIntervalMs`), `services::backup` rotating close-backups (text/JSON only, `backupKeepN`) + manual Backup/Restore, and `session.recovery.json` crash recovery.
- **What needs checking:**
  - `[auto]` Locale clock formatter + cross-item `next_preview` builder; fractional geometry math + auto-shrink binary search + template migration; per-slide override merge + z-order operations; presentation CRUD + slug stability + quick-slide `OutputState` builder; countdown/timer state machine & zero-hold math; `parse → serialize → parse` round-trip + arrangement expansion + lockfile state machine; undo/redo command stack + backup rotation keep-N + crash-recovery detection.
  - `[auto-e2e]` Toggling Output spawns second window receiving `OutputState`.
  - `[manual]` Fullscreen Output/Stage/Confidence on monitors; pixel-identical Template & Rich Slide output; sermon deck + ad-hoc Quick Text Slide mid-service; Stage layout rearrangement + target-time/duration countdowns; quick-edit, arrangement reorder, relocate `libraryFolder`, read-only prompt when locked; 10-step undo/redo, force-kill crash recovery, and backup/restore.
- **Not the main focus:**
  - Multi-screen Audience Outputs with per-screen looks (`M12`, Phase 3), Audience Countdown/Ticker overlays (`M13`–`M14`, Phase 3), Confidence Layout Editor (`M23.1`, Phase 6), speaker notes / auto-advance (`M24`/`M24.1`, Phase 6), chords/transpose (`M25`, Phase 6), or Preview→Take / Freeze modes (`M33.2`–`M33.3`, Phase 7).

---

### Phase 3 — Wireless Remote, Multi-Screen, Overlays, Search, Transfer & Cross-Platform MVP Sign-Off (`M18`–`M19`, `M12` → `M15`, `M33.4`, `M42`)

- **Goal:** Complete remaining MVP features (LAN phone remote first, multi-screen outputs, audience overlays, instant FTS5 search, seamless cross-machine library & service transfer) and verify/package native installers across Windows, macOS, and Linux.
- **What should be done:**
  - **`M18` — Wireless Server & PIN-Gated Remote *(Pulled into MVP; first in Phase 3)*:** `crates/remote-server` LAN-bound plaintext HTTP + WebSocket server (trust boundary; `settings.remote.port`, default off), 4–8 digit PIN auth + session token + brute-force lockout, LAN URL + QR code modal/popover in Control, `remote-web/` SPA basics (next/prev, show states, layer clears).
  - **`M19` — Remote Library/Playlist Browse, Add & Overlay Control *(Pulled into MVP; second in Phase 3)*:** Extend `remote-web/` SPA with tabs `Control | Service | Song | Bible` under the always-visible monitor, transport, and sections: service playlist browse/trigger (tap = go live), add Song / Bible passage after the live item, song + Bible search *(FTS5 in `M15`)*, countdown control *(ticker in `M14`)*. Presentations not on the phone; layout follows the implemented remote in `../presenting-app/src/remote/`.
  - **`M12` — Multi-Screen Audience Outputs:** Spawn independent `output-1`, `output-2`, … windows with per-screen Settings overrides (`templateId`, `background`, `enabled`, `safeAreaPct`; `translation` slot ready for `M26`).
  - **`M13` — Global Countdown Overlay:** Top-most countdown overlay across Audience Outputs (`OutputState.timers` entries with `show_on_output: true`), hold/blink `00:00` + optional `endMessage`.
  - **`M14` — Running-Message Ticker:** `TickerPanel` + `messages.json` saved presets; 60fps `wgpu` marquee or static banner (top/bottom, configurable speed/style) + remote ticker control hook.
  - **`M15` — Instant Full-Text Search (SQLite FTS5) *(Pulled into MVP)*:** `services::search` (`library.sqlite` FTS5 index over Songs & Presentations with case/diacritic folding, incremental update, startup check, `Rebuild Search Index`, + remote FTS5 search upgrade), `/` or `Ctrl/Cmd+F` search focus.
  - **`M33.4` — Portable Machine Transfer & Service Bundles *(added 2026-12-14)*:** library-relative media paths for cross-OS cloud-sync safety, Full Library Transfer `.zip` (auto-bundled referenced media + optional custom Bibles, path/URL remapping, never touches target `settings.machine.json`, merge/overwrite/replace conflict preview), and Single Service Bundle export/import (D28).
  - **`M42` — Cross-Platform MVP Pass & Packaging *(Pulled into MVP)*:** Native packaging (`cargo-packager` / NSIS / Universal `.dmg` / `AppImage`/`.deb`) + GitHub Actions CI matrix across Windows, macOS, and Linux.
- **What needs checking:**
  - `[auto]` Per-screen state resolution; overlay transition & hold-at-zero state tests; saved-messages CRUD + ticker diffing; FTS5 diacritic/case folding + ranking + incremental reindex; PIN auth, token expiry, lockout rate-limiter, and subnet binding; remote WS → `control_state` action routing (incl. add-song / add-passage); cross-OS relative path remapping, merge/overwrite/replace transfer logic & single-service dependency closure; platform shortcut/path helpers.
  - `[auto-e2e]` 2 output windows receive synchronized content with distinct templates; headless WS/HTTP remote client drives Control → Output and adds a song and a passage; export Full Transfer & Single Service Bundle from profile A and import cleanly into profile B with zero `missingOnDisk`.
  - `[manual]` Projector + livestream lower-third simultaneously; countdown overlay synced with Stage; 60fps marquee over live video; sub-50ms search across 1,000+ items; scan QR on phone + enter PIN + run full service over Wi-Fi; transfer a full library and a single service bundle from Computer A to Computer B with zero relinking; install & verify packaged builds on Windows, macOS, and Linux.
- **Not the main focus:**
  - Urgent/nursery alerts or lower-third props (`M28`–`M29`), Bible FTS text search/XML import (`M16`), internet/cloud remote access (remote stays LAN-only), auto-update (`M43`), or post-MVP broadcast/workspace features.

---

## Post-MVP Phases (Phases 4–10)

### Phase 4 — Extended Bible & Theme Ecosystem (`M16`, `M16.1`, `M17.1`, `M17.2`)

- **Goal:** Deepen scripture workflows, reusable global theming, and large-library maintenance.
- **What should be done:** Bible FTS5 text search & Zefania/OSIS/USFX XML import (`M16`); parallel translations, reading plans/verse-of-day, search history, red-letter styling (`M16.1`); global `themes/*.json` cascading inheritance (`M17.1`); duplicate song detection/merge, multi-select bulk tag/edit, usage stats (`M17.2`).
- **What needs checking:** `[auto]` XML parsers, Bible FTS query ranking, theme cascade/inheritance resolution, duplicate detection heuristics; `[manual]` import custom Bible XML, side-by-side translations, update theme token cascading across templates, bulk-tag and merge duplicates.
- **Not the main focus:** Online Bible catalog downloads (Phase 9) or song format imports like OpenLyrics/ProPresenter (Phase 6).

---

### Phase 5 — Live Capture, Full Audio & Shortcut Polish (`M20`, `M21`, `M22`)

- **Goal:** Upgrade live AV production with camera/HDMI feeds, full multi-track audio playback, and pro shortcut management.
- **What should be done:** Webcam/HDMI live video capture backgrounds via `nokhwa` / GStreamer (`M20`); full `AudioTab` queue with `crates/audio` gain-ramp fades/crossfades, loop/shuffle, cue points (`M21`); shortcut conflict detection, categories, import/export keymaps, reset (`M22`).
- **What needs checking:** `[auto]` Audio queue/fade state machine, shortcut conflict detector & keymap serialization; `[manual]` live camera behind lyrics without bogging down Control preview, smooth crossfade audio transitions, resolve/export custom keymaps.
- **Not the main focus:** Desktop/window capture or web URL layers (`M37`), NDI/audio-device routing (`M34`/`M34.1`), or video trim controls (`M32`).

---

### Phase 6 — Musician & Bilingual Pro Features + Legacy Imports (`M23.1`, `M24`, `M24.1`, `M25`, `M26`, `M27`, `M27.1`)

- **Goal:** Serve worship teams (chords/transpose/confidence layout), speakers (notes/auto-advance), bilingual congregations, and churches migrating from legacy apps.
- **What should be done:** Confidence Layout Editor (`M23.1`); per-slide speaker notes (`M24`); timed/auto-advance `dwellMs` sequences (`M24.1`); ChordPro `[G]` rendering on Stage/Confidence + key/semitone transpose & capo (`M25`); multi-translation lyrics per-screen & stacked bilingual (`M26`); open imports (`M27`: OpenLyrics, OpenSong, OpenLP XML, PPTX text, bulk `.txt`) and best-effort proprietary imports (`M27.1`: ProPresenter `.pro`/`.pro6`, EasyWorship).
- **What needs checking:** `[auto]` Chord parser & transpose math, multi-translation slide builder, dwell timer scheduler, format importer parsers; `[manual]` musician Confidence screen with live-transposed chords (never leaking to Audience), dual-language service across 2 screens, real-world church library import.
- **Not the main focus:** CCLI usage reporting (`M38`) or online SongSelect fetch (`M40`).

---

### Phase 7 — Broadcast Overlays, Geometry, Backgrounds & Show Control Extras (`M28`–`M32.1`, `M33.1`–`M33.3`)

- **Goal:** Add broadcast-grade overlays, projection mapping/warping, live video transport, procedural backgrounds, and advanced operator safety controls.
- **What should be done:** Urgent/Nursery Alerts (`M28`); Lower-Thirds/Props (`M29`); Pre-Service Announcement Loop (`M30`); Output Geometry/spanning/keystone/edge mask/color/rotation in `crates/stage` (`M31`); live video play/pause/seek & in/out trim (`M32`); solid/gradient/animated WGSL motion backgrounds (`M32.1`); playlist section headers & print/PDF export & service templates (`M33.1`); optional Preview → Take mode (`M33.2`); Freeze audience frame (`M33.3`).
- **What needs checking:** `[auto]` Alert auto-dismiss & prop toggle state, geometry transform math, trim-point bounds, Preview→Take bus & Freeze state isolation; `[manual]` nursery alert over ticker, keystone-align projector, scrub/trim live video, freeze audience while prepping next song, print setlist PDF.
- **Not the main focus:** Full non-linear timeline video editing (explicit non-goal), hardware triggers, or NDI streaming (Phase 8).

---

### Phase 8 — Broadcast I/O, Hardware Triggers & Dockable Studio Workspace (`M34`–`M38.2`)

- **Goal:** Integrate with broadcast/FOH ecosystems (NDI, OBS, MIDI, OSC, Stream Deck) via native `crates/io` and upgrade `WorkspaceLayout` (via `PanelRegistry`) to full Adobe/OBS/VS Code dockable & floating panels.
- **What should be done:** Native NDI output (`M34`); OBS recording workflow & OS audio device routing (`M34.1`); bi-directional `midir` MIDI & `rosc` OSC triggers (`M35`); local HTTP/WS Presentation API + Stream Deck (`M36`/`M36.1`); OS screen/window capture & optional Web/URL backgrounds (`M37`, caveat in [PLAN.md](PLAN.md)); Operator Profiles & CCLI reporting (`M38`); dockable split-tree, tab groups, and floating OS panel windows + workspace presets (`M38.2`).
- **What needs checking:** `[auto]` MIDI/OSC mapping dispatch, HTTP/WS API routes, CCLI log aggregation, dock-tree split/merge/serialize/restore state tests; `[manual]` capture Output in OBS via NDI, trigger slides from MIDI/Stream Deck, tear off Media Bin onto second monitor and switch workspace presets.
- **Not the main focus:** DMX lighting control (explicit non-goal) or cloud integrations (Phase 9).

---

### Phase 9 — Optional Online Integrations (`M39`, `M40`, `M41`)

- **Goal:** Provide convenient opt-in cloud imports while guaranteeing the core app remains 100% offline-capable.
- **What should be done:** Planning Center Online service order import (`M39`); SongSelect/CCLI online song import (`M40`); stock media search & download into `mediaFolder` (`M41`).
- **What needs checking:** `[auto]` API response parsers, offline-graceful error handling, local import mapping; `[manual]` import a live Planning Center plan, download SongSelect lyrics & stock video, then disconnect network and run the service offline.
- **Not the main focus:** Mandatory accounts, cloud-hosted libraries, telemetry, or online-only playback.

---

### Phase 10 — Release Engineering, Localization & Accessibility Polish (`M43`, `M44`, `M45`)

- **Goal:** Make public distribution seamless, trusted, accessible, and localized worldwide.
- **What should be done:** Offline-safe opt-in updater + code signing/notarization across Windows, macOS, and Linux (`M43`); full UI i18n localization, high-contrast theme, and performance audit (`M44`); community Bible importers for Beblia XML (`<bible><testament><book number>` with localized English + Indonesian `Kejadian`–`Wahyu` book tables) and OpenLP `.sqlite` packages into `bibles/*.sqlite` (`M45`; Indonesian Bibles strictly user-imported, never bundled).
- **What needs checking:** `[auto]` i18n key completeness & fallback tests, updater offline-safe guard, Beblia XML & OpenLP `.sqlite` importer tests (`M45`); `[manual]` signed installer update flow across Win/Mac/Linux, live UI language switching, high-contrast legibility check, large-library frame-rate/memory audit, import user-supplied Beblia XML & OpenLP `.sqlite` Indonesian Bibles.
- **Not the main focus:** New major presentation features — strictly hardening, distribution, accessibility, and performance.

---

## Explicit Non-Goals Across All Phases

- DMX / stage-lighting console control.
- Full timeline non-linear video editing (only in/out trim + transport in `M32`).
- Independent per-screen slide content (all Audience Outputs share synchronized `SlideContent` via `OutputState`, differing only in template/background/geometry/translation).
- Mandatory cloud accounts or telemetry — every core workflow works 100% offline forever.

---

## Deferred Decisions (Open Questions)

### Presenter Pointer Rejection (Toggleable in Settings)

- **Requested behavior:** a Settings toggle so a connected wireless presenter pointer / clicker cannot advance or control the app.
- **Technical constraints:**
  - Wireless clickers (Logitech, Ugreen, Baseus, generic 2.4 GHz USB/BT) enumerate as standard USB HID keyboards (`PageUp`/`PageDown`, `ArrowLeft`/`ArrowRight`, `B`/`.`, `F5`/`Esc`, sometimes HID mouse).
  - Toolkit key events (`winit` / UI crate) cannot tell which physical device sent a key when clicker and keyboard share keys (`ArrowLeft`/`ArrowRight`/`Space`).
  - True per-device isolation needs OS raw input: **Windows** `WM_INPUT` (no admin), **macOS** `IOHIDManager` (Input Monitoring permission), **Linux** `evdev` (input-group access). In rs this is a native `crates/io` module, not an addon.
- **Resolved 2026-12-11 in `presenting-app` (operator, Phase 2 Gate Review), carried to rs (D26):** the device is a laser-pointer clicker held by the speaker; the problem is the speaker pressing Next and changing the song; unplugging the dongle is unreliable.
  1. **Two-tier:** tier 1 in `M11` (key-level toggle + Detect step, keys ignored everywhere while enabled, conflict warning against `shortcuts.json`, "Clicker ignored" indicator); tier 2 in Phase 8 `M35.1` (native per-device rejection).
  2. **Scope:** always ignore while enabled — no per-content exceptions.
  3. **Keymap change:** default countdown keys moved from `F5` / `Shift+F5` to `Ctrl/Cmd+F5` / `Ctrl/Cmd+Shift+F5`, so a clicker's "start slideshow" button never starts or resets the countdown, even with rejection off.
  4. Mouse/touch suppression: not part of the requirement.

### AI Integration Surface: CLI and/or MCP Server *(Open — logged 2026-12-12 in `presenting-app`)*

- **Requested behavior:** a local **CLI** and/or **MCP (Model Context Protocol) server** so external AI tools (Claude, Codex, Cursor, local Ollama/LM Studio agents) can connect to the app.
- **Technical constraints & trade-offs:**
  - **Offline-first & model-agnostic:** core app stays 100% offline with zero bundled LLM SDK, API keys, or cloud dependency; a local CLI/MCP lets users bring local or cloud AI clients.
  - **Why canonical disk files + the `M6.1` watcher are not enough:** direct file edits bypass `schemaVersion` migrators, slug collision rules, `library.lock`, FTS5 index updates (`M15`), Bible lookups (`M4`), and `history_state` Undo/Redo (`M33`), and cannot read or control live `OutputState`.
  - **Single-instance lock (`M0`) & shared core:** a second GUI instance cannot act as a CLI. CLI and MCP should be thin adapters over **one** boundary: the running app's loopback-only (`127.0.0.1`) `M36` HTTP/WS API (token-authenticated, mutations routed through Control's one-way flow), optionally calling `crates/services` headless when the app is closed. Unlike Electron, rs has no ABI problem here: a separate `presenting-cli` binary can link `crates/services` + `rusqlite` directly.
  - **Live-service safety:** unconstrained AI actions during a service (advancing slides, Black/Clear, mutating decks) can disrupt projection; permission boundaries are critical.
- **Open questions to resolve before scheduling:**
  1. **Surface:** CLI only (`presenting-cli`), MCP only (stdio / loopback HTTP), or both from one binary (`presenting-cli` + `presenting-cli mcp`, mirroring `figcraft-cli`)?
  2. **Capability & safety tiers:** prep-only by default (search/create/format songs, presentations, templates, playlists, Bible lookups) vs opt-in live control (transport, show states, countdowns, tickers)? Should live mutations need a Settings toggle and honor `Lock Output`?
  3. **Runtime mode:** running-app bridge only (over `M36`) vs also headless library operations when the GUI is closed (respecting `library.lock`)?
  4. **Target milestone:** Phase 8 right after `M36` (candidate `M36.2`) or a read/prep-only CLI/MCP earlier post-MVP?
- **Status:** Open (not scheduled; MVP Phases 0–3 unchanged).

---

## Phase Review Log

| Phase | Status | Decisions / Notes |
|---|---|---|
| Pre-`M0` (Stack Decision) | UI locked (2026-12-15) | Operator chose **Slint 1.19.1 (`renderer-skia` + `unstable-wgpu-30`, `backend-winit`)** for `crates/ui`; spike verified build + real window + headless `i-slint-backend-testing` on Windows/MSVC. Video decode backend (`gstreamer-rs` vs `ffmpeg-next`) deferred to `M5` (unused before then). |
| Phase 0 (`M0`–`M0.2`) | In progress (2026-12-15) | Operator asked to start coding with haiku subagents, stopping at a verified milestone. Run scope: `M0` + `M0.1` pure logic ([PLAN-m0.md](../tracking/PLAN-m0.md)); `M0.1` `wgpu` stage rendering and `M0.2` follow later. |
| Phase 1 (`M1`–`M6.1`) | Not started | — |
| Phase 2 (`M7`–`M11`, `M23.2`, `M23`, `M33`) | Not started | Scope/order ported 2026-12-15 from `presenting-app` (closed there 2026-12-14); its `M9.1` Workspace Layout v2 folded into rs `M1` (user decision 2026-12-15). |
| Phase 3 (`M18`–`M19`, `M12`–`M15`, `M33.4`, `M42`) | Not started | Scope/order ported 2026-12-15 from `presenting-app` (approved there 2026-12-14). |
| Phase 4 (`M16`–`M17.2`) | In progress (2027-01-02) | User asked for `M16` and chose to defer the Phase 3 gate: `M12`, `M42` and the manual checks `M33.4-1`..`M33.4-3` stay open (`M10-4`, `M10-5` were already checked by the user on 2026-12-29). Only `M16` is built; `M16.1`, `M17.1`, `M17.2` are not started. |
| Phase 5 (`M20`–`M22`) | Not started | — |
| Phase 6 (`M23.1`–`M27.1`) | Not started | — |
| Phase 7 (`M28`–`M33.3`) | Not started | — |
| Phase 8 (`M34`–`M38.2`) | Not started | — |
| Phase 9 (`M39`–`M41`) | Not started | — |
| Phase 10 (`M43`–`M45`) | Not started | — |
