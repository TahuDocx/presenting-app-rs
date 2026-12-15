# Plan: M0 + M0.1 core in Rust/Slint (haiku-executed)
Date: 2026-12-15. Status: done (automated); manual M0-1..M0-4 pending

Goal: Phase 0 foundation in Rust: Cargo workspace, `core` (types, error, migrate, output_diff,
D21–D23 resolvers), `infra` (paths, json, logging, config, db), and a Slint Control window with
single-instance lock, shortcut router, custom context menu, startup log, and Rust E2E tests that
mirror `presenting-app/tests/e2e/m0-lockdown.spec.ts` (5 tests).
Done when: `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, and
`cargo test --workspace` all pass, and `cargo test -p presenting-app --test e2e_m0_lockdown`
runs the 5 mirrored tests green.
Constraints: user picked haiku for subagents; Slint 1.19.1 `renderer-skia` + `unstable-wgpu-30`
+ `backend-winit` (Pre-M0 UI lock); 2-space indent; rustdoc + `//!` banners per CONVENTION.md;
JSON camelCase parity with `presenting-app`; budget: stop at a verified milestone.

Facts:
- rustc/cargo 1.96 MSVC: verified `cargo --version`.
- Slint 1.19.1 has `renderer-skia`, `unstable-wgpu-30`, `backend-winit`, testing crate: verified `cargo info -v`.
- Sibling M0 E2E = 5 tests in `m0-lockdown.spec.ts:71-224`: verified.
Decisions:
- Video decode backend deferred to M5 (not needed for M0–M4). Switch if M0.1 stage needs video.
- M0.1 stage `wgpu` compositor deferred; this run ports only M0.1 pure logic (types/diff/D21–D23).
- Workspace members limited to core/infra/ui/app; services/stage/audio/io/remote-server added at
  their milestones.
Left out:
- M0.2 primitives/gallery, `crates/stage` rendering: budget.

## Steps
- [x] 0. Spike: Slint skia+wgpu builds and headless testing backend works (main). Result: build 2m07s,
  headless test 1/1 ok, real winit-skia window alive after 4 s. Note: `.slint` sources need an
  `#[edition]` marker or rustc warns (breaks `-D warnings`).
- [x] 1. `crates/core` TDD (haiku A). Check: `cargo test -p presenting-core`. Result (main rerun):
  24 passed incl. D21/D22/D23 + migrate + camelCase round-trip; clippy clean. Known gaps: f64
  numbers serialize `64.0` (value-equal JSON); timer diff ignores label/position fields like TS.
- [x] 2. `crates/infra` TDD (haiku B, parallel with 1). Check: `cargo test -p presenting-infra`.
  Result (main rerun): 26 passed (config 6, json 6, logging 4, paths 5, sqlite 5) + 3 core settings;
  clippy clean. App-data dir name `presenting-app` = Electron default (package.json name): verified.
  Follow-up: `config.rs` private `migrate_to_current` → switch to `core::migrate::migrate_json`.
- [x] 3a. `crates/ui` (haiku C1). Result (main rerun): 10 unit + 7 headless tests pass, clippy clean;
  real Ctrl/Shift key events reach the FocusScope headlessly. Needed workspace `unsafe_code = "deny"`.
- [x] 3b. `crates/app` + 5 mirrored E2E (haiku C2). Check: full done-check. Result (main rerun):
  78 tests pass workspace-wide, fmt + clippy clean; E2E re-run 3× green (0.16–0.21 s), no orphans.
  Red line reported by agent: lib 8 failed, e2e 3 failed before implementing.
- [x] 4. Main verifies, updates STATUS/TEST_CASES/WORKLOG/PHASES.

Stop and ask if: spike fails to build Skia; a haiku step fails its check twice (rerun on sonnet
once first); budget runs low.
