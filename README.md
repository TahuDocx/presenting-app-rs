# presenting-app-rs

An open-source (`GPL-3.0`), **100% offline-first**, cross-platform (**Windows, macOS, and Linux**), **native Rust** church presentation studio in the class of **ProPresenter 7, EasyWorship, and FreeShow**.

> **Status: in development.** What is done and which milestone is next: [STATUS.md](docs/tracking/STATUS.md).
> The build plan is in [PLAN.md](docs/specs/PLAN.md).

---

## Highlights

- **Native Rust Performance & Low Memory** — Compiled native desktop binary with zero WebView or browser runtime overhead, backed by a shared `1920×1080` Skia stage renderer (`Preview == Output`).
- **ProPresenter-Style Studio Console** — Integrated dark titlebar & menubar (`File · Edit · View · Presentation · Window · Help`), Left Libraries + Service Playlists, Center Slides Grid / Rich Editor, Right Live 16:9 Monitor + Transport + Inspector, and a collapsible Bottom Bin (`Media · Bible · Audio · Templates · Timers`) — engineered to evolve into full OBS/Adobe-style dockable & floating panels (`M38.2`).
- **True Native-Desktop Ergonomics** — Zero browser popups or web-page quirks. Every slide, song, verse, media clip, playlist item, canvas layer, and text input features a fast, dark studio-styled `ContextMenu` with icons, submenus, and keyboard shortcuts.
- **Songs, Rich Presentations & Quick Slides** — Plain-text `lyrics.txt` songs with section arrangements, free-form **Presentations** (sermons, announcements, liturgy), a full **Rich Slide Editor** (text, shapes, images, media, timers, per-slide overrides), and one-keystroke **Quick Text Slides** — 100% disk-compatible with `presenting-app`.
- **Out-of-the-Box Offline Media, Fonts & Bibles** — Video and sound playback through FFmpeg (+ optional transcode to MP4), a curated **offline `.ttf`/`.otf` presentation font suite**, and **pre-built SQLite FTS5 Bibles** (`KJV` + `WEB`) via bundled `rusqlite`.
- **Multi-Screen Live Output & Reliability** — Independent Audience `Output(s)`, presenter `Stage`, and musician `Confidence` displays on a fixed `1920×1080` fractional stage, full **Undo/Redo**, **Autosave**, rotating **Backups**, **Crash Recovery**, and a PIN-gated **LAN Phone Remote**.

---

## Tech Stack

- **Core & Workspace**: **100% Rust** Cargo workspace (`core`, `infra`, `services`, `audio`, `stage`, `io`, `remote-server`, `ui`, `app`).
- **Stage Compositor**: Shared **Skia** `1920×1080` fractional stage renderer; the `ffmpeg` program decodes video and sends the pictures through a pipe.
- **Desktop UI (`crates/ui`)**: **Slint** with its Skia renderer. The other options are compared in [STACK_COMPARISON.md](docs/specs/STACK_COMPARISON.md).
- **Design System**: tracks the implemented [`presenting-app`](../presenting-app) React app (`src/renderer/tokens.css` and views), mirrored 1:1 into `crates/ui` theme tokens.
- **Local Engine**: **`rusqlite`** (`bundled` SQLite + FTS5 accent/case-insensitive search & Bibles), **`notify`** (file watcher), **`axum`** (HTTP + WebSocket LAN remote + `qrcode`), `cpal` audio (decoded by `ffmpeg`), and native Phase 8 broadcast I/O (`NDI`, `midir`, `rosc`).

---

## Install

The packages hold everything the app needs, FFmpeg and the Bibles too; nothing is downloaded afterwards.

| System | File | First start |
|---|---|---|
| Windows 10 / 11 (64 bit) | `presenting-app-rs-<version>-windows-x64-setup.exe` | "Windows protected your PC": `More info`, `Run anyway` |
| macOS 12 or later (Intel and Apple) | `presenting-app-rs-<version>-macos-universal.dmg` | `System Settings ▸ Privacy & Security ▸ Open Anyway` |
| Debian, Ubuntu (64 bit) | `presenting-app-rs_<version>_amd64.deb` | `sudo apt install ./<file>` |
| other Linux (64 bit) | `presenting-app-rs-<version>-linux-x86_64.AppImage` | make the file executable, then open it |

The packages are not signed yet (`M43`), which is why Windows and macOS ask at the first start. The library stays when
the app is removed.

---

## Commands

```sh
cargo run -p presenting-app                              # Launch native Control studio in dev
cargo build --release --workspace                        # Release build across all workspace crates
cargo fmt --check                                        # Verify formatting
cargo clippy --workspace --all-targets -- -D warnings    # Lint with zero warnings allowed
cargo test --workspace                                   # Run all unit, integration, and headless stage tests
python packaging/package.py                              # Package for this system, in target/packages/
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
| [STATUS.md](docs/tracking/STATUS.md) | Milestone progress log and the next milestone |
| [TEST_CASES.md](docs/tracking/TEST_CASES.md) | Living `[auto]`, `[auto-e2e]`, and `[manual]` verification tracker |
| [WORKLOG.md](docs/tracking/WORKLOG.md) | Detailed append-only log of every decision, addition, edit, and fix |

---

## License

**GNU General Public License v3.0 (`GPL-3.0`)**. Full text: [LICENSE.md](LICENSE.md).

The bundled fonts in [resources/fonts/](resources/fonts/) are under the SIL Open Font License 1.1; each font folder holds its own `OFL.txt`. The Tabler icons in [resources/icons/tabler/](resources/icons/tabler/) are under the MIT License; see the `LICENSE` file there.
