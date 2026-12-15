# CONVENTION.md

Mechanical coding conventions for **`presenting-app-rs`** — Rust naming, comments, error handling, testing, schema migrations, and commits.
- Architecture & workflow ("what & why"): [AGENTS.md](../../AGENTS.md)
- Crate graph & layer ranks ("what imports what"): [DEPENDENCIES.md](DEPENDENCIES.md)
- Visual & interaction system: [DESIGN.md](DESIGN.md)

**Stack**: **100% Rust** Cargo workspace (`core`, `infra`, `services`, `audio`, `stage`, `io`, `remote-server`, `ui` *[toolkit TBD]*, `app`), plus a tiny static browser SPA (`remote-web/`) for the LAN phone remote. **Never fight `rustfmt` or `clippy`** — when formatting disagrees with prose, `rustfmt` wins.

---

## 1. Naming

| Concept | Convention | Example |
|---|---|---|
| Local variable / parameter / struct field | `snake_case` | `slide_count`, `next_state`, `max_lines_per_slide` |
| External persisted JSON / LAN WS field | `camelCase` via `#[serde(rename_all = "camelCase")]` | `maxLinesPerSlide`, `schemaVersion`, `muteMedia` |
| Function / method | `snake_case` | `parse_lyrics()`, `broadcast_output_state()` |
| Boolean | Assertion prefix (`is_`, `has_`, `can_`, `should_`) | `is_live`, `has_output_window`, `can_undo` |
| Type / struct / enum / trait | `PascalCase` | `SongMeta`, `OutputState`, `ShowState` |
| Constant / static | `SCREAMING_SNAKE_CASE` | `DEFAULT_REMOTE_PORT`, `DESIGN_CANVAS_WIDTH` |
| Rust module / file | `snake_case.rs` | `control_state.rs`, `section_types.rs` |
| Crate directory / name | `kebab-case` (`snake_case` in Rust imports) | `remote-server` (`use remote_server::...`) |
| Command / WS action string | `domain:action` (`kebab:camel`) | `songs:save`, `media:transcode`, `windows:toggle` |
| Event / broadcast channel name | `domain:event` (`kebab:kebab`) | `output:state`, `library:changed`, `stage:layout` |

- **JSON disk compatibility with `./presenting-app`**: Every Rust domain struct persisted to JSON (`settings.machine.json`, `settings.library.json`, `song.json`, `presentation.json`, `templates/*.json`, `playlists/*.json`, `media.json`) or sent over the LAN remote WebSocket uses `#[serde(rename_all = "camelCase")]` so libraries remain 100% interchangeable with `./presenting-app`.
- **`<slug>` strings**: ASCII-folded (diacritics stripped), lowercase, `-`-joined, collision suffixes `-2`, `-3`. Slugs remain immutable once created even if the display title changes.
- **Role over data structure**: Name variables `slides`, not `slide_vec`; `monitors`, not `monitor_list`.
- **Platform-aware shortcuts**: Display `Cmd` (`⌘`) on macOS and `Ctrl` on Windows/Linux via `ui::lib::platform::format_shortcut`, never hardcoded `"Ctrl+"` strings in menus or tooltips.
- **Lint-enforced**: `cargo clippy --workspace --all-targets -- -D warnings` and `cargo fmt --check` must pass with zero warnings/diffs.

---

## 2. Three-Layer Comments

Every `.rs` file carries three comment tiers so readers and agents see architectural placement and intent immediately.

### 2.1 Module Banner (Top of Every `.rs` File)
Uses Rust inner doc comments (`//!`) naming the **crate/module path**, **layer**, **dependency rank** (from [DEPENDENCIES.md](DEPENDENCIES.md)), **role**, and **invariants**.

```rust
//! services::storage -- Song filesystem CRUD and slug derivation.
//! Layer: services  Rank: 4  (app -> [services] -> core/infra)
//! Invariant: songs/<slug>/lyrics.txt is canonical; library.sqlite FTS5 is a rebuildable index.
```

```rust
//! stage::compositor -- Fixed 1920x1080 fractional wgpu stage renderer.
//! Layer: stage  Rank: 2  (prop/state-driven; NEVER imports ui or mutable app state)
//! Invariant: Preview == Output; Audience windows, inline preview, and thumbnails render via this crate.
```

### 2.2 Function / Struct / Trait Docstring
Every `pub` or non-trivial internal item gets a concise rustdoc block (`///`) stating **what it does**, non-obvious **arguments/returns**, and **`# Side Effects`** / **`# Errors`** sections where applicable.

```rust
/// Broadcast the next `OutputState` to the app state mirror, secondary windows, and LAN remotes.
///
/// # Side Effects
/// Increments `rev` and pushes the updated snapshot over the one-way broadcast channel.
pub fn broadcast_output_state(&mut self, next: OutputStateDraft) -> AppResult<()> { ... }
```

### 2.3 Group Comments Inside Functions
Prefix logical code blocks with *why* (tradeoffs, live-service safety, OS quirks) — never narrate obvious syntax (`// increment index`).

```rust
// Live-edit safety: editing the currently projected slide updates the editor buffer
// only; Audience Output stays untouched until the operator re-selects the slide.
if active_slide_id == Some(&edited_slide.id) {
    self.mark_pending_live_commit(&edited_slide.id);
}
```

---

## 3. Error Handling (`AppResult<T>` & `AppError`)

Never let panics, `.unwrap()`, or `.expect()` occur on runtime or I/O paths inside production crates. Every fallible operation returns `AppResult<T>` (`crates/core/src/error.rs` / `crates/infra/src/error.rs`):

```rust
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AppErrorCode {
    IoError,
    NotFound,
    CorruptData,
    SchemaTooNew,
    LibraryLocked,
    MediaFailed,
    InvalidInput,
    Unauthorized,
    RateLimited,
    PortInUse,
    Internal,
}

#[derive(Debug, Clone, Serialize, Deserialize, thiserror::Error)]
#[error("{message}")]
#[serde(rename_all = "camelCase")]
pub struct AppError {
    pub code: AppErrorCode,
    pub message: String,
    pub detail: Option<String>,
}

pub type AppResult<T> = Result<T, AppError>;
```

- **Backend (`crates/infra`, `crates/services`, `crates/stage`, `crates/remote-server`)**: Map external crate errors (`std::io::Error`, `rusqlite::Error`, `serde_json::Error`, media decode errors) into `AppError` with clear context and log details to `appData/logs/`.
- **App / UI boundary (`crates/app`, `crates/ui`)**: Never block a live service with panic dialogs or modal error alerts. Log `AppError` and route it to `ToastHost` (`toast_app_error(&error)`) for non-blocking bottom-right display.

---

## 4. Desktop Ergonomics Rules (Code-Level Enforcement)

1. **No Ad-Hoc Raw Widgets in Feature Views**: Feature panels under `crates/ui/src/panels/**` must compose primitives from `crates/ui/src/primitives/*` (`Button`, `IconButton`, `TextInput`, `Select`, `ContextMenu`, `Modal`, …) — never scatter raw toolkit buttons or text boxes directly in feature panels.
2. **Dark Context Menus Everywhere**: Every interactive item row/card and every text input (`TextInput`, `Textarea`) must bind a FigCraft-styled dark `ContextMenu` (`Undo · Redo · Cut · Copy · Paste · Paste as Plain Text · Select All` on inputs).
3. **Clean SVG Icon Assets**: Load bundled Tabler SVG icons from `resources/icons/tabler/` cleanly (16/20/24px optical sizes), with zero runtime network icon fetches.
4. **Panel Isolation**: Workspace panels read state handles cleanly and register in `PanelRegistry`; never hardcode whole-window dimensions inside a panel so panels work both docked (`M1`) and torn off into floating OS windows (`M38.2`).

---

## 5. Testing (`cargo test --workspace`)

- **Test-first (TDD)** for all pure logic, parsers, schema migrators, diffing, geometry, auto-shrink, undo/redo commands, backend services, stage logic, and UI primitives.
- **Co-located unit tests + mirrored crate integration tests**:
  - Pure logic unit tests inside `crates/core/src/*.rs` (`#[cfg(test)] mod tests`).
  - Service & infra integration tests in `crates/infra/tests/` and `crates/services/tests/` using `tempfile::TempDir` (never touch real user `appData`).
  - Headless `crates/stage/tests/` verifying `output_diff`, fractional geometry, offscreen `wgpu` rendering (or software adapter fallback in CI), `is_thumbnail` poster mode, and `mute_media` default.
  - `crates/ui/tests/` covering primitive states, keyboard navigation, and window/state routing once the UI toolkit is chosen.
- Test names describe observable behavior: `folds_diacritics_and_case_when_searching_lyrics`, `clear_bg_keeps_following_plain_slides_empty`.
- Keep [TEST_CASES.md](../tracking/TEST_CASES.md) updated whenever tests are added or run.

---

## 6. Data, Persistence & Schema Versioning

- **Atomic writes**: `crates/infra::json` writes to `<file>.tmp` (flushed/synced) and renames atomically so power loss mid-save never leaves half-written JSON, while registering the path in the ~2 s self-write map.
- **`schemaVersion` everywhere**: Every persisted `.json` file includes `"schemaVersion": <number>`. Shape changes require an ordered pure migrator in `crates/core::migrate` (unit-tested), parallel to SQLite `PRAGMA user_version` migrations in `crates/infra::db`.
- **Machine vs Portable Settings**: Monitor IDs, window geometry, `libraryFolder`, and LAN port go in `settings.machine.json` (`appData`); themes, templates, `mediaFolder`, and presentation behavior defaults go in `settings.library.json` (`libraryFolder`).

---

## 7. Commits

Follow **[Conventional Commits v1.0.0](https://www.conventionalcommits.org/en/v1.0.0/)**:
- Allowed types: `feat` · `fix` · `refactor` · `test` · `docs` · `chore` · `perf` · `build` · `ci` · `style` · `revert`.
- Scope = milestone or crate (`feat(M5): add native video probe and decode pipeline`, `fix(stage): preserve background layer during lyric clear`).
- Imperative lowercase description, ≤ 100 chars per line, optional body explaining *why*, `Refs: Mx` footer.
- Never commit or push until the user confirms verification is complete.
- Detail audit trail: record every decision, addition, edit, and fix in [WORKLOG.md](../tracking/WORKLOG.md) (with date/time, category, feature/function, problem/request, goal, details, gaps still existing, why the gap, positives, and next steps) so details omitted from concise commit messages are never lost.
