# Open-Source Church Presentation App (Rust Native Edition) — Full Pro Superset Build Plan

## Context

This plan adapts **`presenting-app`** into **`presenting-app-rs`** — an **open-source (`GPL-3.0`), 100% offline-first, cross-platform, native Rust** church presentation studio in the class of **ProPresenter 7, EasyWorship, and FreeShow**, maintaining 100% disk-format compatibility (`songs/`, `presentations/`, `playlists/`, `templates/`, `settings.*.json`) with `presenting-app`.

### Key Architectural Shifts (`presenting-app` → `presenting-app-rs`)

| Area | `presenting-app` (Electron/TS) | `presenting-app-rs` (Native Rust) |
|---|---|---|
| **Runtime & Shell** | Bundled Chromium + Node.js (`electron-vite`) | **Native OS windows + shared `wgpu` 1920×1080 Stage Compositor**; zero WebView or Chromium runtime (`~50–120 MB` RSS, sub-second cold start) |
| **Language & UI** | TypeScript + React 19 + Radix UI + Zustand | **100% Rust Cargo workspace** (`core` → `infra` → `services`/`stage`/`audio` → `ui` → `app`); **`crates/ui` toolkit TBD** at Pre-`M0` Gate ([STACK_COMPARISON.md](STACK_COMPARISON.md)) |
| **OS target** | Cross-platform Win/Mac/Linux in MVP | **Cross-platform in MVP** (built Windows-first, verified & packaged natively for **Windows, macOS, and Linux** in `M42`) |
| **Desktop UX & menus** | Lockdown over Chromium + portaled React menus | **Native custom dark studio chrome** (integrated dark titlebar + menubar, **dark FigCraft-token context menus everywhere** incl. inputs, zero accidental chrome text selection, zero web-shell quirks) |
| **Design source of truth** | Offline `design/presenting-app.figcraft` + `tokens.css` | **Offline `design/presenting-app.figcraft`** synced via `figcraft-cli` / MCP into a generated **Rust/UI theme module** |
| **Workspace layout** | ProPresenter 7 studio layout (`M1`) → dockable (`M38.2`) | **Same ProPresenter 7 studio layout (`M1`) → dockable & floating OS panels (`M38.2`)** via `PanelRegistry` |
| **Media & FFmpeg** | Chromium `<video>` + mandatory `ffmpeg-static` transcode for MOV/HEVC | **Native hardware-accelerated video → `wgpu::Texture`** (`gstreamer-rs` or `ffmpeg-next`, locked at Pre-`M0` Gate) + optional background FFmpeg transcode (`M5`) for ultra-heavy ProRes/camera clips |
| **Fonts & Bibles** | `.woff2` font suite + `better-sqlite3` under Electron ABI | **Bundled `.ttf`/`.otf` presentation font suite** + **`rusqlite` (`bundled` SQLite + FTS5)** with zero ABI mismatch + pre-built `kjv.sqlite` / `web.sqlite` |
| **Broadcast I/O (`M34`–`M35`)** | Deferred `napi-rs` Rust addons inside Node | **First-class native Rust** (`crates/io`: NDI SDK FFI, `midir`, `rosc`) and native GPU stage shaders (`M31` keystone, `M32.1` motion) |
| **`M37` Web/URL layer** | Native Chromium iframe/webviews | **Caveat**: requires optional embedded WebView (`wry` / CEF) or stays deferred/omitted in pure-native builds |

---

## Pre-`M0` Decision Gate (Mandatory Before Coding `M0`)

Before scaffolding `Cargo.toml` or `crates/*`:
1. Lock **`crates/ui` toolkit** from [STACK_COMPARISON.md](STACK_COMPARISON.md) (**Slint `wgpu`+Skia** recommended, **Iced `wgpu`**, or **GPUI + `gpui-component`**).
2. Lock **`crates/stage` video decode backend** (**`gstreamer-rs`** or **`ffmpeg-next`**).

---

## Tech Decisions

- **Stage Compositor (`crates/stage`)**: **Shared `wgpu` 1920×1080 fractional `(0..1)` stage renderer** scaling cleanly to fit each monitor (letterboxing non-16:9 aspects). Control's inline preview, slide grid thumbnails, and Audience `output-N` windows all render through the exact same compositor (**Preview == Output**; `is_thumbnail: true` renders a static poster frame with no background decode loop, and `mute_media` defaults to `true`).
- **Workspace Architecture**: **100% Rust** across `crates/core` (Rank 0 pure domain/contracts/migrators/lyrics/diff), `crates/infra` (Rank 1 OS paths, atomic JSON, `rusqlite` FTS5, `tracing` logs, `notify` watcher), `crates/services` (Rank 2 library/Bible/media/search/backup CRUD), `crates/audio` (Rank 2 Control-only audio engine), `crates/stage` (Rank 2 `wgpu` compositor), `crates/io` (Rank 2 Phase 8 NDI/MIDI/OSC), `crates/remote-server` (Rank 3 `axum` HTTP+WS server + QR), `crates/ui` (Rank 3 22 primitives + `PanelRegistry` panels + views), and `crates/app` (Rank 4 binary root). Zero cross-language struct drift; `#[serde(rename_all = "camelCase")]` preserves 100% JSON/WS compatibility with `presenting-app`.
- **Design System**: **FigCraft** (`figcraft-cli` on `PATH`, or `.tools/figcraft-cli.exe`, gitignored; one-line install note in `README.md`). Authoritative design lives offline in **`design/presenting-app.figcraft`** (4,309 nodes, 152 variables, 22 component sets), inspected via `figcraft-cli` / `figcraft-cli mcp` and synced 1:1 to `crates/ui` theme tokens.
- **Database & Search**: **`rusqlite`** (`bundled` SQLite + FTS5) over songs, presentations, and Bibles with case- and accent-insensitive folding (`kasih` matches `Kasih`/`kásih`) via `tokenize = 'unicode61 remove_diacritics 2'` and NFC-normalized queries in Rust (`unicode-normalization`), requiring zero custom SQLite C/Rust functions. Lyrics `.txt` and presentation `.json` remain canonical; `library.sqlite` is a rebuildable index.
- **Fonts (`resources/fonts/`)**: **Bundle a complete offline `.ttf`/`.otf` presentation font suite**:
  - **Inter** (Control UI + clean sans body)
  - **Noto Sans** (broad international script fallback)
  - **Lora** & **Playfair Display** (scripture & classic serif display)
  - **Montserrat** & **Bebas Neue** (modern worship titles & condensed headers)
  - **JetBrains Mono** (tabular numerals for Stage/Confidence clocks, countdowns, and chord charts)
  - Installed **system fonts** are enumerated via `fontdb` / OS APIs on Win/Mac/Linux and offered in the font picker. Missing template fonts fall back to **Inter** with a non-blocking toast warning.
- **Icons (`resources/icons/tabler/`)**: Bundled **Tabler Icons** (MIT) SVGs rendered crisp at `16px`, `20px`, and `24px`.
- **Storage formats (100% compatible with `presenting-app`)**:
  - **Songs**: `songs/<slug>/lyrics.txt` (section-tagged, optional inline `[Chord]` markers) + `song.json` (metadata). `<slug>` = ASCII-transliterated (fold diacritics), lowercase, `-`-joined, collisions `-2`, `-3`; stays stable when the display title in `song.json` is edited.
  - **Presentations (`M23.2`, MVP)**: `presentations/<slug>/presentation.json` (free rich/text slide decks for sermons, announcements, and liturgy; same slug rules).
  - **Templates & themes**: `templates/*.json`, `themes/*.json`.
  - **Stage & confidence layouts**: `stagelayouts/*.json`, `confidencelayouts/*.json`.
  - **Playlists**: `playlists/*.json`. Settings/profiles/shortcuts/messages/triggers/`sectiontypes`: `*.json`.
  - **Bibles**: pre-built `bibles/kjv.sqlite` + `bibles/web.sqlite` copied from `resources/bibles/` on first run (already indexed with FTS5); user XML-importable (Zefania/OSIS/USFX).
  - **Index & lock**: `library.sqlite` (rebuildable FTS5 index) + advisory `library.lock` while open (shared-library concurrency guard).
  - **Library location**: defaults to OS app-data dir; `settings.library_folder` relocates the portable root (USB/Dropbox/NAS).
  - **Schema versioning**: every JSON file carries `schemaVersion`; ordered pure **migrators** (`crates/core/src/migrate.rs`) upgrade older files on read. Newer/unknown versions open read-only with a toast warning rather than corrupting data.
  - **Settings split (machine vs portable)**:
    - **Machine-specific** (`<appData>/settings.machine.json`): `libraryFolder`, `outputMonitor`, `stageMonitor`, `confidenceMonitor`, `screens`, `remote` (`enabled`, `port`), `pinLength`, `safeAreaPct`, window bounds/workspace state.
    - **Portable** (`<libraryFolder>/settings.library.json`): `theme`, `accent`, `mediaFolder`, `logoMedia`, `defaultTemplates`, `maxLinesPerSlide` (default `2`, `Settings ▸ General`), `defaultSongEmptySlide` (`"start"` default | `"none"` | `"end"` | `"both"`; inserts a blank slide per song in the deck builder; `Settings ▸ General` and `Inspector ▸ Metadata`), `clickerRejection` (`{ "enabled", "keys": [...] }` — D26), `endOfDeckAction`, `initialOutput`, `crossItemNext`, `defaultTransition`, `versesPerSlide`, `showVerseNumbers`, `backgroundDefaults`, `autosaveIntervalMs`, `backupKeepN`, `confirmOnDelete`, `reopenLastOnStartup`, `autoShrinkMinPt`, `mediaClickBehavior`, `backgroundPriority` (`"slide"` default | `"media"` — D22), `emptyBackground` (`{ "mode": "black" }` default | `{ "mode": "logo" }` | `{ "mode": "media", "media": ... }` — D23).

---

## Native Desktop Experience & Context-Menu Architecture

A core requirement of `presenting-app-rs` is that **it must feel like a native broadcast/studio instrument (ProPresenter / OBS / DaVinci Resolve), never like a wrapped website or raw developer utility**:

1. **Integrated Dark Titlebar + Menubar (`M0`/`M1`)**:
   - Custom frameless / inset-traffic-light window chrome on Windows, macOS, and Linux hosting the app icon, **`File · Edit · View · Presentation · Window · Help` Menubar** (full Alt/Arrow accelerator navigation), `Show | Edit | Stage` mode switcher, live screen toggles, and native-feel window controls.
2. **Input, Chrome & Path Hardening (`M0`)**:
   - Non-selectable UI chrome labels (text selection strictly scoped to text inputs and editors); zero accidental page reloads or generic OS edit popups; `Ctrl/Cmd+F5` (Countdown Start/Pause; `Ctrl/Cmd+Shift+F5` Reset) and `Ctrl/Cmd+F` (Library Search) wired directly into the app shortcut router. Countdown moved off bare `F5`/`Shift+F5` on 2026-12-11 because presenter clickers send `F5` from their "start slideshow" button (D2); bare `F5` reaches the router but binds nothing by default.
   - Local media loads strictly from allow-listed canonicalized paths (library + configured `mediaFolder`, preventing path traversal outside permitted roots).
3. **Dark FigCraft-Token Context Menus Everywhere (`M0.2`/`M1`)**:
   - Rendered in a top-most overlay layer (`bg/elevated`, `border/default`, `radius/md` `6px`, `shadow/lg`), supporting icons, shortcut hints, nested submenus (`▸`), check/radio items, danger styling, and automatic viewport collision flipping (never clipped by scroll panes).
   - **Mandatory Surface Matrix**:
     - **Slide Card (Slides Grid)**: `Present Live` · `Quick Edit Lyrics…` · `Open in Slide Editor` · `Section Type ▸` · `Insert Slide Before/After` · `Duplicate Slide` · `Copy / Paste Slide` · `Clear Slide Text` (clears `content`) · `Delete Slide`.
     - **Song / Presentation Row (`Songs` / `Presentations` tabs)**: `Present` · `Add to Service` · `Edit Properties…` · `Open in Editor` · `Duplicate` · `Tags ▸` · `Reveal in File Manager` · `Delete…`.
     - **Bible Verse Row**: `Present Verse(s)` · `Add to Service` · `Copy Reference & Text` · `Verses per Slide ▸`.
     - **Media Item (Media Bin)**: `Set as Background` · `Play Audio` · `Add to Service` · `Transcode to MP4…` · `Copy into Media Folder` · `Reveal in File Manager` · `Remove from Library`.
     - **Service / Playlist Item**: `Present` · `Edit Note…` · `Move Up / Move Down` · `Duplicate Item` · `Remove from Service`.
     - **Live Preview / Stage Canvas**: `Show State ▸ (Program / Black / Clear / Logo)` · `Clear Layer ▸ (Background / Slide / Message / Overlays / Audio / All)` (UI "Slide" = code layer `content`) · `Lock Output` · `Choose Monitor ▸`.
     - **All Text Inputs & Textareas**: Custom dark context menu (`Undo · Redo · Cut · Copy · Paste · Paste as Plain Text · Select All`) wired directly to editor/clipboard actions.

---

## Full Pro Feature Catalog

Tags: **[Core / MVP]** (included in the first release cut), **[Deferred]** (post-MVP phases), **[Online/Late]** (Phase 9 optional cloud add-ons — core app stays 100% offline).

### A. Library & Content Management
- **[Core / MVP]** Referenced library of **songs / presentations / Bibles / media / templates / playlists** (no unwanted duplicate copies); items referenced by slug/id/ref.
- **[Core / MVP]** Tags + folders/collections per content type (`collections: Vec<String>` persisted on `Song`, `Presentation`, and `MediaItem`; `Flagged` filter is runtime-computed from corrupt/missing-file items, not persisted); **smart filters** (by tag, type, recent) in the Bottom Bin `Songs` / `Presentations` tab sidebars.
- **[Core / MVP]** External-folder watcher (`notify`): edits on disk → `LibraryChanged` → UI reload.
- **[Core / MVP]** **Resilient load**: a single corrupt `song.json`, `presentation.json`, or template is **skipped with a warning toast + log entry** and flagged in the list, never crashing the library.
- **[Core / MVP]** **Destructive-action guard**: delete prompts a confirm dialog (`settings.confirm_on_delete`, default on), paired with **Undo/Redo (`M33`)**.
- **[Core / MVP]** **Reopen-last-on-startup** (`settings.reopen_last_on_startup`, default on) + **Crash recovery (`M33`)**.
- **[Core / MVP]** **Drag-and-drop + Context Menu parity**: drop OS files (`.txt`, images, videos, audio) onto the window → import; drag library/bin items → service playlist; drag to reorder slides/sections/playlist items. **Every DnD action has a right-click Context Menu and button equivalent.**
- **[Core / MVP]** **Shared-library concurrency**: advisory `library.lock` file (warn + offer **read-only mode** if locked by another machine; stale-lock override prompt) + OS single-instance lock per PC.
- **[Deferred — M17.2]** Duplicate-detection / merge on import; bulk tag/edit; library usage statistics.

### B. Songs & Lyrics
- **[Core / MVP]** `lyrics.txt` parser (`crates/core/src/lyrics.rs`): `Title:`/`Author:`/`Key:` headers, `[Section]` tags, blank-line slide splits, configurable `maxLinesPerSlide` auto-split.
- **[Core / MVP]** **Arrangement**: ordered section labels (repeats allowed) → expands to deck; visual arrangement bar/editor.
- **[Core / MVP]** **Auto-recognized + overridable per-section type**: auto-recognized from common English and Indonesian section labels (`Verse`/`Bait`, `Pre-Chorus`/`Pra-Reff`, `Chorus`/`Reff`/`Korus`, `Bridge`/`Jembatan`, `Intro`, `Outro`/`Ending`, `Tag`); explicit per-section overrides chosen via picker / right-click submenu persisted in `song.json` (`sectionTypes`) always take precedence. Editable **type→color registry** (`sectiontypes.json`).
- **[Core / MVP]** Paste-import + `.txt` drop (prompts `maxLinesPerSlide` first). Quick-edit lyrics + relabel section.
- **[Core / MVP]** **New blank song** + **Song Properties modal** (`title / author / ccli / key / tags` + arrangement); slug stays stable on title edits.
- **[Core / MVP]** Per-song `defaultTemplate` restore; `lastBackground` is a suggestion only (one-click `Play last background` chip, never auto-played — D21).
- **[Core / MVP — `M11`, decided 2026-12-11]** **Per-slide song backgrounds**: any song slide can carry its own background (image/video), stored in `song.json` `slideBackgrounds` keyed by section label + slide number in that section (`"Chorus#2"`), so it survives adding or reordering other sections and a repeated section shows the same background each time. Applied by dragging a Media Bin card onto a slide card (Grid or List), with Context Menu equivalents (`Set Slide Background` on a selected slide from a Media card, `Clear Slide Background` on the slide card). Presenting the slide promotes it like any slide-owned background (D21, `backgroundSource: "slide"`); when a Media Bin background is already live, `backgroundPriority` (D22) decides: `"slide"` (default) plays the slide's background, `"media"` keeps the played media.
- **[Deferred — M25]** **ChordPro / inline chords**: parse `[G]`-style chords above lyrics; show/hide on Confidence/Stage only; **key + transpose** (±semitones, capo) persisted in `song.json`.
- **[Deferred — M26]** **Multi-translation lyrics**: parallel language sets per section — (a) **per-output language** across screens, and (b) **stacked** bilingual slides on one screen.
- **[Deferred — M27 / M27.1]** **Open song imports** (`M27`: OpenLyrics, OpenSong, OpenLP, PPTX text, plain-text bulk); **proprietary imports** (`M27.1`, best-effort: ProPresenter `.pro`/`.pro6`, EasyWorship).
- **[Deferred — M38]** CCLI/copyright usage tracking & exportable report.
- **[Online/Late — M40]** SongSelect / CCLI online song fetch.

### C. Bible
- **[Core / MVP]** Typed reference lookup (`John 3:16-18`) + manual pickers (Book → Chapter → Verse) inside the Bottom Bin's Bible tab.
- **[Core / MVP]** **Pre-built public-domain SQLite FTS5 Bibles (`KJV` default + `WEB`)** shipped in `resources/bibles/` and copied ready-to-use on first launch (no runtime JSON generation wait).
- **[Core / MVP]** **Translation-driven book names**: each `.sqlite` carries its own ordered book table so non-English Bibles (e.g., Indonesian TB `Kejadian`) render native book names everywhere.
- **[Core / MVP]** Verse ranges, `settings.verses_per_slide` (default 1), superscript verse numbers (`settings.show_verse_numbers`, overridable per template), scripture default template.
- **[Deferred — M16]** **Bible FTS text search + XML import** (Zefania / OSIS / USFX → `bibles/<name>.sqlite`).
- **[Deferred — M45]** **Extended community Bible importers (user-imported only, never bundled)**: Beblia XML (`<bible><testament><book number>` with built-in localized English + Indonesian `Kejadian`–`Wahyu` book tables) and OpenLP `.sqlite` packages → `bibles/<name>.sqlite`.
- **[Deferred — M16.1]** **Parallel translations** side-by-side; reading plans / verse-of-day; search history; red-letter toggle.
- **[Online/Late]** Online Bible translation catalog download.

### D. Media & Native Video Pipeline
- **[Core / MVP]** Reference original files (`media.json`); **⚠ out-of-folder badge** vs `settings.media_folder` + right-click "Copy into Media Folder".
- **[Core / MVP]** **Native probe + hardware playback (`M5`)**: probe imported media via `crates/infra::media_probe`; native video pipeline (`gstreamer-rs` / `ffmpeg-next`) decodes MP4, WebM, MOV, ProRes, MKV, HEVC, and AVI directly onto GPU `wgpu::Texture`s; optional background FFmpeg transcode → H.264 MP4 (`Transcode to MP4…`) remains available for ultra-heavy camera/ProRes clips with progress feedback.
- **[Core / MVP]** Media Bin preview (thumbnails, scrubbable muted preview strip, audio waveform/icon) before presenting; image/video → background layer; audio → audio layer.
- **[Deferred — M32]** **Video transport on output** (play/pause/seek, **in/out trim points**, loop, speed, scrub strip).
- **[Online/Late — M41]** Online stock media (e.g., Pexels) browse + download.

### E. Slides, Rich Slide Editor & Generic Presentations
- **[Core / MVP]** Slides grid (live scaled `OutputStage` thumbnails, numbered, group-color header strip), labeled `Grid ⇄ List` segmented toggle, right-click `Quick Edit`.
- **[Core / MVP]** **Text auto-shrink-to-fit** (`crates/core/src/autofit.rs`) down to `settings.auto_shrink_min_pt` floor (default 16pt), paired with `maxLinesPerSlide` auto-split.
- **[Core / MVP — Pulled Forward (`M23`)]** **Rich Slide Editor**: per-slide canvas elements of type `content | text | shape | image | media | timer | copyright`; drag/move/resize handles, snapping guides, z-order reorder, per-element typography/fill/stroke/shadow/opacity styling; per-slide element overrides (Presentations and Templates only; Songs stay template-driven from `lyrics.txt`, with a "Convert to Presentation…" action) layered cleanly over the deck template.
- **[Core / MVP — Pulled Forward (`M23.2`)]** **Generic `Presentation` content type + Quick Text Slide**:
  - Free-form decks (`presentations/<slug>/presentation.json`) for **sermons, announcements, welcome slides, and liturgy** (no music metadata; full section + Rich Slide Editor support).
  - **Quick Text Slide**: instant bar/popover in Control — type text and hit Present to push an ad-hoc slide live immediately without creating a library file first.
- **[Deferred — M24]** Per-slide **speaker notes** (visible on Stage/Confidence only); in Songs stored as inline `@note: <text>` directives in `lyrics.txt`.
- **[Deferred — M24.1]** **Timed / auto-advance** slide dwell sequences; in Songs stored as inline `@dwell: <ms>` directives.

### F. Templates, Themes & Layouts
- **[Core / MVP]** Template = ordered `Vec<LayoutElement>` with `(0..1)` fractional geometry, z-order, `TextStyle` (font, size, weight, color, align, lineHeight, shadow, outline/stroke, uppercase, padding, `autoShrink` + `minSize`), and `transition` (default fade 300ms).
- **[Core / MVP]** Templates manager: duplicate/rename/delete/set-default/tag; **distinct defaults per content type** (`song`, `scripture`, `presentation`, `mediaText`).
- **[Deferred — M17.1]** **Themes** (global reusable color/font token sets) + template inheritance.

### G. Workspace, Output & Multi-Screen
- **[Core / MVP]** **ProPresenter-style Workspace Layout v2 (`M1`)**: Integrated dark titlebar + menubar; full-height Service Plan top-left; Center Slides/Canvas; Right Preview + Transport + compact scrollable Inspector; full-width edge-to-edge collapsible Bottom Bin with tabs `Songs · Presentations · Media · Bible · Audio · Templates · Timers` (no separate Library panel); drag-resizable splitters.
- **[Deferred — M38.2]** **Dockable & Floating Workspace Panels**: Adobe / OBS / VS Code-style tear-off floating panels, drag-to-dock split zones, tab-grouped panels, and named workspace presets.
- **[Core / MVP]** App starts **Control-only**; **Output**, **Stage**, and **Confidence** windows toggled from TopBar / `Window` menu / `F2–F4`. Each targets the next free monitor fullscreen, or opens as a movable resizable window on single-monitor rigs.
- **[Core / MVP]** **Multi-screen output (`M12`)**: `output-1`, `output-2`, … with per-screen template/background/`safeAreaPct` overrides via `OutputState.screen_overrides` (same live content, tailored look per screen — e.g., main projector vs livestream lower-third template).
- **[Core / MVP]** **Title-safe / overscan margin** (`settings.safe_area_pct`, default 0).
- **[Deferred — M31]** **Output geometry**: custom aspect/resolution, screen spanning, keystone/corner-pin, edge-mask, color adjustment, rotation — implemented directly as `wgpu` stage passes in `crates/stage`.

### H. Stage & Confidence Displays
- **[Core / MVP]** **Stage** (presenter info screen): editable `Vec<StageItem>` (`current`, `next`, `clock`, `countdown`, `timer`, `message`, `text`) with OS-locale 12h/24h clocks and configurable cross-item `next` (`nextItem` or `blank`).
- **[Core / MVP]** **Confidence** (musician lyrics screen): dedicated window/role with big current lyric + next + section badge (`confidencelayouts/*.json`; fixed layout in MVP, full editor in `M23.1`, chords in `M25`).

### I. Backgrounds & Live Sources
- **[Core / MVP]** Image & video backgrounds (`cover` fit, video `muted` + `loop` by default; per-item overrides).
- **[Deferred — M32.1]** **Solid color, linear/radial gradient & animated motion-gradient generator** (`wgpu` WGSL procedural shaders) with saved presets.
- **[Deferred — M20 / M37]** **Live webcam / HDMI capture** (`nokhwa` / GStreamer device capture in `M20`), **Desktop / window capture** (`M37`), and **Web / URL** background source (`M37`, *note: requires optional embedded WebView `wry`/CEF or stays deferred/omitted*).

### J. Overlays
- **[Core / MVP]** **Global Countdown** (target clock time *and* duration + elapsed timer; hold/blink `00:00` + optional end message) & **Running-Message Ticker** (`messages.json`, top/bottom, scrolling or static).
- **[Deferred — M28 / M29 / M30]** **Urgent/Nursery Alerts** (`M28`), **Lower-Thirds / Props** (`M29`), **Pre-Service Announcement Loop** (`M30`).

### K. Audio Subsystem
- **[Core / MVP]** Basic audio playback layer owned exclusively by **Control's single `crates/audio` host** (works with or without an Output window open; independently clearable).
- **[Deferred — M21 / M34.1]** Full Audio Bin queue, auto-advance, gain-ramp fades (`fadeMs`), shuffle/loop, cue points (`M21`), and selectable audio output devices (`M34.1`).

### L. Playlists / Service Plan
- **[Core / MVP]** Ordered service items (`song | presentation | verse | media | audio | countdown | note`), saved in `playlists/<slug>.json`, reopened on startup (`reopenLastOnStartup`), with full Undo/Redo (`M33` `history_state`) covering add, remove, drag/button reorder, duplicate, note edits, and rename.
- **[Deferred — M33.1]** Section headers in playlists, print/export setlist (PDF/text), duplicate-service templates.
- **[Online/Late — M39]** **Planning Center** service plan import.

### M. Show Control, Transitions & Wireless Remote
- **[Core / MVP]** Show states: `program | logo | black | clear` + per-layer clears (`bg`, `content` = UI "Slide", `message`, `overlay`, `audio`, `all`) + navigation `lock` + configurable `initialOutput` (`black`/`logo`) & `endOfDeckAction` (`clear`/`advance`/`stop`). Direct click-to-live model; live slide edits apply on **re-select**. An empty or cleared background layer (`background: None`) shows blank black by default, or falls back to `emptyBackground` (`logo` or custom media — D23). Presenting a slide with its own `isBackground` element promotes it onto `OutputState.background` (`backgroundSource: "slide"`), persisting across subsequent plain slides unless `backgroundPriority == "media"` and a Media Bin background is active (D22). `Clear Background` clears `background = None`, `backgroundSource = None`, and sets `cleared.bg = true` (keeping foreground lyrics visible) until a slide or media item supplies a new background (D21, D23).
- **[Core / MVP]** **Per-layer transitions** (default fade `300ms`; each layer diffs its own `OutputState` slice via `core::output_diff` so changing lyrics never re-animates an unchanged background; honors OS reduced-motion; skipped when `is_thumbnail`). **Background layer (layer-over, solid-then-remove):** incoming fades `0% → 100%` on top of the outgoing background, which stays at `100%` underneath (no mid-transition black dip); outgoing is dropped only after incoming is fully solid (clean fade-in from empty/black, fade-out on clear, zero-black-flash decode readiness). **Text / content, message, overlay & show-state layers (simultaneous cross-dissolve):** incoming `0% → 100%` while outgoing `100% → 0%` over the same `duration_ms` (D25).
- **[Core / MVP — Pulled Forward (`M18–M19`)]** **LAN Wireless Phone Remote**: `crates/remote-server` (`axum` HTTP + WebSocket server, `settings.remote.port` default `7777`, default off), **PIN-gated** with rate-limit lockout, LAN-subnet-bound (plaintext HTTP/WS, documented trust boundary: use a dedicated A/V VLAN), QR code in Control, serving `remote-web/` static SPA (transport, show-states, playlist/library browse, add song / Bible passage to the service playlist, countdown/ticker control, live current/next view).
- **[Deferred — M33.2 / M33.3]** Optional **Preview → Take** split mode (`M33.2`) and **Freeze (hold)** output frame (`M33.3`).

### N. Triggers, Pro Signal I/O, Search & Reliability
- **[Core / MVP]** Rebindable **Keyboard Shortcuts** (`shortcuts.json`, ignored when typing in inputs).
- **[Core / MVP — Pulled Forward (`M15`)]** **SQLite FTS5 Search**: instant-as-you-type accent/case-insensitive search over song lyrics, titles, authors, tags, and presentations.
- **[Core / MVP — Pulled Forward (`M33`)]** **Reliability**: **Undo/Redo** (`history_state` command stack for slide/template editor + library actions), debounced **Autosave**, automatic **Backup on app close** (text/JSON-only `.zip`, `backupKeepN` rotation) + manual **Backup / Restore**, and **Crash Recovery** (snapshot of `OutputState` + active playlist restored cleanly after an unclean exit).
- **[Core / MVP — Pulled Forward (`M42`)]** **Cross-Platform Parity**: single Rust codebase running natively on **Windows, macOS, and Linux** in MVP.
- **[Deferred — Phase 8]** **NDI Output** (`M34`), **OBS Virtual Cam & Recording workflow + audio device routing** (`M34.1`), **MIDI & OSC** (`M35`), **Presentation HTTP/WS API + Stream Deck** (`M36`/`M36.1`), **Profiles & CCLI log** (`M38`), **Dockable Workspace Panels** (`M38.2`).
- **[Core / MVP `M11` + Phase 8 `M35.1` — decided 2026-12-11]** **Presenter Clicker Rejection** (wireless laser-pointer clickers held by a speaker; goal: the dongle can stay plugged in and the speaker's Next/Prev never changes songs). Two-tier (D26):
  - **MVP (`M11`, pure Rust key filter):** `Settings ▸ Presenter Clicker` toggle **Ignore presenter clicker** (portable `settings.library.json` `clickerRejection: { enabled, keys }`, default keys `PageUp`, `PageDown`, `F5`, `Shift+F5`, `Escape`, `B`, `.`). A **Detect** step records the keys the clicker actually sends (press each button once). When enabled, those keys are ignored **everywhere** (no per-content exceptions; turn the toggle off when a speaker should drive). If a detected key is also bound in `shortcuts.json`, Settings warns and offers to rebind. Each ignored press flashes a small "Clicker ignored" titlebar indicator.
  - **Phase 8 (`M35.1`, native per-device):** for clickers sending the same keys as the keyboard (`ArrowLeft`/`ArrowRight`/`Space`): identify the source device per keystroke — Windows Raw Input `WM_INPUT` (no admin), macOS `IOHIDManager` (Input Monitoring permission), Linux `evdev` (input-group access) — and drop events from the rejected device. Settings lists HID devices with a "press a clicker button to identify" flow. Native Rust makes this a plain `crates/io` module (no `napi-rs` addon).
- **[Open Decision / Deferred]** **AI Integration Surface (CLI and/or MCP Server)**: local CLI and/or Model Context Protocol server so external AI clients (local or cloud; core app stays 100% offline & model-agnostic) can query/build library & service content and optionally control live output via a thin adapter over `M36`'s loopback API. Open questions tracked in [PHASES.md](PHASES.md#ai-integration-surface-cli-andor-mcp-server-open--logged-2026-12-12).

---

## Architecture

### Multi-Window Single Source of Truth (Native OS Windows)
- **Control** — operator studio UI, owns all authoritative state (`control_state`, `output_state`, `settings_state`, `toasts_state`, `history_state`) and the single `crates/audio` playback host. Starts alone.
- **Output(s) (`output-1`, `output-2`, …)** — frameless fullscreen audience window per assigned monitor; pure render sink backed by `crates/stage`.
- **Stage (`stage`)** — presenter info display (`current`, `next`, `clock`, `countdown`, `timer`, `message`).
- **Confidence (`confidence`)** — musician display (large current/next lyrics + section badge, plus chords at `M25`).
- **One-way state sync**:
  `control_state` / `output_state` → `app::state` (`OutputState` mirror) → `tokio::sync::watch` / typed channels to all open `output-N` / `stage` / `confidence` windows + WebSocket push via `remote-server`.
  Remote commands travel strictly forward: `Phone Remote (WS)` → `remote-server` → `RemoteCommand` channel → `control_state` action → `OutputState` broadcast. Secondary windows **never** mutate or emit app state back.

### Cargo Workspace Layout
```text
presenting-app-rs/
  Cargo.toml                         # Workspace root (once M0 scaffolds)
  docs/                              # specs/, tracking/, history/ markdown documentation
  design/
    presenting-app.figcraft          # Authoritative offline UI & token design (FigCraft)
  resources/
    bibles/                          # Pre-built SQLite FTS5 Bibles: kjv.sqlite, web.sqlite
    fonts/                           # Bundled offline presentation font suite (.ttf / .otf)
    icons/tabler/                    # Bundled Tabler SVG icons (16/20/24px)
  crates/
    core/                            # Rank 0: pure domain types, serde camelCase, migrate, lyrics, output_diff, geometry, autofit, group_colors, transpose
    infra/                           # Rank 1: error, paths, json, logging, db (rusqlite FTS5), config, watcher (notify), media_probe
    services/                        # Rank 2: storage, presentations, bible, search, media, templates, playlists, section_types, settings, backup
    audio/                           # Rank 2: single Control-owned native audio engine (kira / cpal+symphonia)
    stage/                           # Rank 2: shared 1920x1080 wgpu compositor + video texture decode + text shaping + shaders
    io/                              # Rank 2 (Phase 8): native NDI FFI, MIDI (midir), OSC (rosc)
    remote-server/                   # Rank 3: axum HTTP + WebSocket LAN server + PIN auth + QR
    ui/                              # Rank 3 (toolkit TBD): lib, 22 primitives, stage_host, state, PanelRegistry panels, views
    app/                             # Rank 4: binary root, single-instance, 2-phase init, OS window routing, AppState hub
  remote-web/                        # Minimal static browser SPA served by remote-server (shares JSON/WS schema only)
```

---

## Core Data Model (`crates/core/src/types.rs` — `#[serde(rename_all = "camelCase")]`)

- **`Song`**: `{ schema_version, slug, title, author, ccli?, key?, transpose?, capo?, tags: Vec<String>, collections: Vec<String>, default_template?, arrangement?: Vec<String>, last_background?, last_presented_at?: String /* ISO-8601, drives the Recent filter */, slide_backgrounds?: HashMap<String /* "<section label>#<slide number in section>", e.g. "Chorus#2" */, BackgroundSpec>, max_lines_per_slide?, section_types?: HashMap<String, String>, sections: Vec<Section> }`.
- **`Section`**: `{ label, section_type, slides: Vec<Slide>, chords?, translations? }`.
- **`Slide`** (Song): `{ id, lines: Vec<String>, notes?, dwell_ms? }` (Songs stay template-driven from `lyrics.txt`; `notes`/`dwell_ms` come from `@note:`/`@dwell:` directives).
- **`Presentation` (`M23.2`)**: `{ schema_version, slug, title, tags: Vec<String>, collections: Vec<String>, default_template?, sections: Vec<PresentationSection> }` where `PresentationSection = { label, section_type, slides }` and Presentation slides additionally carry `elements?: Vec<LayoutElement>` (per-slide Rich Slide Editor overrides from `M23`, keyed by stable `Slide.id`).
- **`Verse`**: `{ translation, book, book_name, chapter, verse, text }`.
- **`MediaItem`**: `{ id, path, name, kind: Image | Video | Audio, codec?, playable: bool, transcoded_path?, duration_sec?, tags: Vec<String>, collections: Vec<String> }`.
- **`Template`**: `{ schema_version, id, name, tags?, category?, transition: TransitionSpec, show_verse_numbers?, elements: Vec<LayoutElement> }`.
- **`LayoutElement`**: `{ id, element_type: Content | Text | Copyright | Image | Shape | Media | Timer, x, y, w, h, z, rotation?, opacity?, fill?, stroke?, radius?, src?, is_background?: bool /* slide's own background, D22 */, style: TextStyle, text? }`.
- **`Playlist`**: `{ schema_version, id, name, notes?, items: Vec<PlaylistItem> }` where `PlaylistItem` covers `song | presentation | verse | media | audio | countdown | note`.
- **`BackgroundSpec`**: `{ kind: Image | Video, src: String, fit?: Cover | Contain, muted?: bool, loop_playback?: bool }` (extended in `M20`/`M32.1`/`M37`).
- **`OutputState`**: `{ show_state: Program | Logo | Black | Clear, background: Option<BackgroundSpec> /* default None (D21) */, background_source: Option<BackgroundSource> /* Slide | Media */, empty_background: Option<BackgroundSpec> /* resolved from settings (D23) */, background_priority: BackgroundPriority /* Slide | Media (D22) */, content: SlideContent, audio: AudioState, template: Template, next_preview?: SlideContent, timers: Vec<TimerState>, message?: TickerState, alert?: AlertState, props?: Vec<PropItem>, freeze?: bool, screen_overrides?: HashMap<String, ScreenOverride>, cleared: LayerClearedFlags /* bg, content, message, overlay, audio */, rev: u64 }`.
- **`TimerState`**: `{ id, kind: Countdown | CountdownTo | Elapsed | Clock, status: Idle | Running | Paused | Done, started_at_epoch_ms?, target_epoch_ms?, duration_ms?, paused_remaining_ms?, show_on_output: bool, show_on_stage: bool, end_message? }` — every window/remote computes display time locally from these anchors (no per-second tick IPC/WS); `screen_overrides` is resolved by Control and each `output-N` window merges its own slice before rendering.
- **`AppErrorCode`**: `IoError | NotFound | CorruptData | SchemaTooNew | LibraryLocked | MediaFailed | InvalidInput | Unauthorized | RateLimited | PortInUse | Internal`.

---

## Milestones

> **MVP Cut = Phases 0–3 (`M0` → `M14`) PLUS pulled-forward milestones:**
> - **`M5` includes native hardware video decode + optional FFmpeg transcode pipeline**
> - **`M15`** — Song & Presentation FTS5 Search
> - **`M18` + `M19`** — LAN Wireless Phone Remote
> - **`M23`** — Rich Slide Editor
> - **`M23.2`** — Generic Presentations & Quick Text Slide
> - **`M33`** — Undo/Redo, Autosave, Backup/Restore & Crash Recovery
> - **`M33.4`** — Portable Machine Transfer & Service Bundles *(added 2026-12-14)*
> - **`M42`** — Cross-Platform Verification & Packaging (Windows + macOS + Linux)
>
> **Recommended MVP Build Order:**
> `Pre-M0 Gate` → `M0` → `M0.1` → `M0.2` → `M1` → `M2` → `M3` → `M3.1` → `M4` → `M5` → `M6` → `M6.1` → `M7` → `M9` → `M11` → `M8` → `M8.1` → `M23.2` → `M23` → `M10` → `M33` → `M18` → `M19` → `M12` → `M13` → `M14` → `M15` → `M33.4` → `M42` *(order matches `presenting-app` as executed/approved 2026-12-14, except its `M9.1` Workspace Layout v2, which rs folds into `M1`)*.

### Testing Strategy
- **TDD, test-first, for all pure logic (`[auto]`)** via `cargo test --workspace` (`crates/core` unit tests, `crates/infra` & `crates/services` integration tests with `tempfile::TempDir`, headless `crates/stage` diff/geometry/offscreen-render tests, `crates/ui` widget/state tests).
- **Multi-window integration (`[auto-e2e]`)**: Rust integration/headless window harness verifying window spawn, `OutputState` broadcast fan-out, shortcut/context-menu behavior, present loop, and remote WebSocket sync.
- **Operator checks (`[manual]`)**: verified by a human across Windows (primary dev rig) + macOS/Linux (`M42`).

---

### Phase 0 — Foundation, Desktop Hardening & Design System

- **M0 — Rust Workspace Scaffold & Native Desktop Chrome**
  - Initialize Cargo workspace (`core`, `infra`, `services`, `audio`, `stage`, `remote-server`, `ui`, `app`) with chosen UI toolkit and video backend locked at the Pre-`M0` Gate; configure `rustfmt.toml`, strict workspace `clippy` lints (`-D warnings`), and CI checks.
  - Verify & sync `design/presenting-app.figcraft` from the existing file (`figcraft-cli`; variable collections `Primitives`, `Scale`, `Theme` Dark/Light, `Typography`).
  - `crates/infra`: `error.rs` (`AppError`, `AppResult`), `json.rs` (atomic write + `schemaVersion` migrator hook), `paths.rs` (two-phase `appData` → `settings.machine.json` → `DataPaths` → `settings.library.json` + allow-listed canonical path checks), `config.rs`, `logging.rs` (`tracing` rotating file logs), `db.rs` (`rusqlite` FTS5 smoke test).
  - Single-instance lock (focuses existing Control window on second launch).
  - **Native desktop shell** in `crates/app` / `crates/ui`: frameless/inset-titlebar Control window, non-selectable UI chrome, global input/shortcut routing (`F5`, `Ctrl/Cmd+F5`, and `Ctrl/Cmd+F` reach the app cleanly; no OS/browser default reload or edit popups).
  - Verify: **[auto]** `json` migrators + two-phase `DataPaths` + `rusqlite` FTS5 diacritic-folding smoke test; **[auto-e2e]** Control window launches cleanly, second instance focuses first, `F5`/`Ctrl/Cmd+F5`/`Ctrl/Cmd+F` dispatch to app shortcut handler; **[manual]** opens cleanly with custom dark frame and writes startup log.

- **M0.1 — Present-Loop Primitives & State Broadcast Hub**
  - `OutputState` & `SlideContent` in `crates/core/src/types.rs` (`camelCase` JSON parity) + typed `AppCommand` channel.
  - `output_state` (`set_output` → `AppCommand::BroadcastOutput`) → `app::state` holds mirror & fans out `OutputState` to secondary windows.
  - `crates/stage` renders 1920×1080 fractional stage (`wgpu`: background + content layers, per-layer opacity fades keyed on `core::output_diff`, `mute_media` default `true`, `is_thumbnail` static poster frame; live media audio plays only through Control's single `crates/audio` host).
  - Verify: **[auto]** `core::output_diff` per-layer slice comparison + broadcast fan-out tests; **[auto]** D21 (`background` starts `None`, slide `is_background` promotion, persistence across plain slides, `Clear Background` `cleared.bg = true`, same-`src` stability), D22 (`background_priority: Media`), D23 (`empty_background` fallback resolution without suppressing slide `is_background`); **[manual]** dev harness updates inline `OutputStage` with independent bg/text fades.

- **M0.2 — FigCraft Design Tokens, Offline Fonts & 22 UI Primitives**
  - Verify & sync all semantic tokens & 22 primitive component sets from `design/presenting-app.figcraft` (4,309 nodes, 152 variables, 22 component sets); export tokens to `crates/ui` theme constants + bundle `.ttf`/`.otf` fonts in `resources/fonts/` (Inter, Noto Sans, Lora, Playfair Display, Montserrat, Bebas Neue, JetBrains Mono) and Tabler SVGs in `resources/icons/tabler/`.
  - Build & TDD-test **22 `crates/ui/src/primitives/` controls** (Rank 1 leaf): `Button`, `IconButton`, `Toggle`, `Checkbox`, `Radio` (`RadioGroup`), `Badge`, `Chip`, `Select`, `Tabs`, `Modal`, `ToastHost`, `Tooltip`, `Slider`, `NumberInput`, `TextInput` *(with built-in dark `Undo · Redo · Cut · Copy · Paste · Paste as Plain Text · Select All` context menu)*, `Textarea` *(same)*, `ContextMenu` *(submenus, shortcuts, icons)*, `Menubar`, `Card`, `Spinner`, `Divider`, `EmptyState`.
  - Build dev `#ui` / `--ui-gallery` kitchen-sink view.
  - Verify: **[auto]** primitive state, keyboard navigation, and text-input context menu tests; **[manual]** `#ui` gallery passes dark/light toggle, focus rings, reduced-motion, and right-click checks.

---

### Phase 1 — ProPresenter-Style Control Studio

- **M1 — Studio Shell, Integrated Titlebar/Menubar & Panel Architecture**
  - Verify & sync Control Studio frames from `design/presenting-app.figcraft` before coding: the **v2** full-window frames in `04 Screens` — `Control — Show Mode v2 (Media Full-Width)` (`#4441`), `(Songs Tab)` (`#4887`), `(Presentations Tab)` (`#5333`) — alongside the isolated `03 Workspace Panels` frames (whose `LibraryPanel` frame is superseded by the v2 layout).
  - **Integrated Dark Titlebar (`TitleBar`)**: App icon, **`File · Edit · View · Presentation · Window · Help` Menubar**, `Show | Edit | Stage` mode switcher, Output/Stage/Confidence toggles, theme toggle, native-feel window controls (Win/Linux buttons; macOS traffic-light inset).
  - **Workspace Layout v2 (`WorkspaceLayout`)** *(folded in from `presenting-app` `M9.1` on 2026-12-15 — rs builds the v2 layout first, never the old Library-column layout)*:
    - **Top row (3 columns above Bottom Bin):** Left = full-height **`ServicePanel`** (`Service Plan`, no left vertical split, no Library panel); Center = **`SlidesPanel`** (`SlidesGrid`); Right = **`PreviewPanel`** + compact scrollable **`InspectorPanel`** (fits `1280×720` without clipping the Inspector).
    - **Full-width edge-to-edge collapsible `BottomBin`** (100% window width; collapse button now, `Ctrl/Cmd+J` from `M6`): tabs **`Songs · Presentations · Media · Bible · Audio · Templates · Timers`**. `M1` ships each tab as a registered panel with its `EmptyState`; content arrives in `Songs` (`M3`, collections sidebar + wide multi-column song table, search, tags, `+ New Song`), `Bible` (`M4`), `Media` (`M5`, `PLAYLISTS` | 5-column 16:9 thumbnail grid | `PREVIEW · 1×`), `Templates` (`M9`), `Timers` (`M10`), `Presentations` (`M23.2`, collections sidebar + 16:9 deck grid, `+ Quick Slide`, `+ New Presentation`), `Audio` (basic layer; full bin `M21`).
    - Persisted drag-resizable splitters (`ui::lib::resize`); splitter minimum widths come from summed intrinsic child widths, never from the measured width of a fill/stretch container (that ratchets the floor upward on every drag — `presenting-app` Lessons 2026-12-11).
    - Register every leaf panel (`Service`, `Slides`, `Preview`, `Inspector`, `Songs`, `Presentations`, `Media`, `Bible`, `Audio`, `Templates`, `Timers`) in `PanelRegistry` so `M38.2` dockable panels can host them later without refactoring.
  - Wire `settings_state`, `toasts_state` (`ToastHost` + error log), and `control_state`.
  - Verify: **[auto]** state unit tests + splitter math (intrinsic min widths) + `WorkspaceLayout` full-width `BottomBin` / top-left `ServicePanel` resize & persistence + all 7 Bottom Bin tabs registered; **[auto-e2e]** bounding-box checks (Bottom Bin spans edge-to-edge, Service Panel at top-left); **[manual]** shell matches FigCraft v2 frames at `1440×900` and `1280×720` (Inspector scrolls, no clipping), menubar & keyboard accelerators work, bottom bin collapses/expands smoothly, forced service error shows toast + logs without blocking.

- **M2 — Slides Grid, Live Preview, Transport & Context Menus**
  - `SlidesGrid`: virtualized/lazy 16:9 live `OutputStage` (`is_thumbnail = true`) thumbnails, slide numbers, group-color header bars, `Grid ⇄ List` segmented switch, **full Slide Card right-click `ContextMenu`**.
  - `core::group_colors` + `sectiontypes.json` persistence.
  - `PreviewPanel`: live 16:9 `OutputStage` + right-click canvas menu + transport (`‹ Prev` · `Next ›` · `Next Group »` · `Lock`) + per-layer clear row + `Clear All` + `Groups` & `Metadata` inspector tabs + `endOfDeckAction`.
  - Verify: **[auto]** group-color registry + clear/end-of-deck logic; **[manual]** clicking presents live, right-clicking slides/preview opens dark context menus with submenus, Grid/List toggles.

- **M3 — Songs Library + Lyrics Parser**
  - `crates/core/src/lyrics.rs` structured parser (`Title/Author/Key`, `[Section]`, blank-line split, `maxLinesPerSlide` auto-split, strip inline `[Chord]` on audience output).
  - `services::storage`: ASCII slugify (`-2`/`-3` collisions), `list/read/save/import/delete`, corrupt-entry skip.
  - Bottom Bin `SongsTab` (collections sidebar + wide multi-column song table, search, tags, `+ New Song`) + paste-import + OS `.txt` drag-and-drop + drag song row → `Service Plan` + right-click Song row `ContextMenu` + `maxLinesPerSlide` import prompt + per-section type picker.
  - Verify: **[auto]** parser + slugify + song storage round-trips + section-type auto-recognition; **[manual]** paste & `.txt` drop prompt line count, build deck, section-type picker recolors slides, right-click song actions work, drag a song from `Songs` into `Service Plan`.

- **M3.1 — New Song + Song Properties Modal**
  - `New Song` action (`File ▸ New Song` / `+` button) → prompts max-lines → creates song & opens `SongPropertiesModal` (`title / author / ccli / key / tags`). Slug stays immutable across title renames; `confirmOnDelete` guard.
  - Verify: **[auto]** stable-slug rename + metadata persistence; **[manual]** create, edit properties, rename, delete with confirmation.

- **M4 — Bible Bin (Pre-Built SQLite FTS5 Bibles)**
  - Build tool (`xtask` / `scripts/build_bibles`) builds `resources/bibles/kjv.sqlite` + `web.sqlite` from documented public-domain sources (tool, source list, and schema committed; `M4` and `M16` share that schema). Bundle both in `resources/bibles/`; copy to `<library>/bibles/` on first run.
  - `services::bible`: translation-driven book tables, accent/case-insensitive `parse_reference` (`Judges` ≠ `Jude`, `1 John 3:16-18`, whole chapters).
  - Bottom Bin `BibleTab`: translation selector, typed reference bar, Book → Chapter → Verse columns, `versesPerSlide` + superscript `showVerseNumbers`, right-click verse `ContextMenu`.
  - Verify: **[auto]** reference parser + SQLite queries + `verses_to_slides` splitting; **[manual]** instant KJV/WEB lookup, native book names, range splitting, present & add-to-service via click or right-click.

- **M5 — Media Bin, Native Video Decode & Service Playlists**
  - `services::media` + `infra::media_probe` + `crates/stage` video texture pipeline: referenced `media.json` (items carry `collections: Vec<String>`), out-of-folder `⚠` check, native hardware-assisted decode directly onto `wgpu::Texture` for MP4/WebM/MOV/ProRes/MKV/HEVC/AVI, plus optional background FFmpeg transcode → H.264 MP4 (`Transcode to MP4…` with progress bar & keep-original option).
  - Bottom Bin `MediaTab`: ProPresenter-style Media Playlists sidebar + edge-to-edge 16:9 thumbnail grid (`LIVE` / `PREVIEW` / transcode indicators) + dismissible scrubbable preview strip + OS file drop + full Media `ContextMenu` (`Set as Background`, `Copy into Media Folder`, `Reveal in File Manager`, `Transcode`, `Remove`). Default click behavior is **single-click preview, double-click show**, configurable via `settings.media_click_behavior` (`SinglePreviewDoubleShow | SingleClickShow`).
  - `services::playlists` + `ServicePanel` (full-height top-left column): ordered mixed items (`song | presentation | verse | media | audio | countdown | note`), pointer/drag add & reorder + right-click `ContextMenu`, per-item notes, `reopenLastOnStartup`.
  - Verify: **[auto]** path/codec detection + transcode command builder + playlist CRUD; **[manual]** import `.mov`/HEVC → plays smoothly behind lyrics (and optional transcode works); build/save/reopen service playlist; right-click menus work on media & playlist rows.

- **M6 — Show States, Per-Layer Fade Transitions & Rebindable Keyboard Shortcuts**
  - Instant `program / logo / black / clear` states (`settings.logo_media`; `Clear` hides only the slide text / content layer while background, message, and overlays stay on screen — decided 2026-12-11), `shortcuts.json` + Shortcut Recorder UI supporting **multiple shortcuts per action** (`HashMap<ActionId, Vec<String>>`, e.g. `nextSlide: ["Space", "ArrowRight"]`) plus a **quick Prev/Next arrow-direction preset** (`Left / Right (← / →)` vs `Up / Down (↑ / ↓)`), with automatic suppression when focus is inside text inputs/editors or arrow-navigable widgets (tabs, menus, splitters, sliders). Default keymap (`Space`/`→`, `←`, `↓`/`↑` via quick preset, `Ctrl/Cmd+B` Black, `Ctrl/Cmd+L` Logo, `Ctrl/Cmd+K` Clear All, `Ctrl/Cmd+J` Bottom Bin, `1–9` sections, `F1` Countdown overlay, `F2–F4` Output/Stage/Confidence, `Ctrl/Cmd+F5` Countdown Start/Pause toggle, `Ctrl/Cmd+Shift+F5` Countdown Reset (moved off bare `F5`/`Shift+F5` on 2026-12-11 — clicker collision, D2), Quick Text Slide `Ctrl/Cmd+Shift+T`).
  - Per-layer fade transitions in `crates/stage` (default `300ms`, honors reduced-motion, bypassed when `is_thumbnail`): **background layer-over, solid-then-remove** and **text/content simultaneous cross-dissolve**, plus message/overlay and show-state (`program / black / logo / clear`) fades (D25).
  - Verify: **[auto]** keymap parser (multi-binding) + input-focus guard + action dispatch + `crates/stage` layer transition timing/curve tests (background `0→100%` over solid `100%` outgoing, outgoing dropped after solid; text `0→100%` / `100→0%` simultaneous; show-state fades); **[manual]** show states switch & restore cleanly, background & lyric fades look smooth and distinct with no black dip, shortcuts never hijack typing in text fields.

- **M6.1 — Library Organization & Folder Watcher**
  - Tags, collections/folders, and smart filters in the `Songs` and `Presentations` Bottom Bin tabs: pill row `All · Recent · Flagged` + one pill per tag, plus a `Collections` list with counts; songs get a `Collections ▸` right-click submenu. `Recent` = recently presented (`song.json` `lastPresentedAt`, newest first, max 20); `Flagged` = runtime-computed corrupt/missing-file items, not persisted. Applies to Songs/Presentations only — Media keeps its own collections, Bible has nothing to tag (decided 2026-12-11 in `presenting-app`).
  - `infra::watcher` (`notify` debounced recursive watcher, ignores `*.tmp` and existing-directory echo events; `infra::json` registers each written path in a self-write map ~2 s TTL checked before emitting) → emits `LibraryChanged` → live reload of modified songs/presentations/templates.
  - Verify: **[auto]** smart-filter predicates + `Recent` ordering + watcher debounce/dedup; **[manual]** external edit to `lyrics.txt` updates library & deck live.

---

### Phase 2 — Multi-Window Outputs, Layout & Rich Slide Editor

- **M7 — Real Audience Output Window & Monitor Routing**
  - `crates/app`: spawn/close frameless fullscreen `output-1` on secondary display (or movable 16:9 window on single-monitor setups); `settings.output_monitor` override; shows `settings.initial_output` (`black` or `logo`) until content is presented.
  - Verify: **[auto-e2e]** toggling Output spawns second window receiving `OutputState`; **[manual]** fullscreen on secondary display, zero titlebar/cursor clutter.

- **M9 — Template Layout Model & Edit Mode**
  - TopBar `Edit` mode: 16:9 interactive template canvas (`EditMode`) with drag-move, 8-handle resize, snapping guides, element inspector (`ElementProps`), **text auto-shrink-to-fit** (`core::autofit` down to `autoShrinkMinPt`), title-safe inset (`safeAreaPct`), and `TemplatesTab` CRUD + per-content-type defaults (`song`, `scripture`, `presentation`, `mediaText`).
  - Verify: **[auto]** fractional geometry math + auto-shrink binary-search fit + template schema migration; **[manual]** edit & save template → inline preview and Audience Output match pixel-for-pixel.

- **M11 — Quick-Edit, Song Arrangements, Settings Modal & Library Lock**
  - `serialize_lyrics` round-trip; right-click `QuickEditModal`; visual Song Arrangement chip editor; `copyright` layout element; full offline + system **Font Picker**; tabbed **Settings Modal** (`General · Display/Output · Bible · Media · Audio · Remote · Reliability · Shortcuts · Presenter Clicker`; `Display/Output` holds `backgroundPriority` and `emptyBackground`, `Media` holds `mediaClickBehavior`, `General` holds `maxLinesPerSlide` (default `2`), `defaultSongEmptySlide` (default `"start"`), and `autoShrinkMinPt`, `Shortcuts` exposes the Prev/Next arrow preset and multi-binding recorder) writing machine vs portable JSON; advisory `library.lock` (read-only fallback + stale-lock override; the lock is released **synchronously** in the shutdown path, never by a fire-and-forget async task, so a killed task cannot leave a stale lock).
  - **Presenter Clicker Rejection — tier 1** (added 2026-12-11; D26): `Settings ▸ Presenter Clicker` toggle + Detect step (`clickerRejection`), keys ignored everywhere while enabled, conflict warning against `shortcuts.json`, "Clicker ignored" titlebar indicator; per-device tier 2 is `M35.1`.
  - **Per-slide song backgrounds** (added 2026-12-11; D27): `song.json` `slideBackgrounds` (`"<section label>#<n>"` → `BackgroundSpec`), set by dragging a Media card onto a slide card or via `Set Slide Background` / `Clear Slide Background`; the deck builder attaches it as a slide-owned background so D21 promotion and D22 `backgroundPriority` apply unchanged; keys survive lyric edits that add or reorder other sections (entries whose section/slide no longer exists are kept but unused).
  - Verify: **[auto]** `parse → serialize → parse` lyrics round-trip + arrangement deck expansion + lockfile state machine + clicker key filter & conflict detection + `slideBackgrounds` key mapping (survives section reorder, repeated sections) + D22 `slide` vs `media` priority with a live Media Bin background; **[manual]** quick-edit, arrangement reorder, relocate `libraryFolder`, read-only prompt when locked; plug in a real clicker, Detect, enable, press Next during a live song (nothing changes, indicator flashes); drag a Media card onto a slide and present with `backgroundPriority` `slide` and `media`.

- **M8 — Stage Display Window**
  - `StageView` rendering `StageLayout` (`current`, `next`, `clock`, `countdown`, `timer`, `message`, `text`), OS-locale clock formatting, `settings.cross_item_next` (`nextItem` preview vs `blank`).
  - Verify: **[auto]** locale clock formatter + cross-item `next_preview` builder; **[manual]** Stage window updates live on assigned display.

- **M8.1 — Confidence Display Window**
  - `ConfidenceView` dedicated musician display (high-contrast large current lyric + next lyric + color-coded section badge; `confidencelayouts/*.json`).
  - Verify: **[manual]** toggles independently via `F4` / TopBar and tracks live slides cleanly.

- **M23.2 — Generic Presentations & Quick Text Slide** *(Pulled into MVP; scheduled ahead of `M23` so the Rich Slide Editor persists to real `presentation.json` decks)*
  - `services::presentations` (`presentations/<slug>/presentation.json`): free slide decks for sermons, announcements, and liturgy in the Bottom Bin `Presentations` tab (`PresentationsTab`, registered empty in `M1`, separate from `Songs`; full Rich Slide Editor & playlist integration); Song `"Convert to Presentation…"`.
  - **Quick Text Slide (`QuickSlideBar`)**: fast input/popover (`Ctrl/Cmd+Shift+T`) — type title/body, pick template, present live in one keystroke (with optional `"Save as Presentation"` action).
  - Verify: **[auto]** presentation CRUD + slug stability + quick-slide `OutputState` builder; **[manual]** build & present a sermon deck with rich slides; fire an ad-hoc Quick Text Slide mid-service.

- **M23 — Rich Slide Editor** *(Pulled into MVP)*
  - Per-slide visual editing mode (`SlideEditor`) extending `EditMode` canvas: add/edit/delete per-slide elements (`content | text | shape | image | media | timer | copyright`), z-order layer list + right-click layer menu (`Bring to Front`, `Send to Back`, `Duplicate`, `Lock`, `Delete`), custom fills/strokes/shadows/radii, and per-slide overrides over the active deck template (with `"Reset slide to template"`). Overrides apply to **Presentations** (`presentation.json`, keyed by stable `Slide.id`) and **Templates** only; Songs stay template-driven from `lyrics.txt`, and a song's context menu offers **`"Convert to Presentation…"`** to unlock per-slide editing.
  - Live-edit safety preserved: edits preview in the editor/inspector and commit to live audience output on **re-select** (with explicit UI badge).
  - Verify: **[auto]** per-slide override merge + z-order operations; **[manual]** design a custom multi-box slide with shapes, image, and styled text → renders identically on Output.

- **M10 — Stage Layout Editor & Countdown Engine**
  - TopBar `Stage` mode (`StageMode` reusing snapping drag/resize canvas + add-item palette) + `CountdownPanel` and Bottom Bin `TimersTab` (Countdown, Countdown-to-Time, Elapsed timer, and System Clock list + live duration/nudge `-1m / +1m / +5m`, overlay placement, and per-display `Output`/`Stage`/`Overrun` show toggles). Timers use `OutputState.timers: Vec<TimerState>` anchors; every window computes display time locally (zero per-second tick IPC); MVP ships fixed built-in timer rows, user-created N-timer CRUD is post-MVP.
  - Verify: **[auto]** countdown/timer state machine & zero-hold math; **[manual]** rearrange Stage layout + run target-time & duration countdowns.

- **M33 — Reliability: Undo/Redo, Autosave, Backup/Restore & Crash Recovery** *(Pulled into MVP)*
  - `history_state`: bounded command-pattern **Undo/Redo stack** (`Ctrl/Cmd+Z`, `Ctrl/Cmd+Shift+Z` / `Ctrl+Y` + `Edit` menubar) covering Rich Slide Editor, Template Editor, Quick Edit, Song Arrangement, and all **Service Plan / Playlist modifications** (add, remove, drag/button reorder, duplicate, edit note, rename playlist). *(In `presenting-app` the core stack + `EditMode` wiring was pulled forward with `M9`, `SlideEditor` wired in `M23`; rs may do the same.)*
  - Debounced **Autosave** (`settings.autosave_interval_ms`, default 1500ms) routed through `infra::json` so its self-write map suppresses self-reload.
  - `services::backup`: automatic **rotating backup archive** on clean app close (`.zip` of canonical text/JSON only: `songs/`, `presentations/`, `playlists/`, `templates/`, layout folders, `*.json` settings; excludes `media/`, `bibles/`, `library.sqlite`; written to `<appData>/backups/`, retaining `settings.backup_keep_n`, default 10) + `File ▸ Backup Library Now…` (with `"Include media"` checkbox) and `File ▸ Restore Backup…` modal.
  - **Crash Recovery**: write lightweight `session.recovery.json` on `OutputState`/playlist transitions, cleared on clean exit; on unclean restart, restore open playlist + offer one-click resume of last output state via non-blocking banner. Latch the startup recovery check once in `crates/app` **before** any Control state can write `session.recovery.json`, and gate recovery writes on that check having finished (from `presenting-app` Lessons 2026-12-14: an early autosave wrote the file and was read back as a fake crash).
  - Verify: **[auto]** undo/redo command stack + backup rotation keep-N + crash-recovery state detection; **[manual]** undo/redo 10 slide & playlist edits; force-kill app mid-service → relaunch recovers service cleanly; create & restore a backup.

---

### Phase 3 — Wireless Remote, Multi-Screen, Overlays, Search, Transfer & Cross-Platform MVP Sign-Off

- **M18 — Wireless Server & PIN-Gated Remote** *(Pulled into MVP; first in Phase 3)*
  - `crates/remote-server`: LAN-bound `axum` HTTP + WebSocket server (`settings.remote.port` default `7777`, default off), 4–8 digit PIN auth → session token, brute-force rate-limit & temporary lockout, LAN URL + **QR code** modal/popover in Control, serving `remote-web/` SPA (next/prev, show states, layer clears) via `RemoteCommand`. Plaintext HTTP/WS, LAN-only, documented as a trust boundary (recommend dedicated A/V VLAN); QR popover includes a network-interface picker, plus `"Revoke all remote sessions"` in both QR popover and `Settings ▸ Remote`.
  - Verify: **[auto]** PIN auth, token expiry, lockout rate-limiter, and subnet binding tests; **[manual]** scan QR on phone → enter PIN → drive live slides & show states over Wi-Fi.

- **M19 — Remote Library/Playlist Browse, Add & Overlay Control** *(Pulled into MVP; second in Phase 3)*
  - Extend `remote-web/` SPA: browse/trigger service playlist items (tap = go live on slide 1), search songs and Bible passages *(song title/author search first; upgrades to FTS5 lyric body search in `M15`)*, start/pause/reset countdown *(ticker toggle hooks in with `M14`)*, live read-only current/next slide monitor. Presentations are not searchable or addable from the phone *(dropped 2026-12-14)*.
  - **Tabbed layout** *(decided 2026-12-14 in `presenting-app`; follows the implemented M18 remote, not the FigCraft `Wireless Phone Remote` / `Add Song` / `Add Bible Verse` frames)*: monitor, `Prev`/`Next`/`Next Section`, and `SECTIONS` always visible; below them a tab bar `Control | Service | Song | Bible` (`Control` = show states, layer clears, countdown). At `>= 700px` there are no tabs: `Control` content sits in a right icon rail and the Service plan is always shown (left column beside the monitor at `>= 1024px`; under the monitor at `700–1023px`), with `+ Song` / `+ Bible` header buttons opening the Song and Bible panels as modal prompts.
  - **Add to service from the phone**: `Song` tab searches the library with `+ Add` per result; `Bible` tab takes a reference (e.g. `John 3:16–18`) + translation, previews the verses, and adds the range as **one** playlist item. Inserted after the live item (at the end when nothing is live); the tab header shows the slot (`AFTER 02` / `AT END`). Reads (song search, translations, passage preview) are WS request/response answered by `remote-server`; writes are a single add command that Control performs as one undoable `control_state` action, and the new playlist reaches the remote via a service snapshot push.
  - Verify: **[auto]** remote WS message → `control_state` action routing incl. add-song / add-passage (insert slot, invalid/unknown reference rejected, missing song id rejected); **[auto-e2e]** headless WS/HTTP remote client drives Control → Output and adds a song and a passage; **[manual]** full phone-operated service run.

- **M12 — Multi-Screen Audience Outputs**
  - Spawn independent `output-1`, `output-2`, … windows across monitors; per-screen configuration in Settings (`templateId`, `background` override, `enabled`, `safeAreaPct`; `translation` slot ready for `M26`), resolved by Control into `OutputState.screen_overrides`; each `output-N` window merges its own slice before rendering and stays a pure render sink.
  - Verify: **[auto]** per-screen state resolution; **[auto-e2e]** 2 output windows receive synchronized content with distinct templates; **[manual]** projector + livestream lower-third screen run simultaneously.

- **M13 — Global Countdown Overlay**
  - Top-most countdown overlay across Audience Outputs (`OutputState.timers` entries with `show_on_output: true`; local anchor computation), holding/blinking `00:00` + optional `endMessage` until cleared.
  - Verify: **[auto]** overlay transition & hold-at-zero state tests; **[manual]** overlays all outputs & syncs with Stage.

- **M14 — Running-Message Ticker**
  - `TickerPanel` + `messages.json` saved presets; smooth 60fps `wgpu` marquee scroll or static banner (top/bottom, configurable speed/style), plus the ticker toggle in the `M19` remote SPA.
  - Verify: **[auto]** saved-messages CRUD + ticker slice diffing; **[manual]** smooth 60fps marquee scroll over live video background.

- **M15 — Instant Full-Text Search (SQLite FTS5)** *(Pulled into MVP)*
  - `services::search`: `library.sqlite` FTS5 index over **Songs** (title, author, tags, lyric body) and **Presentations** (title, tags, slide text) tokenized with `unicode61 remove_diacritics 2` and NFC-normalized queries (`kasih` = `Kasih` = `kásih`); incremental update on save + background startup check + manual `Rebuild Search Index` in Settings, also upgrading the `M19` remote search endpoint to FTS5.
  - Instant debounced search bar (`/` or `Ctrl/Cmd+F` focuses library search).
  - Verify: **[auto]** diacritic/case folding + ranking + incremental reindex tests; **[manual]** sub-50ms as-you-type lyric & presentation body search across 1,000+ items.

- **M33.4 — Portable Machine Transfer, Cloud-Sync Relative Paths & Service Bundle Export/Import** *(added 2026-12-14)*
  - **Portable relative media paths (cloud-sync safe)**: store library-relative paths (`media/<rel>`) for in-folder media across `media.json`, `settings.library.json` (`logoMedia`, `emptyBackground`), `songs/*/song.json` (`slideBackgrounds`, `lastBackground`), and `presentations/*/presentation.json`, backward-compatible with legacy absolute paths, so a Dropbox / Google Drive / Syncthing library works across Windows, macOS, and Linux at once (D28).
  - **Full Machine Transfer (`File ▸ Transfer Library…`, export & import archive)**: one `.zip` with `transfer-manifest.json` bundling the canonical library + `media/` (pulling in referenced outside-folder media) + optional user-imported `bibles/*.sqlite`; never overwrites the target's `settings.machine.json`; rewrites legacy absolute OS paths (and `media://local/...` URLs written by `presenting-app`) to the target `<library>/media/`, resets `mediaFolder: null`, and offers a dry-run preview with conflict policy (`Merge · Keep Newer`, `Overwrite Conflicts`, `Replace Library`).
  - **Single Service Bundle (`ServicePanel ▸ Export Service Bundle…` / `File ▸ Import Service Bundle…`)**: one Service Plan plus only its referenced songs, presentations, templates, stage layouts, and media in a compact `.zip`, so volunteers prep on a home laptop and merge onto the booth PC without replacing the library.
  - Verify: **[auto]** cross-OS (`win32` ↔ `posix`) relative path normalization & legacy absolute/`media://` remapping, merge/overwrite/replace logic, single-service dependency closure & bundle round-trip, zip-slip path-traversal rejection; **[auto-e2e]** export Full Transfer & Single Service Bundle from profile A (`TempDir` A) and import into clean profile B verifying songs, presentations, playlists, and media render with zero `missingOnDisk`; **[manual]** prep a service with media on Computer A, transfer to Computer B, run live without relinking a file. Archives must be byte-compatible with `presenting-app` exports.

- **M42 — Cross-Platform MVP Pass & Packaging (Windows + macOS + Linux)** *(Pulled into MVP)*
  - Verify single Rust workspace across **Windows (`x64`/`arm64` NSIS / MSI)**, **macOS (Universal `.dmg`, inset traffic-light titlebar, `Cmd` accelerators, Apple notarization config)**, and **Linux (`AppImage` / `.deb`, Wayland/X11 multi-monitor fullscreen & native media runtime bundling)** via `cargo-packager` / release scripts + GitHub Actions CI matrix.
  - Verify: **[auto]** platform shortcut/path helpers (`Cmd` vs `Ctrl`, POSIX vs Win32 paths); **[manual]** install & run packaged builds on Windows, macOS, and Linux — multi-window output, native video playback, offline fonts, pre-built Bibles, dark context menus, and LAN remote all pass.

---

### Post-MVP Roadmap (Phases 4–10)

#### Phase 4 — Extended Bible & Theme Ecosystem
- **M16 — Bible FTS5 Text Search & XML Import** (Zefania / OSIS / USFX → `.sqlite` with progress bar).
- **M16.1 — Bible Extras** (parallel side-by-side translations, reading plans / verse-of-day, search history, red-letter styling).
- **M17.1 — Global Themes & Template Inheritance** (`themes/*.json` cascading tokens across child templates).
- **M17.2 — Library Power Tools** (duplicate song detection/merge on import, multi-select bulk tag/edit, usage stats).

#### Phase 5 — Live Capture, Full Audio & Shortcut Polish
- **M20 — Live Video Capture Background** (native webcam & HDMI capture card feed via `nokhwa` / GStreamer on Outputs; lightweight placeholder in Control inline preview).
- **M21 — Full Audio Bin & Queue** (`AudioTab`, multi-track playlists, `crates/audio` gain-ramp crossfades/fades, loop/shuffle, cue points).
- **M22 — Shortcut Editor Polish** (conflict detection, category grouping, export/import keymaps, reset-to-defaults).

#### Phase 6 — Musician & Bilingual Pro Features + Legacy Imports
- **M23.1 — Confidence Layout Editor** (interactive drag/resize editor for `Confidence` screen items including `chords`).
- **M24 — Per-Slide Speaker Notes** (visible on Stage/Confidence & Remote, hidden on Audience Output). Song notes are inline `lyrics.txt` directives `@note: <text>` on their own line, stripped from audience output like `[Chord]`; a lyric line starting with a literal `@` is written `\@`. `core::lyrics` parser & `serialize_lyrics` round-trip `@note:` and `\@`.
- **M24.1 — Timed / Auto-Advance Slide Sequences** (per-slide `dwellMs` + loop). Song dwell is inline `@dwell: <ms>` (same stripping, `\@` escape, and parser/serializer round-trip); Presentations store `dwellMs` in `presentation.json`.
- **M25 — ChordPro, Key & Instant Transpose** (inline `[Chord]` parsing, `±semitones` + capo persisted in `song.json`, rendered exclusively on Confidence/Stage).
- **M26 — Multi-Translation Lyrics** (per-screen language assignment + stacked bilingual slides).
- **M27 — Open Format Song/Deck Imports** (OpenLyrics, OpenSong, OpenLP XML, PPTX text extraction, bulk `.txt`).
- **M27.1 — Proprietary Imports (Best-Effort)** (ProPresenter 6/7 `.pro6`/`.pro` Protobuf, EasyWorship).

#### Phase 7 — Broadcast Overlays, Geometry, Backgrounds & Show Control Extras
- **M28 — Urgent / Nursery Alerts** (styled auto-dismissing banner independent of ticker).
- **M29 — Lower-Thirds & Props** (toggleable named graphic/title overlays).
- **M30 — Pre-Service Announcement Loop** (timed auto-cycling playlist before service).
- **M31 — Output Geometry & Warping** (aspect/resolution overrides, multi-monitor screen spanning, keystone/corner-pin, edge mask, color correction, rotation — native `wgpu` shaders in `crates/stage`).
- **M32 — Output Video Transport & In/Out Trim** (live output play/pause/seek, scrub bar, non-destructive in/out trim points, playback speed).
- **M32.1 — Solid, Gradient & Animated Motion Backgrounds** (color/gradient picker + procedural animated WGSL motion presets).
- **M33.1 — Service Playlist Polish** (section headers in service plan, PDF/print setlist export, duplicate-service templates).
- **M33.2 — Preview → Take Studio Mode** (optional preview/program bus split with explicit `Take / Go`).
- **M33.3 — Freeze (Hold) Audience Frame** (freeze live output while operator preps elsewhere).

#### Phase 8 — Broadcast I/O, Hardware Triggers & Dockable Studio Workspace
- **M34 — NDI Output** (native `crates/io` NDI SDK FFI reading GPU frames from `crates/stage` with zero kernel drivers).
- **M34.1 — OBS Recording Workflow & Audio Device Routing** (native OS audio output-device selector in `crates/audio` + documented zero-overhead OBS NDI/recording workflow).
- **M35 — MIDI & OSC Triggers** (bi-directional `midir` MIDI note/CC and `rosc` OSC message mapping).
- **M35.1 — Hardware Presenter Clicker Rejection (per-device, native)** (decided 2026-12-11; tier 2 of D26, tier 1 ships in `M11`): `crates/io` module identifying the input device per keystroke (Windows Raw Input `WM_INPUT` without admin, macOS `IOHIDManager` with Input Monitoring permission, Linux `evdev` with input-group access) so a clicker sending `ArrowLeft`/`ArrowRight`/`Space` is rejected while the operator's keyboard keeps working; Settings device list + "press a clicker button to identify" flow.
- **M36 / M36.1 — Local Presentation HTTP/WS API + Stream Deck / Companion** (works plugin-free via HTTP/Hotkey in `M36`; dedicated Stream Deck integration in `M36.1`).
- *(Open Decision — candidate `M36.2`)* **Local CLI and/or MCP Server for AI Integration** — thin local adapter over `M36` (and/or `crates/services` directly) letting external AI assistants connect while the app stays 100% offline and model-agnostic; surface, live-safety tiers, headless vs running-app mode, and timing open in [PHASES.md](PHASES.md#ai-integration-surface-cli-andor-mcp-server-open--logged-2026-12-12).
- **M37 — Desktop/Window Capture & Web/URL Backgrounds** (native OS screen/window capture + optional embedded WebView `wry`/CEF for live URL layers, or deferred if keeping zero WebView dependencies).
- **M38 — Operator Profiles & CCLI Reporting** (per-venue/operator settings profiles + exportable CCLI song usage logs).
- **M38.2 — Dockable & Floating Workspace System (Adobe / OBS / VS Code Style)**
  - Upgrade `WorkspaceLayout` (consuming `M1` `PanelRegistry`) to a full **dockable split-tree & tab-group manager**: drag any panel tab (`Songs`, `Presentations`, `Service`, `Slides`, `Preview`, `Inspector`, `Bible`, `Media`, `Audio`, `Timers`, `Templates`, `Slide Layers`; Bottom Bin's 7 tabs are `Songs · Presentations · Media · Bible · Audio · Templates · Timers`) to split top/bottom/left/right, group as tabs, collapse to icon rails, or **tear off into secondary floating OS windows**.
  - Ship built-in workspace presets (*ProPresenter Default*, *Volunteer Simple*, *FreeShow Classic*, *Dual-Screen Operator*) + user-saved custom workspaces under `Window ▸ Workspaces`.
  - Verify: **[auto]** dock-tree split/merge/serialize/restore state tests; **[manual]** drag panels into custom splits, tear off Media Bin to second monitor, save & switch workspace presets.

#### Phase 9 — Optional Online Integrations (Core Remains 100% Offline)
- **M39 — Planning Center Online Import** (import service order → Playlist via `reqwest`).
- **M40 — SongSelect / CCLI Online Import**.
- **M41 — Stock Media Integration** (Pexels/Unsplash search & download into `mediaFolder`).

#### Phase 10 — Release Engineering, Localization & Accessibility Polish
- **M43 — Auto-Update & Code Signing** (offline-safe opt-in update check + signed installers across Win/Mac/Linux).
- **M44 — Full UI Localization (i18n), High-Contrast Theme & Performance Audit**.
- **M45 — Extended Community Bible Importers (Beblia XML & OpenLP `.sqlite`, User-Imported Only)**: user-side importers converting Beblia XML (`https://github.com/Beblia/Holy-Bible-XML-Format`, `<bible><testament><book number>`, with built-in localized English + Indonesian `Kejadian`–`Wahyu` 66-book name/alias tables since Beblia XML omits book names) and OpenLP `.sqlite` Bible files (e.g. user-supplied Indonesian TB/TJL packages) into the shared `M4`/`M16` FTS5 `.sqlite` schema. Indonesian translations are strictly user-imported (never bundled in the `GPL-3.0` repo).

---

## Explicit Non-Goals
- DMX / stage-lighting console control.
- Full timeline non-linear video editing (only in/out trim + transport in `M32`).
- Independent per-screen slide content (all Audience Outputs display the same `SlideContent` synchronized via `OutputState`, differing in template/background/geometry/translation).
- Mandatory cloud accounts or telemetry — **every core workflow works 100% offline forever**.
