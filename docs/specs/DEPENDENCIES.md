# DEPENDENCIES.md

The **Cargo workspace and module dependency contract** for **`presenting-app-rs`**.
- Architecture ("what & why"): [AGENTS.md](../../AGENTS.md)
- Coding mechanics ("how to write code"): [CONVENTION.md](CONVENTION.md)
- **DEPENDENCIES.md (this file)** — the strict workspace crate DAG and intra-crate rank rules that make circular imports impossible at compile time.

---

## Core Principle

1. **Crate-Level Acyclic DAG (Enforced by Cargo)**:
   - `crates/core` (Rank 0 — pure Rust leaf: zero filesystem, SQLite, GPU, audio, network, or UI deps) may be depended on by **every** workspace crate.
   - `crates/infra` (Rank 1) depends **only** on `core`.
   - `crates/services`, `crates/audio`, `crates/stage`, and `crates/io` (Rank 2) depend **only** on `core` and `infra` — **never** on `ui`, `remote-server`, or `app`.
   - `crates/remote-server` and `crates/ui` (Rank 3) depend on `core` (plus read-only stage surface/trait or `infra` where listed below) — **never** on each other, and `crates/ui` **never** touches `rusqlite`, `std::fs` library IO, or `services` directly.
   - `crates/app` (Rank 4 — binary composition root) wires all crates together.
   - `remote-web/` (isolated static browser SPA for LAN phones) shares **only** the JSON/WS contract — **never** desktop `crates/ui`.
2. **Strictly Lower Rank Within Each Crate (`< R`)**:
   - Every `.rs` module carries a numeric **Rank** in its top `//!` module banner ([CONVENTION.md](CONVENTION.md#21-module-banner-top-of-every-rs-file)).
   - **A module at Rank `R` may import only sibling modules of strictly lower rank (`< R`)** within its crate (plus lower-rank crates).
   - The only exception is UI component composition inside `crates/ui/src/primitives/**` and `crates/ui/src/panels/**`, kept acyclic via module hygiene and review.

---

## 1. Crate Dependency Graph

```text
                ┌─────────────────────────┐
                │   crates/core (Rank 0)  │
                └────────────┬────────────┘
                             │
                ┌────────────▼────────────┐
                │  crates/infra (Rank 1)  │
                └────────────┬────────────┘
         ┌──────────┬────────┴────────┬──────────┐
         ▼          ▼                 ▼          ▼
     services     audio             stage        io (Phase 8)
     (Rank 2)    (Rank 2)          (Rank 2)    (Rank 2)
         │          │                 │          │
         │          │        ┌────────┴────┐     │
         │          │        ▼             ▼     │
         │          │  remote-server      ui     │
         │          │    (Rank 3)      (Rank 3)  │
         └──────────┴────────┬─────────────┴─────┘
                             ▼
                     crates/app (Rank 4)
                    (composition root bin)
```

---

## 2. Pure Core Crate (`crates/core/`, Workspace Rank 0 — Internal Rank 0–1)

| Rank | Module | May Import |
|---|---|---|
| **0** | `core::types` | Nothing outside `serde` / `std` — **pure domain & IPC/WS contract leaf** |
| **0** | `core::error` | `thiserror`, `serde` — `AppErrorCode`, `AppError`, `AppResult<T>` |
| **1** | `core::commands` | `core::types`, `core::error` — typed Control ↔ App / Remote command contracts |
| **1** | `core::migrate` | `core::types`, `core::error` — pure JSON `schemaVersion` migrators |
| **1** | `core::lyrics` | `core::types`, `core::error` — pure `lyrics.txt` parser & serializer (`M3`/`M11`/`M15`/`M24`/`M24.1`) |
| **1** | `core::output_diff` | `core::types` — per-layer `OutputState` slice comparison (`D21`/`D23`) |
| **1** | `core::portable_paths` | `core::js_text` — cross-OS `media/<rel>` normalization & legacy URL remapping (`M33.4`) |
| **1** | `core::transfer` | `core::media` — transfer manifest, conflict policy & preview/result contracts (`M33.4`) |
| **1** | `core::screens` | `core::types`, `core::settings`, `core::js_text` — looks of the extra audience outputs (`M12`) |
| **1** | `core::geometry` | `core::types` — fractional `(0..1)` 1920×1080 layout & snapping math |
| **1** | `core::autofit` | `core::types` — binary-search font size auto-shrink math |
| **1** | `core::group_colors` | `core::types` — section-type color mapping |
| **1** | `core::transpose` | `core::types` — ChordPro parsing & semitone/capo transposition (`M25`) |

---

## 3. Infrastructure Crate (`crates/infra/`, Workspace Rank 1 — Internal Rank 0–3)

| Rank | Module(s) | May Import |
|---|---|---|
| **0** | `infra::error` | Re-exports `core::error` + `From` conversions for OS/IO/SQLite errors |
| **1** | `infra::paths` | `infra::error`, `core::*`, `directories`, `std::path` (allow-listed root canonicalization) |
| **1** | `infra::media_probe` | `infra::error`, `core::*`, `ffprobe` CLI or native probe API |
| **2** | `infra::video_reader` | `infra::media_probe`, `core::video`, `ffmpeg` CLI (pictures of a video as RGBA through a pipe, D31) |
| **2** | `infra::json` | `infra::error`, `core::migrate`, `std::fs` (atomic temp-write + rename; owns self-write map: path → expiry, ~2 s TTL) |
| **2** | `infra::logging` | `infra::paths`, `infra::error`, `tracing`, `tracing-appender` |
| **2** | `infra::db` | `infra::paths`, `infra::error`, `rusqlite` (bundled SQLite + `PRAGMA user_version` migrations + FTS5 `unicode61 remove_diacritics 2`) |
| **3** | `infra::watcher` | `infra::paths`, `infra::json` (self-write map), `infra::error`, `notify` (ignores `*.tmp`; emits event; never calls `services`) |
| **3** | `infra::config` | `infra::paths`, `infra::json`, `infra::error`, `core::*` (`load_machine`, `load_library`, `save_machine`, `save_library`) |

---

## 4. Domain, Media, Audio & Broadcast Crates (Workspace Rank 2)

### 4.1 `crates/services/` (Internal Rank 3–4, depends on `core` + `infra`)

| Rank | Module(s) | May Import |
|---|---|---|
| **1** | `services::bible_xml` | `core::{error}`, `quick-xml` (Zefania / OSIS / USFX reader, `M16`; no files, no SQLite) |
| **3** | `services::bible` | `core::*`, `infra::{db, paths, error}` |
| **3** | `services::bible_import` | `core::*`, `infra::{db, paths, error}`, `services::{bible, bible_xml}`, `rusqlite` |
| **3** | `services::search` | `core::*`, `infra::{db, paths, json, error}`, `unicode-normalization` |
| **3** | `services::playlists` | `core::*`, `infra::{paths, json, error}` |
| **3** | `services::section_types` | `core::*`, `infra::{paths, json, error}` |
| **3** | `services::media` | `core::*`, `infra::{paths, json, media_probe, error}`, background FFmpeg transcode runner |
| **3** | `services::backup` | `core::*`, `infra::{paths, json, error}`, `zip` |
| **4** | `services::templates` | `core::*`, `infra::{config, paths, json, error}` |
| **4** | `services::settings` | `core::*`, `infra::{config, paths, error}` |
| **4** | `services::storage` | `services::search` *(declared one-way edge §7.2)* + `core::*`, `infra::{db, paths, json, error}` |
| **4** | `services::presentations` | `services::search` *(declared one-way edge §7.2)* + `core::*`, `infra::{db, paths, json, error}` |
| **5** | `services::transfer` | Lower-rank `services::*`, `core::*`, `infra::{archive, paths, json, error}` — Full Transfer & Service Bundles (`M33.4`) |

### 4.2 `crates/audio/` (Workspace Rank 2)
- Depends on `core` + `infra`. Owns the native audio playback engine: `ffmpeg` decodes every format to samples, `cpal` sends them to the default sound device (D30). `core::audio::AudioPlayer` is its contract, so `ui` needs no sound dependency. Also gain-ramp fades/crossfades (`M21`), and audio output device routing (`M34.1`). Owned exclusively by Control in `crates/app`.

### 4.3 `crates/stage/` (Workspace Rank 2)
- Depends on `core` only. Owns the shared `1920×1080` fractional Skia frame renderer (`Preview == Output`, `skia-safe` on the CPU, `parley` text shaping; D29), moving video on a clock of its own (`stage::video`; the reader comes from `app` through `core::video::VideoOpener`, D31), per-layer opacity transitions keyed on `core::output_diff`, `mute_media` (default `true`) & `is_thumbnail` static poster mode, keystone/warping shaders (`M31`), procedural motion shaders (`M32.1`), and GPU readback for NDI (`M34`).
- **Stage Law**: `crates/stage` is purely state-driven (`render(&OutputState, ...)`). It never mutates app stores or queries `services`.

### 4.4 `crates/io/` (Workspace Rank 2, Phase 8)
- Depends on `core` + `infra`. Native Rust NDI SDK FFI (`M34`), MIDI (`midir`) & OSC (`rosc`) (`M35`). Never imports `ui`.

### Backend Laws (`crates/services`, `crates/infra`, `crates/stage`, `crates/audio`)
- **L1 — Downward Only**: `app` (command dispatch) → `services` → `{core, infra}`. Command handlers never touch `rusqlite` or `std::fs` directly — they delegate to `services`.
- **L2 — Services Never Touch Windowing or UI**: `services` receives `DataPaths`, DB handles, and `Settings` explicitly; every service runs standalone under `cargo test -p presenting-services` with no GPU or windowing loop.

---

## 5. Presentation & Server Crates (Workspace Rank 3)

### 5.1 `crates/remote-server/` (Workspace Rank 3)
- Depends on `core` + `infra`. Runs the LAN-bound plaintext HTTP + WebSocket server (`axum` + WS + `qrcode`), validates PIN auth + rate-limiting + session tokens, serves static `remote-web/` assets, pushes `OutputState` updates over WS, and emits typed `RemoteCommand` messages upstream to `crates/app`.

### 5.2 `crates/ui/` (Workspace Rank 3 — Slint)
- Depends on `core` + Slint + abstracted stage render surface (`core::stage_host`: `StageRenderHost` trait, `StageFrame` pixels). Never imports `services`, `infra::db`, `remote-server`, or `io`.

| Rank | Module(s) | May Import |
|---|---|---|
| **0** | `ui::lib::{format, resize, drag, platform}` | `core::*` only — **pure leaf helpers** |
| **1** | `ui::primitives::*` (all 22 UI primitives) | `ui::lib::*`, generated theme tokens, Tabler SVG icons — **LEAF: zero `state/` or feature imports** |
| **2** | `ui::stage_host` | `core::*`, `ui::lib::*`, `StageRenderHost` — **prop-driven (`mute_media`, `is_thumbnail`); NEVER imports `ui::state`** |
| **3** | `ui::state::{settings_state, toasts_state, output_state, history_state}` | `core::*` command contracts & types |
| **4** | `ui::state::control_state` | Lower-rank states (`output`, `settings`, `toasts`, `history`), `core::*` |
| **5** | `ui::panels::*` (`Songs`, `Presentations`, `Service`, `Slides`, `Preview`, `Inspector`, `BottomBin`, `Bible`, `Media`, `Audio`, `Timers`, `Templates`, `EditMode`, `SlideEditor`, `StageMode`, modals) | `ui::primitives::*`, `ui::stage_host`, `ui::state::*`, `ui::lib::*`, `core::*` |
| **6** | `ui::views::{control, output, stage, confidence, gallery}` | `ui::panels::*`, `WorkspaceLayout` / `PanelRegistry`, `ui::stage_host`, `ui::state::*` |

### UI Laws
- **F1 — `ui::primitives` is a strict leaf**: Primitives (`Button`, `ContextMenu`, `TextInput`, `Modal`, `ToastHost`, …) never import domain state stores (`ToastHost` receives `&[Toast]` props).
- **F2 — `stage` & `ui::stage_host` never import `ui::state`**: The stage renderer is 100% prop/snapshot-driven so Audience Output windows, Control inline preview, and slide thumbnails execute identical code.
- **F3 — `core` never imports `ui` or `services`**: Pure math, parsing, and contracts remain testable in milliseconds without GPU or window loops.
- **F4 — Only `control_state` composes other state modules**: `output_state`, `settings_state`, `toasts_state`, and `history_state` never import `control_state`.

### Isolated Remote SPA (`remote-web/`)
- Standalone browser static assets (`HTML/CSS/JS` or minimal TS bundle) embedded/served by `crates/remote-server`. Shares only the JSON/WS message schema — never desktop `crates/ui`.

---

## 6. Composition Root (`crates/app/`, Workspace Rank 4)

- Binary crate `presenting-app-rs`: runs single-instance lock, 2-phase path/config startup, initializes `infra::db` + `infra::watcher` + `audio` + `stage` + `remote-server` + OS windows (`control`, `output-N`, `stage`, `confidence`), owns `AppState`, dispatches `AppCommand`s to `services`, and drives one-way `OutputState` fan-out.

---

## 7. Known Cycle Risks & Canonical Cuts

1. **`paths ↔ config` Bootstrap (`M0`)**:
   - Solved via two-phase startup in `crates/app`: (1) `infra::paths::app_data_dir()` → (2) `infra::config::load_machine(&app_data_dir)` via `infra::json` → (3) `DataPaths::resolve(&app_data_dir, machine.library_folder)` → (4) `infra::config::load_library(&data_paths)`. `paths` depends only on `error` and `core`.
2. **`storage/presentations → search` (`M3` / `M15` / `M23.2`)**:
   - `services::storage::save_song` and `services::presentations::save_presentation` call `services::search::index_item(...)` (`Rank 4 → Rank 3`).
   - `services::search::reindex_all` walks `songs/` and `presentations/` reading raw `.txt`/`.json` via `infra::json` + `std::fs` directly — it **never** imports `storage` or `presentations`.
3. **Single Lyrics Parser (No Drift)**:
   - Structured lyric section/slide parsing lives in **one place**: `crates/core/src/lyrics.rs` (Rank 1, pure Rust). Both `crates/ui` and `crates/services::search` call it so FTS5 indexes clean lyric text without `[Section]`, `[Chord]`, or `@note:`/`@dwell:` directives, while `services::storage` performs atomic file IO and slug derivation.
4. **Cross-Window Runtime Dataflow (One-Way Broadcast, Not Reverse Imports)**:
   ```text
   control_state ──► output_state ──(AppCommand::BroadcastOutput)──► app::state (mirror)
                                                                           │
         ┌────────────(watch/channel OutputState)──────────────────────────┼───────(WS push)──────► remote-web SPA
         ▼                                                                 │
    output-N / stage / confidence windows                                  ▲
    (pure render sinks via crates/stage — NEVER emit state back)           │
                                                                           │
   remote-web SPA ──(WS cmd)──► remote-server ──(RemoteCommand)──► control_state action
   ```

---

## 8. Mechanical Enforcement (CI Hard Fail)

- **Cargo Workspace Graph**: Inter-crate dependency cycles are **compile-time impossible** (`cargo check --workspace` rejects any cycle immediately).
- **Clippy & Formatting**: `cargo fmt --check` and `cargo clippy --workspace --all-targets -- -D warnings` run on every milestone and CI check.
- **Dependency Hygiene**: `cargo deny check` / `cargo tree` audit keeps unwanted transitive crates out of lower-rank crates (`core` remains zero-IO/zero-GPU).
- **Code Review**: Every `.rs` file's top `//!` banner declares its `Layer` and `Rank`; any import from `Rank >= self` within a crate is rejected.
