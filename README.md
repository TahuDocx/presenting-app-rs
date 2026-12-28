# presenting-app-rs

An open-source (`GPL-3.0`), **100% offline-first**, cross-platform (**Windows, macOS, and Linux**), **native Rust** church presentation studio in the class of **ProPresenter 7, EasyWorship, and FreeShow**.

> **Status: Pre-`M0` (Documentation & Design System Ready; UI Toolkit & Video Backend Selection Pending).**
> Choose the UI crate and video decode backend in [STACK_COMPARISON.md](docs/specs/STACK_COMPARISON.md) before scaffolding **`M0`** in [PLAN.md](docs/specs/PLAN.md).

---

## Highlights

- **Native Rust Performance & Low Memory** — Compiled native desktop binary with zero WebView or browser runtime overhead, backed by a shared `1920×1080` `wgpu` GPU compositor (`Preview == Output`).
- **ProPresenter-Style Studio Console** — Integrated dark titlebar & menubar (`File · Edit · View · Presentation · Window · Help`), Left Libraries + Service Playlists, Center Slides Grid / Rich Editor, Right Live 16:9 Monitor + Transport + Inspector, and a collapsible Bottom Bin (`Media · Bible · Audio · Templates · Timers`) — engineered to evolve into full OBS/Adobe-style dockable & floating panels (`M38.2`).
- **True Native-Desktop Ergonomics** — Zero browser popups or web-page quirks. Every slide, song, verse, media clip, playlist item, canvas layer, and text input features a fast, dark studio-styled `ContextMenu` with icons, submenus, and keyboard shortcuts.
- **Songs, Rich Presentations & Quick Slides** — Plain-text `lyrics.txt` songs with section arrangements, free-form **Presentations** (sermons, announcements, liturgy), a full **Rich Slide Editor** (text, shapes, images, media, timers, per-slide overrides), and one-keystroke **Quick Text Slides** — 100% disk-compatible with `presenting-app`.
- **Out-of-the-Box Offline Media, Fonts & Bibles** — Native hardware-accelerated video playback (+ optional FFmpeg transcode pipeline), a curated **offline `.ttf`/`.otf` presentation font suite**, and **pre-built SQLite FTS5 Bibles** (`KJV` + `WEB`) via bundled `rusqlite`.
- **Multi-Screen Live Output & Reliability** — Independent Audience `Output(s)`, presenter `Stage`, and musician `Confidence` displays on a fixed `1920×1080` fractional stage, full **Undo/Redo**, **Autosave**, rotating **Backups**, **Crash Recovery**, and a PIN-gated **LAN Phone Remote**.

---

## Tech Stack

- **Core & Workspace**: **100% Rust** Cargo workspace (`core`, `infra`, `services`, `audio`, `stage`, `io`, `remote-server`, `ui`, `app`).
- **Stage Compositor**: Shared **`wgpu`** `1920×1080` fractional stage renderer + native video decode (`gstreamer-rs` or `ffmpeg-next`, locked at Pre-`M0` Gate).
- **Desktop UI (`crates/ui`)**: **TBD at Pre-`M0` Gate** — see [STACK_COMPARISON.md](docs/specs/STACK_COMPARISON.md) (**Slint `wgpu`+Skia** recommended, **Iced `wgpu`**, or **GPUI + `gpui-component`**).
- **Design System**: tracks the implemented [`presenting-app`](../presenting-app) React app (`src/renderer/tokens.css` and views), mirrored 1:1 into `crates/ui` theme tokens.
- **Local Engine**: **`rusqlite`** (`bundled` SQLite + FTS5 accent/case-insensitive search & Bibles), **`notify`** (file watcher), **`axum`** (HTTP + WebSocket LAN remote + `qrcode`), native `kira`/`cpal` audio, and native Phase 8 broadcast I/O (`NDI`, `midir`, `rosc`).

---

## Commands (Once `M0` Scaffolds)

```sh
cargo run -p presenting-app                              # Launch native Control studio in dev
cargo build --release --workspace                        # Release build across all workspace crates
cargo fmt --check                                        # Verify formatting
cargo clippy --workspace --all-targets -- -D warnings    # Lint with zero warnings allowed
cargo test --workspace                                   # Run all unit, integration, and headless stage tests
```

---

## Project Documentation

| Document | Role |
|---|---|
| [AGENTS.md](AGENTS.md) | Contributor & AI agent guide, architecture invariants, and TDD milestone ritual |
| [STACK_COMPARISON.md](docs/specs/STACK_COMPARISON.md) | Rust UI & media stack comparison + Pre-`M0` Decision Gate |
| [PLAN.md](docs/specs/PLAN.md) | Full build plan (`M0`–`M44`), Cargo layout, data model, and MVP cut |
| [PHASES.md](docs/specs/PHASES.md) | Phase-by-phase goals, verification gates, non-focus boundaries, and Phase Gate review log |
| [PRODUCT.md](docs/specs/PRODUCT.md) | Users, studio positioning, anti-references, and UX principles |
| [DESIGN.md](docs/specs/DESIGN.md) | React reference workflow, workspace anatomy, dark/amber tokens, context-menu spec, and 22 UI primitives |
| [CONVENTION.md](docs/specs/CONVENTION.md) | Rust naming, 3-layer comments, `AppResult<T>` error handling, and commits |
| [DEPENDENCIES.md](docs/specs/DEPENDENCIES.md) | Cargo crate DAG, intra-crate rank rules, and process/layer isolation laws |
| [DECISIONS.md](docs/history/DECISIONS.md) | Distilled `D1`–`D23` decisions & design-review takeaways carried from `presenting-app` |
| [STATUS.md](docs/tracking/STATUS.md) | Milestone progress log (`Next: Pre-M0 Gate → M0`) |
| [TEST_CASES.md](docs/tracking/TEST_CASES.md) | Living `[auto]`, `[auto-e2e]`, and `[manual]` verification tracker |
| [WORKLOG.md](docs/tracking/WORKLOG.md) | Detailed append-only log of every decision, addition, edit, and fix |

---

## License

**GNU General Public License v3.0 (`GPL-3.0`)**. Full text: [LICENSE.md](LICENSE.md).

The bundled fonts in [resources/fonts/](resources/fonts/) are under the SIL Open Font License 1.1; each font folder holds its own `OFL.txt`. The Tabler icons in [resources/icons/tabler/](resources/icons/tabler/) are under the MIT License; see the `LICENSE` file there.
