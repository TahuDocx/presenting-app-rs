# CLAUDE.md

See **[AGENTS.md](AGENTS.md)** for the complete architecture, Pre-`M0` stack gate, FigCraft design workflow, commands, invariants, and milestone ritual for **`presenting-app-rs`**.

All project instructions are maintained in [AGENTS.md](AGENTS.md) as the single tool-agnostic source of truth alongside [STACK_COMPARISON.md](docs/specs/STACK_COMPARISON.md), [PLAN.md](docs/specs/PLAN.md), [PHASES.md](docs/specs/PHASES.md), [DESIGN.md](docs/specs/DESIGN.md), [CONVENTION.md](docs/specs/CONVENTION.md), [DEPENDENCIES.md](docs/specs/DEPENDENCIES.md), [PRODUCT.md](docs/specs/PRODUCT.md), [DECISIONS.md](docs/history/DECISIONS.md), [STATUS.md](docs/tracking/STATUS.md), [TEST_CASES.md](docs/tracking/TEST_CASES.md), and [WORKLOG.md](docs/tracking/WORKLOG.md).

## Convention deviations

Departures from the maintainer's C-oriented defaults, adapted for Rust. [CONVENTION.md](docs/specs/CONVENTION.md) is the rule; this lists only where it differs.

- **Identifiers follow standard Rust `snake_case`**: local variables, parameters, functions, modules, and Rust struct fields all use `snake_case`. External JSON files and LAN WebSocket payloads use `#[serde(rename_all = "camelCase")]` to stay 100% disk- and protocol-compatible with `presenting-app`.
- **Docstring form**: Rustdoc `///` above public and non-trivial internal items (with `# Side Effects` / `# Errors` sections) replaces C-style `/* ... */` blocks, so `cargo doc` and IDE hover docs render natively.
- **Docstring scope**: required on every `pub` item and non-trivial internal function, not trivial single-line helpers or UI layout builders.
- **Indent is 2 spaces** (`rustfmt.toml` `tab_spaces = 2`), not rustfmt's default 4: maintainer's global 2-space rule for new projects (decided 2026-12-15).
- **Module banners**: Rust inner doc comments (`//!` naming module path, layer, rank, role, invariants; [CONVENTION.md](docs/specs/CONVENTION.md#21-module-banner-top-of-every-rs-file)) replace C `.h`/`.c` group banners.

## Lessons

- 2026-12-05: In `.figcraft`, render after changing any text inside an `OutputView Canvas`; previews are not scaled copies of Output, so text keeps its own size and width. Match bulk rebinds on every binding a role uses (fill and stroke). Why: a longer credit truncated, and a stroke-only selection layer was missed.
- 2026-12-15: When parallel agents share a crate, brief them to format with `rustfmt --edition 2024 <owned files>`, never `cargo fmt -p <crate>`, and to put `#[allow(clippy::unwrap_used, clippy::expect_used)]` on `mod tests`. Why: `cargo fmt -p` would rewrite a sibling agent's file; workspace lints fire in tests under `--all-targets`.
- 2026-12-15: Give every Slint `Text` an explicit size (or put it in a layout) and screenshot the real Skia window after UI changes; headless tests do not prove rendering. Why: an implicitly sized label rendered as a 3 px sliver on screen while the headless backend measured it 71 px wide.
- 2026-12-15: To bring an already-visible Slint window to the front, call winit `focus_window()` via `slint::winit_030::WinitWindowAccessor`; `show()` alone does nothing. Why: second-instance focus handoff arrived but never raised the first window (M0-3).
- 2026-12-15: In one test binary, call `i_slint_backend_testing::init_no_event_loop()` and `app::startup::start()` (global tracing subscriber) at most once; group headless scenarios into one `#[test]`. Why: a second init panicked `AlreadySet` in the M0 E2E file.
- 2026-12-15: Sum per-binary `cargo test` counts with a tool before writing totals into trackers. Why: wrote "75 tests" for 24+26+17+8+3 = 78.
- 2026-12-15: Brief haiku agents to paste the red `cargo test` summary line before implementing, and reject a report without it. Why: two haiku agents wrote code and tests in one pass (`shortcuts.rs`, `types.rs`) despite a "TDD order (mandatory)" brief.
- 2026-12-15: Set workspace `unsafe_code = "deny"`, never `"forbid"`, while any crate uses Slint. Why: Slint-generated code carries `allow(unsafe_code)`; `forbid` made it fail with E0453 and blocked the ui crate.
- 2026-12-15: In Rust tests, build structs with `..Type::default()` struct-update syntax, not `let mut x = Type::default(); x.field = ...`. Why: clippy `field_reassign_with_default` failed `-D warnings` on infra tests/config.rs.
- 2026-12-15: Never put backticks inside an inline code span in docs (e.g. a `/* ... */` comment inside a backticked struct signature). Why: a backticked `Recent` in the `Song` model line split the span (MD038).
- 2026-12-05: Check frames with MCP `screenshot` by node ID, not `figcraft-cli export --node <name>`. Why: `--node` matched an earlier same-named text layer instead of the full screen frame.
