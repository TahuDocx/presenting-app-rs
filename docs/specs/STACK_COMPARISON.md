# STACK_COMPARISON.md

Native Rust GUI and media stack comparison for **`presenting-app-rs`** — a native Rust port of `./presenting-app` targeting **Windows, macOS, and Linux** (`GPL-3.0`, offline-first, `M0`–`M44`).

- Architecture & workspace DAG: [DEPENDENCIES.md](DEPENDENCIES.md)
- Full milestone build plan: [PLAN.md](PLAN.md)
- Visual tokens & 22-primitive UI library: [DESIGN.md](DESIGN.md)

---

## 1. Recommendation Summary

- **Overall Pick — Slint (`wgpu` + Skia) + Rust**: Best balance of broadcast-grade typography (Skia text shaping, stroke, shadows, CJK/international scripts), solid Windows/macOS/Linux multi-window support, `GPL-3.0` license alignment (dual GPLv3 / commercial matches this repo's `GPL-3.0`), and direct `wgpu` texture interop (`Image::try_from(wgpu::Texture)` + `set_rendering_notifier`) for the 1920×1080 `Preview == Output` stage.
- **100% Pure-Rust Pick — Iced (`wgpu`)**: Best if avoiding any UI DSL (`.slint`) is a hard requirement. Elm architecture (`Model / Message / Update / View`) maps cleanly to `OutputState` one-way dataflow, and `iced::widget::shader` integrates natively with `wgpu` without unstable flags. Tradeoff: higher boilerplate for 22 primitives + dark nested context menus, `cosmic-text` stroke/shadow requires custom stage passes, and `0.x` API churn.
- **Studio-Chrome / Docking Runner-Up — GPUI + `gpui-component`**: `gpui-component` ships 60+ studio widgets, dark context menus, and a built-in dock/tiles system (solving `M38.2` almost out of the box). **Risk**: Zed's GPUI uses its own platform backends (Metal/Vulkan/DirectX) rather than `wgpu`, making custom 1920×1080 video/keystone shaders (`M31`) and GPU readback for NDI (`M34`) significantly harder, and standalone Windows support has historically lagged macOS and Linux.

---

## 2. Reality Check vs Electron (`./presenting-app`) & Tauri 2 (`Presenter-App` v2)

### Why Tauri 2 Was Already Rejected in `Presenter-App` (v2 → v3)
- `Presenter-App` v2 used Tauri 2 (Rust + Svelte 5) and was abandoned in [PLAN.md](PLAN.md) because OS WebViews diverge across platforms (**WebView2** on Windows, **WebKit** on macOS, **WebKitGTK** on Linux): codec support differs per OS, drag-and-drop/window-chrome quirks persist, and keeping two languages in sync across IPC adds friction without solving Chromium's memory overhead on Linux/macOS.
- Moving to **true native Rust** eliminates WebViews completely (no Chromium, no WebView2/WebKitGTK drift) while staying single-language Rust across backend, stage compositor, and desktop UI.

### Genuine Wins Over Electron
1. **Memory & Cold Start**: ~50–120 MB RSS instead of ~400–800 MB+ across Control + Output + Stage + Confidence windows; sub-second startup on low-spec booth PCs.
2. **Unified GPU Stage (`Preview == Output`)**: One `wgpu` 1920×1080 render pipeline renders to offscreen textures or shared swapchains for inline preview, slide thumbnails, Audience `output-N` windows, keystone/corner-pin warping (`M31`), procedural motion shaders (`M32.1`), and NDI frame readback (`M34`).
3. **Direct Hardware Video Decode**: `gstreamer-rs` or `ffmpeg-next` decodes `.mov`, ProRes, MKV, HEVC/H.265, and MP4 directly into GPU textures — removing the forced Chromium transcode wall (`M5` can play directly and keep FFmpeg transcode optional for problematic/high-bitrate clips).
4. **Native Broadcast I/O (`M34`–`M35`)**: Direct Rust FFI to NDI SDK, `midir` (MIDI), `rosc` (OSC), and native audio device selection (`M34.1`) without Node.js `napi-rs` bridges.
5. **Single Binary / Clean Packaging**: `rusqlite` bundles SQLite + FTS5 natively (`M4`, `M15`) with zero ABI mismatch between test runners and runtime.

### Real Costs & Counter-Facts (What You Absorb)
1. **No Free `<video>` Tag**: You must build and maintain hardware-assisted video decode → `wgpu::Texture` upload + A/V clock sync + looping (`gstreamer-rs` or `ffmpeg-next` + `crates/audio`).
2. **No Radix UI / CSS Grid**: Building all 22 primitives (`M0.2`), portaled dark `<ContextMenu>` with submenus on every row and text input, and drag-resizable studio splitters (`M1`) requires explicit widget work.
3. **`M37` Web/URL Backgrounds**: Pure native GUIs cannot embed live web pages without adding an embedded WebView (`wry` / CEF) or cutting/deferring `M37` URL layers.
4. **LAN Wireless Remote (`M18`–`M19`)**: Phones connect over a browser; `crates/remote-server` (`axum` + WebSocket) still serves a minimal static HTML/JS/CSS SPA (`remote-web/`).
5. **Token Sync**: `../presenting-app/src/renderer/tokens.css` defines the design tokens. A small codegen script (`tokens.css` → Rust `theme.rs` / `.slint` tokens) is needed to keep the 1:1 token contract intact.

---

## 3. Full Stack Comparison Matrix (`M0`–`M44`)

| Stack | Multi-Window Fullscreen (`M7`, `M8`, `M12`) | 1920×1080 Video + `wgpu` Stage (`M0.1`, `M5`, `M31`) | Broadcast Typography (Stroke, Shadow, CJK) | Studio Chrome, Context Menus & Docking (`M0.2`, `M1`, `M38.2`) | Win / Mac / Linux Maturity | License vs `GPL-3.0` | Verdict |
|---|---|---|---|---|---|---|---|
| **Slint** (`wgpu` + Skia) | Native multi-window via runtime | `Image::try_from(wgpu::Texture)` + `set_rendering_notifier` (`unstable-wgpu-*` feature pinned) | **Best** — Skia shaping, custom `.ttf`/`.otf`, crisp stroke/shadow | Clean `.slint` widgets + live preview; custom dock tree needed for `M38.2` | Mature on all 3 | **GPL-3.0** / Commercial (exact match) | **Best overall** for studio polish + Skia stage |
| **Iced** (`wgpu`) | First-class (`window::spawn`), Elm messages map 1:1 to `OutputState` | Native `wgpu` (`iced::widget::shader`) — cleanest custom stage, keystone, and shader pipeline | Good (`cosmic-text`), stage text stroke/shadow needs custom GPU pass | High boilerplate for 22 primitives + nested context menus; `pane_grid` splits only (no floating dock) | Solid on all 3 (COSMIC DE stack) | MIT | **Best 100% pure Rust**; slower UI iteration, `0.x` API churn |
| **GPUI + `gpui-component`** | Built for heavy multi-window desktop apps (Zed) | **Hardest** — no `wgpu` (Zed internal Metal/Vulkan/DirectX); video texture upload & `M31` keystone painful | Great (CoreText / DirectWrite / FreeType) | **Best** — 60+ studio widgets, dark context menus, built-in dock/tiles (`M38.2` near-free) | Mac/Linux solid; Windows standalone rougher | Apache-2.0 / GPL | **Best studio UI**, high risk on video/keystone stage & Windows |
| **egui** (`eframe` + `wgpu`) | Multi-viewport supported; Wayland positioning & macOS Spaces fullscreen quirks; immediate-mode CPU cost | Easy `wgpu` paint callback | **Weakest** — no HarfBuzz/complex scripts; weak typography polish vs the React app | Fast prototype; `egui_dock` gives `M38.2` free | Win best; Wayland/Mac caveats | MIT / Apache-2.0 | **Skip** — reads like a dev tool, not ProPresenter |
| **Qt 6 + `cxx-qt`** (hybrid reference) | Gold standard (OBS Studio uses Qt) | Qt Multimedia / RHI / FFmpeg built-in | Battle-tested | Native menus, shortcuts, and mature docking libraries | Gold standard on all 3 | LGPL / GPL | Strongest AV stack, **not pure Rust** (C++/Qt build & FFI weight) |
| **Tauri 2** (baseline ref) | OS WebViews | WebView codec divergence | WebView CSS | Reuse React/Radix directly | WebView2 / WebKit / GTK drift | MIT / Apache-2.0 | **Rejected** in `PLAN.md` (not native UI) |

### Immature / Watchlist Crates (Not Recommended for `M0`–`M44`)
- **`Floem`** (Lapce ecosystem): Fine-grained reactivity and `wgpu`/Vello backend, but smaller widget ecosystem and unstable multi-window ergonomics for a 45-milestone app.
- **`Xilem` / `Masonry`**: Promising Linebender architecture (`Vello` + `Parley`), still early API/experimental for production multi-monitor studio software in 2026.
- **`Dioxus Native` / `Blitz`**: HTML/CSS subset rendered via Vello; still maturing on complex desktop context menus, multi-window routing, and custom GPU video textures.

---

## 4. Absolute + / - Breakdown per Stack

### A. Slint (`wgpu` + Skia)
- **How it maps to `presenting-app-rs`**:
  - `M0.2` (22 primitives): `.slint` declarative components match the React component/variant/token structure cleanly; token sync can generate a `tokens.slint` file directly.
  - `M1` / `M38.2` (Studio shell & docking): Clean split containers for MVP ProPresenter layout; `M38.2` requires implementing a Rust-backed split-tree state driving `.slint` repeater/window definitions.
  - `M5` / `M7` / `M12` / `M31` (Video + Multi-window + Keystone): Requires `BackendSelector::new().require_wgpu_*()` (`unstable-wgpu-*` feature, so pin exact Slint + `wgpu` patch versions in `Cargo.lock`). Decoded video frames stay on GPU as `wgpu::Texture` wrapped via `slint::Image::try_from`, or drawn directly in `set_rendering_notifier` for keystone/warping shaders.
- **Absolute +**:
  - Skia text shaping, stroke, drop-shadow, and CJK/international script parity across all OSes.
  - Dual `GPL-3.0` / commercial license matches `presenting-app-rs` (`GPL-3.0`) with zero licensing friction.
  - Mature Windows, macOS, and Linux multi-window runtime plus built-in AccessKit accessibility support.
  - Direct `wgpu::Texture` interop (`Image::try_from`, `set_rendering_notifier`) keeps `Preview == Output` on the GPU.
  - Live `.slint` preview tooling and straightforward `tokens.css`-to-`tokens.slint` variable generation.
- **Absolute -**:
  - Not 100% pure Rust — introduces the `.slint` declarative DSL alongside Rust state/logic.
  - `wgpu` integration sits behind `unstable-wgpu-*` feature flags, pinning you to Slint's exact `wgpu` version.
  - No built-in OBS/Adobe floating dock-tree (`M38.2` split/tear-off host must be engineered).
  - Complex 2D slide-canvas editor (`M23`) and nested portaled context menus require custom `.slint` + Rust plumbing.
  - Any future closed-source commercial derivative would require purchasing a Slint commercial license.

### B. Iced (`wgpu`)
- **How it maps to `presenting-app-rs`**:
  - `M0.1` (`OutputState`): Iced's Elm `update(Message)` + `view(window_id)` enforces one-way state flow at the type level — secondary `output-N`, `stage`, and `confidence` windows are pure `view()` projections of `OutputState`.
  - `M5` / `M31` / `M32.1` (Video + Stage Shaders): `iced::widget::shader::Program` gives direct WGSL fragment/vertex pipelines inside the same `wgpu` device, ideal for multi-layer alpha transitions, keystone corner-pinning, and procedural motion backgrounds.
  - `M0.2` / `M1` / `M38.2`: Must build custom overlay widgets for `ContextMenu` (nested submenus), `Menubar`, and `Select`, and build a custom dock tree beyond `pane_grid` for `M38.2` floating windows.
- **Absolute +**:
  - 100% pure Rust (zero UI DSL, zero C++ SDK or FFI toolchain).
  - Permissive MIT license with zero dual-licensing constraints.
  - Elm architecture (`State -> Message -> update -> view`) enforces one-way `OutputState` flow in the type system.
  - First-class multi-window lifecycle (`window::spawn`) and native `iced::widget::shader` WGSL pipelines for `M31` keystone and `M32.1` motion shaders.
  - `cosmic-text` provides solid Unicode shaping and font fallback out of the box.
- **Absolute -**:
  - High UI boilerplate for dense studio forms, tabs, inspectors, and modals.
  - No built-in dark nested `ContextMenu`, `Menubar`, or floating dock-tree (`M0.2` 22 primitives and `M38.2` must be built mostly from scratch or thin community crates).
  - Stage text outline/stroke and drop-shadows require custom `wgpu`/Vello shader passes rather than Skia primitives.
  - Frequent breaking API changes across `0.x` releases increase upgrade maintenance across a 45-milestone roadmap.

### C. GPUI + `gpui-component`
- **How it maps to `presenting-app-rs`**:
  - `M0.2` / `M1` / `M38.2`: `gpui-component` already provides dark-themed studio inputs, tables, tabs, resizable panels, `ContextMenu` with focus retention inside text inputs, and a serializable `DockArea` / `Tiles` system.
  - `M5` / `M31` / `M34` (**Major Gap**): GPUI does not expose `wgpu`. Integrating hardware-decoded video frames, arbitrary per-screen 1920×1080 warping shaders, and NDI GPU readback requires writing per-backend graphics code (Metal on macOS, Vulkan on Linux, DirectX on Windows) or CPU frame blitting.
- **Absolute +**:
  - Fastest path to ProPresenter/VS Code-grade studio chrome (`gpui-component` ships 60+ studio widgets, dark `ContextMenu` keeping text-input focus, and serializable `DockArea`/`Tiles` solving `M38.2` near-free).
  - High-frame-rate (120fps) GPU-accelerated UI rendering with native OS text shaping (CoreText / DirectWrite / FreeType).
  - Multi-window workspace architecture proven at scale in Zed.
- **Absolute -**:
  - No `wgpu` backend (uses Zed's internal Metal/Vulkan/DirectX layers) — hardware video textures, `M31` keystone shaders, and `M34` NDI GPU readback require per-OS graphics code or slower CPU blitting.
  - Standalone Windows support lags macOS and Linux (rendering edge cases and rougher platform integration).
  - Tight coupling to Zed's fast-churning internal crates outside `crates.io` stability guarantees.

### D. egui (`eframe` + `wgpu`)
- **Absolute +**:
  - Fastest Rust GUI to prototype and iterate.
  - `egui_dock` / `egui_tiles` provide `M38.2` docking, splits, and tab groups out of the box.
  - Straightforward `wgpu` paint callbacks for embedding custom 1920×1080 stage/shader passes; permissive MIT / Apache-2.0 license.
- **Absolute -**:
  - Immediate-mode UI looks like a developer debug tool and fights pixel-for-pixel parity with the React studio polish.
  - Lacks HarfBuzz/complex script shaping and broadcast-grade typography natively; weak screen-reader/accessibility support.
  - Multi-viewport hits Wayland positioning limits, macOS Spaces fullscreen conflicts, and N× CPU cost unless viewports are carefully deferred with thread-safe state sync.

### E. Qt 6 + `cxx-qt` (Hybrid Reference)
- **Absolute +**:
  - Gold-standard Windows, macOS, and Linux multi-monitor fullscreen reliability (proven by OBS Studio).
  - Mature Qt Multimedia / FFmpeg integration, QML hardware compositor, native menus, shortcuts, and battle-tested docking libraries — zero gaps on broadcast AV requirements.
- **Absolute -**:
  - Not pure Rust — pulls the full C++/CMake/Qt 6 SDK toolchain, slower cross-platform CI builds, and heavier runtime installers.
  - Maintains a C++/Rust FFI boundary (`cxx-qt`) and requires careful LGPL/GPL dynamic-linking compliance.

### F. Tauri 2 (Rejected Baseline Reference)
- **Absolute +**:
  - Reuses existing HTML/CSS/React/Radix UI primitives, `<video>` tag, and `tokens.css` directly with minimal binary footprint on paper.
  - Keeps SQLite (`rusqlite`), FFmpeg, and LAN server in Rust.
- **Absolute -**:
  - Not native UI — relies on diverging OS WebViews (WebView2 / WebKit / WebKitGTK) with inconsistent video codecs, drag-and-drop, and multi-monitor fullscreen quirks (already rejected in `Presenter-App` v2 → v3).
  - Keeps a two-language Rust + TypeScript IPC boundary and forces browser-lockdown workarounds.

---

## 5. Decoupled Shared Rust Core & Media Pipeline

All business logic, persistence, audio, and stage math stay decoupled from the UI crate (Slint, section 6) in lower-rank Cargo crates ([DEPENDENCIES.md](DEPENDENCIES.md)):

| Subsystem | Recommended Crates | Role in `presenting-app-rs` |
|---|---|---|
| **Pure Core (`crates/core`)** | `serde`, `serde_json`, `unicode-normalization` | `OutputState`, `Song`, `Presentation`, `lyrics.txt` parser/serializer, `output_diff`, `geometry`, `autofit`, `migrate` |
| **SQLite + FTS5 (`crates/infra`)** | `rusqlite` (`bundled`, `fts5`) | `kjv.sqlite`, `web.sqlite`, `library.sqlite` (`unicode61 remove_diacritics 2`) |
| **Config, Paths, Logs, Watcher** | `directories`, `thiserror`, `tracing`, `tracing-appender`, `notify`, `zip` | 2-phase `DataPaths`, atomic JSON + self-write map, rotating logs, library watcher, `.zip` backups |
| **Video Decode (`crates/infra`, `crates/stage`)** | the `ffmpeg` program through a pipe (chosen 2026-12-27, D31) | `infra::video_reader` decodes on the processor and sends RGBA pictures, `stage::video` shows each at its time, `infra::media_still` makes the thumbnail posters |
| **Fallback Transcode (`M5`)** | the `ffmpeg` and `ffprobe` programs | Optional background transcode to H.264 MP4 for ultra-heavy ProRes/raw camera clips |
| **Audio (`crates/audio`)** | `cpal`, decoded by `ffmpeg` (chosen 2026-12-26, D30) | Single Control-owned audio engine: gain-ramp fades, crossfades, output device routing (`M34.1`) |
| **LAN Remote (`crates/remote-server`)** | `axum` (HTTP + WebSocket), `tokio`, `qrcode` | PIN-gated LAN phone remote serving minimal static `remote-web/` SPA |
| **Broadcast I/O (`crates/io`, Phase 8)** | NDI SDK FFI, `midir`, `rosc` | NDI output (`M34`), bi-directional MIDI/OSC (`M35`) |

### Video Backend Absolute + / - (`crates/stage`)

The two crates that were compared before `M0`. Neither is used (D31).

- **`gstreamer-rs`**
  - **Absolute +**: Built-in hardware decode (`D3D11` / `VAAPI` / `VideoToolbox`), A/V clock synchronization, seek/loop/in-out trim (`M32`), and live capture (`M20`) pipelines out of the box.
  - **Absolute -**: Heavier cross-platform runtime DLL/plugin bundling on Windows and macOS, plus steeper GStreamer pipeline debugging.
- **`ffmpeg-next`**
  - **Absolute +**: Single FFmpeg dependency shared with `M5` probe/transcode, broad codec coverage (`ProRes` / `HEVC` / `MKV` / `MOV`), and cleaner static-style packaging.
  - **Absolute -**: You must build and maintain your own A/V clock sync, frame-pacing queue, hardware-surface-to-`wgpu` upload, and seek/loop state machine.

---

## 6. Pre-`M0` Decision Gate (Closed)

Both choices are made:

1. **Desktop UI Crate (`crates/ui`)**: Slint 1.19.1, chosen 2026-12-15 ([PHASES.md](PHASES.md), Phase Gate Review log).
   - [x] **Option A — Slint (`wgpu` + Skia)** *(Recommended)*
   - [ ] **Option B — Iced (`wgpu`)** *(100% pure Rust)*
   - [ ] **Option C — GPUI + `gpui-component`** *(Studio chrome & docking first; accept Windows/video risk)*
2. **Video Decode Backend (`crates/stage`)**: neither option below. `ffmpeg.exe` decodes and sends the pictures through a pipe
   (`infra::video_reader`), chosen 2026-12-27 (D31 in [DECISIONS.md](../history/DECISIONS.md)).
   - [ ] **Option A — `gstreamer-rs`** *(Built-in hardware decode, A/V clock, and media pipeline; heavier runtime installer bundling)*
   - [ ] **Option B — `ffmpeg-next` + `crates/audio`** *(Single FFmpeg dependency shared with `M5` probe/transcode; custom playback clock & GPU upload loop)*
