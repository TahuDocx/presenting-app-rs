# Plan: wire all React logic into presenting-app-rs (any executor agent)
Date: 2026-12-18. Status: approved 2026-12-18, in progress. Answers: small tier first with mid
fallback; all crates approved; pure waves 1-4 first, UI binding last. Generalized the same day
from the haiku-only draft (user: "not just haiku agent").

Goal: port every logic module of `../presenting-app` (stores, services, infra, pure helpers) into
the Rust workspace so the Slint UI runs on real data instead of `crates/ui/src/mock_data.rs`.

Done when:
- Every row of `docs/wire/QUEUE.md` is `done`.
- `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo test --workspace` all pass with 0 warnings.
- `grep -rn mock_data crates/ui/src crates/app/src` gives no hit outside `ui_gallery`.
- Manual smoke (user): open library, create song, add to service, present slide, step with arrows,
  output window shows the slide, edit + save survives restart.

Roots (all paths below are relative to these):
- React (read only): `R = C:\Users\yahuariel\Documents\Code\presenting-app\src`
- Rust: `S = C:\Users\yahuariel\Documents\Code\presenting-app-rs`

## Roles and tiers (who may run a card)

The plan and queue name a tier, never a product. Any agent that meets the tier may run the card.

| Tier | Meets it | Runs |
|------|----------|------|
| `small` | Claude haiku subagent, local Qwen3.5 9B (opencode), other small coding models, any bigger one | cards with `small` |
| `mid` | Claude sonnet subagent, other strong coding agents (agy, codex), the user | `mid` cards and `small` fallbacks |
| `lead` | Orchestrator session (Opus main thread) or the user | `lead` cards, card writing, review |

- Context limit decides card size, not the tier name: an executor with < 100K context (Qwen 64K)
  takes only cards within `CARD-TEMPLATE.md`'s base limits; >= 100K executors may take cards up to
  the large limits (React to read <= 400 lines, new Rust <= 300 lines). Each card states its size
  class in a `Size: base | large` line.
- Fallback: a card that fails `green` or review twice moves one tier up with the same card; a
  `mid` fail goes to `lead`.
- Card writer is `mid` or `lead`, one wave ahead. Never `small`: a small model cannot scope a
  4220-line store. Switch only if 10 cards from a `small` writer pass review unchanged.
- Reviewer is always `lead` (or the user), never the agent that ran the card.
- One executor per crate at a time; up to 3 cards at once in crates with no dependency between
  them (`wire.py start` enforces it), any mix of agents.

Constraints:
- Never edit React. Disk/JSON/WS formats stay byte-compatible (`serde rename_all = "camelCase"`).
- Crate DAG and ranks from `docs/specs/DEPENDENCIES.md`: `ui` never calls `services` or `std::fs`;
  `ui::state` talks to the backend only through traits in `core::ports`.
- TDD per card, enforced by `wire.py red` before `wire.py green`. 2-space indent. No `sed`.
  `rustfmt --edition 2024 <files>`, never `cargo fmt -p`. `#[allow(clippy::unwrap_used,
  clippy::expect_used)]` on every `mod tests`.
- `.slint` files and `crates/ui/src/control.rs` belong to the per-panel parity loop (CLAUDE.md)
  until that panel's round is done. Wave 5 binds a panel only after its parity round is closed.
- Executors never edit Cargo.toml, `QUEUE.md` statuses (only `wire.py` does), or trackers.

Facts:
- React logic is ~25k lines outside views: 162 `.ts/.tsx` files, `control-store.ts` alone 4220
  lines with ~200 actions: verified `wc -l`, `grep` of action keys (lines 869-4145).
- React has 77 vitest files covering almost every logic module: verified `find -name "*.test.ts*"`.
  They live under `presenting-app\tests\{main,renderer}\...`, not next to the source (vitest
  `include`); `tests/renderer/lib/lyrics.test.ts` runs 7 passed: verified 2026-12-18.
- `core::types` has render/output types only; content types (`Song`, `Slide`, `Section`,
  `DeckItem`, `Presentation`, `ServiceItem`, `MediaItem`, ...) are missing: verified `grep`.
  Type cards 144+ come before the cards that use them.
  They are the test oracle: each card ports cases from the named test file.
- Rust today: `core` has types (1021 lines), `output_diff`, `settings`, `migrate`, `slug`,
  `timer_names`, partial `lyrics` and `group_colors`; `infra` has `paths`, `json`, `config`, `db`,
  `logging`; `ui` is mock data + resize + shortcut router: verified `grep "^pub"` per file.
- Workspace members: core, infra, ui, app only: verified `S\Cargo.toml`.
- `wire.py start` takes the first `todo` card and gates on the whole crate being green; `check`
  flags every changed file outside the card: verified `S\docs\wire\tools\wire.py:210-283`.
  So two agents in one crate break each other's gates (fixed in step 0.2).
- Node is not on PATH: run vitest as `& "$env:APPDATA\fnm\node-versions\v26.13.1\installation\node.exe"
  node_modules/vitest/vitest.mjs run <file>` from the React root: verified CLAUDE-toolchains.md.
- Small models skipped TDD when only the brief asked (haiku, Lesson 2026-12-15) and overflowed 64K
  context on big cards (Qwen, Lessons 2026-12-18): both handled by the `wire.py red` gate and
  the `Size:` line; checked in step 0.3.

Decisions:
- `ui::state` = pure state structs with methods, backend calls through `core::ports::<Domain>`
  traits (one file per domain, so parallel cards never share a file). `app` implements the traits
  with `services`. Tests use fake trait impls, like React tests stub `window.presenter`.
  Calls are synchronous on the UI thread. Switch to a worker thread + result events if any call
  takes > 50 ms on the real library (media import, transcode, backup are async from day one).
- `ControlState` struct fields are written once by `lead` (card 080) in
  `ui/src/state/control/mod.rs`; each slice card adds an `impl ControlState` block in its own file.
- Test vectors come from the React test file: the writer runs it green first and pastes its
  summary line in the card. Cards that give Rust code beyond signatures still get the dry run.
- Remote phone SPA: serve React's built remote bundle (`presenting-app/out/remote`) unchanged from
  `remote-server`; only the server side is ported. Switch if the WS contract must change.
- Approved crates, added by `lead` in the wave that needs them: `notify`, `zip`, `tokio`, `axum`,
  `tokio-tungstenite`, `qrcode`, `if-addrs`, `rand`, `sha2`, `quick-xml`.

Left out (separate plans, `lead`):
- `crates/stage` wgpu compositor and `OutputView.tsx` (1402 lines DOM renderer); card 143 waits.
- Missing Slint UI (React modals: NewSong, SongProperties, QuickEdit, Backup, Settings, Shortcuts,
  NewPresentation, RemotePopover, ConfirmDanger): parity-loop work, not logic.
- Audio host, video decode, live capture: PLAN.md M5/M20 decisions still open.

## Card flow (every card, any executor)

1. Writer picks the next `plan` row, reads the React source + test file, runs the test file green,
   writes `docs/wire/cards/NNN-<slug>.md` from `CARD-TEMPLATE.md` (with `Tier:` and `Size:`
   lines), sets the row `plan` -> `todo`.
2. `lead` hands the card to an executor of its tier: a Claude subagent (`Agent` with
   `model: haiku | sonnet`), the local Qwen (user types its launch line), or another agent. The
   brief is only: the card's absolute path, `S\docs\wire\WIRE-RUNBOOK.md`, and "no sed, no
   cargo fmt -p, never edit Cargo.toml, QUEUE.md or trackers".
3. Executor runs `wire.py start NNN`, writes tests, `red NNN`, implements, `green NNN`,
   `check NNN`, `done NNN`; reports the `red` and `green` summary lines.
4. `lead` reviews: report has both lines; diff stays in the card's files; every test value equals
   the React test file (Lesson 2026-12-18 card 005); then workspace clippy and tests. Pass: tick,
   WORKLOG. Fail twice: move the card one tier up.

## Steps

- [x] 0.1 Generic runbook + card fields. Done 2026-12-18: `WIRE-RUNBOOK.md` 80 lines,
  `CARD-TEMPLATE.md` has `Tier:`/`Size:` + large limits; `wire.py parse_card` ignores the new
  lines (31 tool tests OK). Runbook step 1 uses `start NNN`, which works only after 0.2.
  - Files: `S\docs\wire\WIRE-RUNBOOK.md` (new, <= 80 lines, for any executor with tool access),
    `S\docs\wire\CARD-TEMPLATE.md` (add `Tier:`, `Size:` lines and the large limits). Keep
    `QWEN-WIRE-RUNBOOK.md` as the small-context variant. Tier: lead.
  - Check: both files exist; runbook names only wire.py stages, the card, and the rules above.
- [x] 0.2 `wire.py start <id>` and doing-aware `check` (TDD in `test_wire.py`). Tier: mid.
  Done 2026-12-18 (sonnet, reviewed by lead): red `Ran 39 ... FAILED (errors=7)`, green
  `Ran 39 ... OK`. New: `status_of`, `doing_cards`, `crates_conflict`, `overlapping_cards`,
  `workspace_deps` (live: infra+ui no conflict, app+core conflict). Lead fix: `start` claims
  `doing` before the slow crate gate and resets to `todo` on failure (two parallel starts could
  both pass). `start 999` / `start 008` (plan) refuse with QUEUE unchanged.
  - Files: `S\docs\wire\tools\wire.py`, `S\docs\wire\tools\test_wire.py`.
  - Do: `start NNN` starts that card if `todo` (no-arg form unchanged); `start` refuses while a
    `doing` card sits in the same crate or a crate linked by a (transitive) dependency, from
    `cargo metadata`; `done` ignores files of cards whose run overlapped this one (start/finish
    stamps in `log/<id>/`); `plan` rows are never picked.
  - Changed 2026-12-18 from `--skip <filter>`: with one card per crate the skip does nothing; the
    real clash is a red card with a compile error in `core` breaking every dependent crate's gate.
    Effect: `core` cards run alone; parallel pairs are e.g. infra + ui, services + ui, ui +
    remote-server.
  - Check: `python -m unittest test_wire test_ctx` (run in `S\docs\wire\tools`; 31 tests OK on
    2026-12-18 before the change) green, new tests red first. pytest is not installed.
- [x] 0.3 Spike: a `small` executor (haiku subagent) runs card 006; the local Qwen runs card 007.
  Done 2026-12-18: user chose haiku for both. 006: red 4 failed -> green 4 passed, 16/16 values
  match, 67 s. 007: red 4 failed -> green 4 passed, 38/38 values match, signatures exact, 53 s.
  Both first try; workspace clippy clean, 122 tests pass. First real start -> done runs of the
  new `wire.py` (claim, stamps, `done` status) worked. Qwen not yet tried on the new flow.
  - Depends on: 0.1, 0.2. Check: both reports have red + green lines and pass review. A fail twice:
    stop, rethink card size or tier for that executor before writing more cards.
- [x] 0.4 Done 2026-12-18: `crates/services` member (core, infra, serde, tracing), empty
  `core::ports`, `ui::state`; clippy clean, 122 tests pass. `cargo fmt --check` fails only on
  `crates/ui/src/mock_data.rs` and `crates/ui/tests/bundled_fonts.rs`, committed unformatted
  before this plan (left for their owner).
  Skeletons: `crates/services` (`presenting-services`), `core::ports` (empty `mod.rs`),
  `ui::state` (empty `mod.rs`); workspace member. Tier: lead. Check: `cargo test --workspace` green.
- [ ] 1-6. Queue rows 008-143 in wave order (row column = port-map id below).
- [x] W2-3. Write cards 041-078 (waves 2-3, infra + services). Tier: lead. Done 2026-12-20:
  38 rows + 6 new (157 font discovery, 158-161 `services/search.ts` which had no rows but
  storage/presentations call it, 162 shared IO types) all `todo`; every card parses with
  `wire.parse_card`, <= 3 files, unique filters; 23 React test files 91 passed. Moved to core
  (pure): 042 `library_change`, 046 `fonts`, 075 Bible parser, 078 search. Deps added: `notify` 9,
  `zip` 9 (deflate only), `rand` 0.10, `rusqlite` in services; dry runs: zip read/write both ways
  with React (node), templates fixture typed round trip, `notify`/`rand` APIs. Found: Rust `f64`
  fields write `64.0` where React writes `64` (same value; cards compare typed, never JSON text).
  Open: bundled Bibles for the Rust app (cards 076-077 read React's `resources/bibles`).
  - Files: `S\docs\wire\cards\0NN-*.md` (+ `.tests.rs.txt` when tests are given verbatim),
    `S\docs\wire\QUEUE.md` (row `plan` -> `todo` per written card), `S\Cargo.toml` + the crate's
    Cargo.toml only for an approved crate a card needs.
  - Do, per row in id order: read the React source range + its `tests\main\...` file, run that
    vitest file green (summary line into the card), write signatures + test list (values copied
    from the React test, or computed by node), `Size: large` unless it fits base.
  - Decision: services tests use `tempfile` dirs like React's `mkdtemp`; a React test that mocks
    a module (`vi.mock`) becomes a trait/closure parameter in Rust. Switch if a mock hides real
    I/O the Rust side must do (then split the card).
  - Check: every row 041-078 is `todo` with a card file; each card under its size limits;
    `python -m unittest test_wire` still OK (parse_card reads every new card).
  - Stop: a React test file red; a needed crate not on the approved list; a row that needs more
    than 3 files (split it, add rows with new ids >= 157).

## Port map (waves; per-card split in QUEUE.md)

- Wave 1, pure core (`presenting-core`, plus `ui::lib`): 1a lyrics, 1b shortcuts, 1c timers +
  stage helpers, 1d group colors / deck, 1e geometry + autofit, 1f slide elements, 1g types
  helpers, 1h domain helpers (service plan, presentations, scripture, remote model, misc),
  1i UI helpers (filters, list scroll, resize), 1j audit output_diff + settings.
- Wave 2, infra (`presenting-infra`): 2a library lock, 2b watcher, 2c zip, 2d fonts,
  2e ffmpeg probe/transcode, 2f Bible db schema, 2g displays + close guard.
- Wave 3, services (`presenting-services`, tempfile tests from `R\main\services\*.test.ts`):
  3a section types, shortcuts, recovery; 3b settings; 3c songs storage; 3d presentations;
  3e playlists; 3f templates, stage + confidence layouts; 3g backup; 3h media; 3i Bible; 3j search.
- Wave 4, state (`ui::state`, fake ports): 4.0 ports + ControlState fields, 4a toasts + history,
  4b settings, 4c output, 4d 14 control-store slices by line range.
- Wave 5, binding (`crates/app` implements ports; `control.rs` drops mock data per panel after its
  parity round).
- Wave 6, remote server (`remote-server`) and output broadcast (waits for the stage plan).

Stop and ask if: a React test file is red before porting; a card needs a dependency not approved;
a card must touch a `.slint` file or `control.rs` whose panel round is still open; review finds a
format difference against React's JSON on disk; the same card fails at `mid` too; a file in a
card changed underneath (another session).
