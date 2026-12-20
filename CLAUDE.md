# CLAUDE.md

See **[AGENTS.md](AGENTS.md)** for the complete architecture, Pre-`M0` stack gate, `presenting-app` reference workflow, commands, invariants, and milestone ritual for **`presenting-app-rs`**.

All project instructions are maintained in [AGENTS.md](AGENTS.md) as the single tool-agnostic source of truth alongside [STACK_COMPARISON.md](docs/specs/STACK_COMPARISON.md), [PLAN.md](docs/specs/PLAN.md), [PHASES.md](docs/specs/PHASES.md), [DESIGN.md](docs/specs/DESIGN.md), [CONVENTION.md](docs/specs/CONVENTION.md), [DEPENDENCIES.md](docs/specs/DEPENDENCIES.md), [PRODUCT.md](docs/specs/PRODUCT.md), [DECISIONS.md](docs/history/DECISIONS.md), [STATUS.md](docs/tracking/STATUS.md), [TEST_CASES.md](docs/tracking/TEST_CASES.md), and [WORKLOG.md](docs/tracking/WORKLOG.md).

## Convention deviations

Departures from the maintainer's C-oriented defaults, adapted for Rust. [CONVENTION.md](docs/specs/CONVENTION.md) is the rule; this lists only where it differs.

- **Identifiers follow standard Rust `snake_case`**: local variables, parameters, functions, modules, and Rust struct fields all use `snake_case`. External JSON files and LAN WebSocket payloads use `#[serde(rename_all = "camelCase")]` to stay 100% disk- and protocol-compatible with `presenting-app`.
- **Docstring form**: Rustdoc `///` above public and non-trivial internal items (with `# Side Effects` / `# Errors` sections) replaces C-style `/* ... */` blocks, so `cargo doc` and IDE hover docs render natively.
- **Docstring scope**: required on every `pub` item and non-trivial internal function, not trivial single-line helpers or UI layout builders.
- **Indent is 2 spaces** (`rustfmt.toml` `tab_spaces = 2`), not rustfmt's default 4: maintainer's global 2-space rule for new projects (decided 2026-12-15).
- **Module banners**: Rust inner doc comments (`//!` naming module path, layer, rank, role, invariants; [CONVENTION.md](docs/specs/CONVENTION.md#21-module-banner-top-of-every-rs-file)) replace C `.h`/`.c` group banners.

## Logic wiring (added 2026-12-18, any executor since the same day)

Agents (haiku, sonnet, local Qwen, others) port React logic one card at a time from
[docs/wire/QUEUE.md](docs/wire/QUEUE.md); plan, tiers and card flow: [PLAN-wire.md](docs/wire/PLAN-wire.md).
Read [docs/wire/CARD-TEMPLATE.md](docs/wire/CARD-TEMPLATE.md) before writing or reviewing a card;
executors run [WIRE-RUNBOOK.md](docs/wire/WIRE-RUNBOOK.md) (Qwen: [QWEN-WIRE-RUNBOOK.md](docs/wire/QWEN-WIRE-RUNBOOK.md)).
Code graphs: `graphify update .` in both repos; look up symbols with `python docs/wire/tools/ctx.py show <name>`.

## Per-panel parity loop (decided 2026-12-17)

Match React and Rust 1:1 one panel at a time (title bar first), in this order, every panel:

1. **Gate check**: React repo `../presenting-app` is on `style/design-match` (never merge it into
   `main` until every panel matches) and built; baseline shots in `docs/compare/2026-12-17/` come
   from the current code of both apps; `cargo test -p presenting-ui` is green. Any fail: stop.
2. **Target**: name the panel, which app changes, which is the target (from `MARKS.md`).
3. **Gap**: list each difference with measured pixels (position, size, colour, icon, text). Write
   them to `rounds/<NN-panel>/gaps.json` and run `round_sheet.py <round> before`, so the round
   folder holds `before.png` (proposed gaps drawn) and `before-clean.png` for the user to compare.
4. **Ask**: show the gap list and ask for other changes; wait for the answer before step 5.
5. **Mark**: update `gaps.json` to the agreed gaps and re-render `before.png`.
6. **Change**: edit the code (TDD for any logic).
7. **Re-shoot**: new screenshots of both apps into `rounds/<NN-panel>/after/` (never overwrite the
   baseline), cut the same panel, view it, and report what still differs. Shoot only the round's
   scenes (`shoot_react.js ... <scenes>`, `rs_script.py <scenes>`), never all 21.
   `round_sheet.py <round> after` writes `after.png` (gaps drawn) and `after-clean.png` (no marks).

## Lessons

- 2026-12-15: When parallel agents share a crate, brief them to format with `rustfmt --edition 2024 <owned files>`, never `cargo fmt -p <crate>`, and to put `#[allow(clippy::unwrap_used, clippy::expect_used)]` on `mod tests`. Why: `cargo fmt -p` would rewrite a sibling agent's file; workspace lints fire in tests under `--all-targets`.
- 2026-12-17: In a parity round, also compare the text ink (sum of pixel distance from background) of
  identical text in both apps, and keep every bundled font's family name equal to its folder
  (`crates/ui/tests/bundled_fonts.rs`). Why: 500/600 Inter files were named "Inter Medium/SemiBold",
  so Slint drew 500 as 400 and 600 as 700; two rounds matched sizes and colours and missed it.
- 2026-12-15: Give every Slint `Text` an explicit size (or put it in a layout) and screenshot the real Skia window after UI changes; headless tests do not prove rendering. Why: an implicitly sized label rendered as a 3 px sliver on screen while the headless backend measured it 71 px wide.
- 2026-12-15: To bring an already-visible Slint window to the front, call winit `focus_window()` via `slint::winit_030::WinitWindowAccessor`; `show()` alone does nothing. Why: second-instance focus handoff arrived but never raised the first window (M0-3).
- 2026-12-15: In one test binary, call `i_slint_backend_testing::init_no_event_loop()` and `app::startup::start()` (global tracing subscriber) at most once; group headless scenarios into one `#[test]`. Why: a second init panicked `AlreadySet` in the M0 E2E file.
- 2026-12-15: Sum per-binary `cargo test` counts with a tool before writing totals into trackers. Why: wrote "75 tests" for 24+26+17+8+3 = 78.
- 2026-12-15: Brief haiku agents to paste the red `cargo test` summary line before implementing, and reject a report without it. Why: two haiku agents wrote code and tests in one pass (`shortcuts.rs`, `types.rs`) despite a "TDD order (mandatory)" brief. Repeated 2026-12-19 (card 024, new file written whole in one Write): for new-file cards, brief numbered steps (stubs with `todo!()` + tests, red, then bodies).
- 2026-12-15: Set workspace `unsafe_code = "deny"`, never `"forbid"`, while any crate uses Slint. Why: Slint-generated code carries `allow(unsafe_code)`; `forbid` made it fail with E0453 and blocked the ui crate.
- 2026-12-15: In Rust tests, build structs with `..Type::default()` struct-update syntax, not `let mut x = Type::default(); x.field = ...`. Why: clippy `field_reassign_with_default` failed `-D warnings` on infra tests/config.rs.
- 2026-12-15: Never put backticks inside an inline code span in docs (e.g. a `/* ... */` comment inside a backticked struct signature). Why: a backticked `Recent` in the `Song` model line split the span (MD038).
- 2026-12-15: In Slint `HorizontalLayout`, set `preferred-width: 0px` on stretch columns with wide children, `horizontal-stretch: 0` + `width: layout.preferred-width` on badges, and wrap centered `UiTabs` in `HorizontalLayout { alignment: center; }`. Why: `SlidesPanel` header pushed the right column off-screen, `UiTabs` clipped to `Show`, `● OUTPUT` badge stretched, and Songs table columns shifted per row (all caught by real Skia screenshot).
- 2026-12-15: Take UI details only from the implemented React app (`../presenting-app/src/`), never from design mock-ups or preview images. Why: copied a FigCraft-only CCLI footer, ticker bar, and countdown badge into `PreviewPanel` when React's `DEFAULT_TEMPLATE` and `OutputView` omit them.
- 2026-12-15: In comparison screenshots, park the mouse on an empty area (titlebar x≈850 at 1440 wide, not centre x=720) and view a shot before trusting a full run. Why: the parked pointer sat on the mode switcher and every React shot showed `Stage` hover-highlighted.
- 2026-12-17: Never use `sed` for edits, even a one-liner on a test file; use Edit. Why: ran `sed -i 's/svg\.icon-tabler-lock/.../'` after the global lesson on `sed` backslashes; it worked, but the rule has no exception. Repeated 12-18: `sed -i` to add an export to a scratch esbuild bundle; regenerate scratch files with Write instead. Repeated 12-20: `sed -i` to fix an import line in a scratch node entry; write node/esbuild entries with Write from the start (`import ... from "C:/.../x.ts"`, bundle with `node_modules/esbuild/bin/esbuild --bundle --platform=node --format=esm`).
- 2026-12-17: Measure a control's width on its mid-height pixel row, never on its top or bottom row. Why: a select measured at its bottom row read 112 px (rounded corner) instead of 118 px, and the gap list asked for a wrong React change.
- 2026-12-17: When a React test swaps a Zustand store action for a spy (`useControlStore.setState({ action: spy })`), restore the original in the same test. Why: the unrestored spy made two later steps of one media test ("4 items" vs "3 items") fail.
- 2026-12-18: Give every Slint `Text` `font-family: Tokens.font-ui` (or `font-mono`), even small labels; a `Text` with only `font-size` draws in the default font, narrower than Inter, and `font-weight` has no effect. Why: the Inspector Metadata labels had no family, so text ink was 0.8x React's and weight 500 changed nothing until the family was set (round 15). Other Inspector tabs (Groups, Overlays) still have `Text` without a family.
- 2026-12-18: Check a round's panel crop boxes in `tools/panels.json` before reading `before.png`; the Rust box was 5 px higher than React's for the Inspector scenes. Why: the sheet showed Rust content 5 px lower and I nearly "fixed" a gap the raw shots did not have.
- 2026-12-18: Before giving a popup or offset a number, measure the anchor (trigger pill, row) in the raw 1440x900 shot and set offset = target edge minus anchor edge; never derive it from the old gap's number. Also compare menu width on the fill colour at mid-height, because a panel divider next to the menu can read as extra width. Why: round 18 briefed `y: root.height + 9px` from the old top y 30, but the Rust File pill ends at y 30 (React's at 31), so the right offset was `+5`; the menu landed 4 px low and cost a second Qwen pass, shoot and measure. The `+4` width allowance from the slide menu also gave 244 px instead of 239 (needs `-1`): allowances are per menu.
- 2026-12-18: In a round's GAPS.md, put each question under its own gap id (C1, C2, ...), one `Answer:` per gap; never a separate Q1..Qn list. Why: the user answers per gap and the Q-numbers did not map to the gap ids (round 21).
- 2026-12-18: Keep the Qwen runbook and its inputs short (Qwen3.5 9B overflows its context reading README + GAPS + a 575-line EDITS.md before step 2); let `round_after.ps1` stages (`inputs`, `apply`) read and apply files, and tell Qwen not to read them. Why: round 21 died with "Context size has been exceeded" three times.
- 2026-12-18: Never write the user's `Answer:` lines in GAPS.md (not even "proposal = follow React"); leave them empty until the user answers. Why: round 22 GAPS.md was written with every answer pre-filled, which would have let `-stage inputs` pass without the user deciding anything.
- 2026-12-18: To append to WORKLOG.md, anchor the Edit on the last entry's heading or a unique Details line, never its `Next Steps` line. Why: two entries share the same `Next Steps` text; the append Edit failed as non-unique. Repeated 12-18 (card 001 entry anchored on `Next Steps` again; unique by luck). Repeated 12-20 (cards 041-078 entry, unique by luck): before the append Edit, copy the last entry's heading line (starts with `##`) as the anchor.
- 2026-12-18: Every rule in `docs/wire/QWEN-WIRE-RUNBOOK.md` that Qwen must follow needs a check in `wire.py`; a rule only written in the runbook is not followed. Why: card 001 passed `check` with no `///` on two `pub fn`s; `missing_docs` now gates `check`.
- 2026-12-18: Compile and run a wire card's given Rust code (scratch crate, all test values) before queuing it; in Rust raw strings with `"#` inside (JSON colours like `"#fff"`), use `r##"..."##`. Why: card 004's test said `r#"...customColor":"#fff"}"#`, which ends the string early; only the dry run caught it.
- 2026-12-18: In a wire card, never write a note that states the wrong value ("`x` gives `other` with a plain `\b`") next to the right one; state only the value to assert, plus "do not change". Why: card 003 said `verseø` -> verse in the tests but its note said `other`; Qwen copied the note, failed green, and burned its whole context checking React.
- 2026-12-18: Keep a wire card under ~60 lines and one function group; card 003 (89 lines, 7 long regexes, 5 test groups) overflowed Qwen's context in two runs, and the reviewer finished it (1 compile fix). Split big cards (004 is 115 lines) before queuing.
- 2026-12-18: When reviewing a Qwen card, compare each test's expected values with the card's list, not just "tests pass". Why: card 005 Qwen rewrote tests to match its wrong code (`"verse"` with an empty registry expected `other`, card says `verse`); green looked fine and only reading the tests found it. Next: `wire.py` could hash the card's test values.
- 2026-12-18: When restoring a file from a backup, give it a fresh mtime (`os.utime`), never `copy2`. Why: `wire.py restore` kept the old mtime, cargo reused the stale binary, and `check` failed on a test whose code no longer existed (fixed: `restore_file`).
- 2026-12-18: In `wire.py` (or any tool that lets parallel agents claim work), write the claim
  (`doing`) before any slow step and undo it on failure; never check-then-claim after a gate. Why:
  the step 0.2 brief let `start` set `doing` after the multi-minute crate gate, so two agents
  starting at once would both pass the conflict check (caught in review, fixed).
- 2026-12-19: Review every executor's wire card against the React function itself, not only the
  card tests; get edge values with node (`import 'file:///C:/.../x.ts'`) and add a review test.
  Why: 011 (Digit0, f01) and 018 (missing `status == running` check, `max(0, ...)` clamp) passed
  all card tests yet differed from React; card Port notes had left those guards out.
  Repeated 2026-12-19: card 032's Rust shape dropped `matchedSlugs` from `PresentationFilterInput`
  (FTS filter + rank sort); lead added it TDD. Card writers: copy every field of the React input type.
- 2026-12-19: In a wire card, never put a placeholder inside a quoted string (`"16 J16"`); write the Rust
  form (`format!("16 {J16}")`) or the full value. Why: card 033 haiku asserted the literal `"16 J16"`,
  green failed 3/5, card blocked; lead fixed 4 test lines.
- 2026-12-19: Never run `rustfmt <lib.rs|mod.rs>` to format only card files: rustfmt also rewrites every
  `mod x;` child file. Format through stdin (`rustfmt --emit stdout`, wire.py `format_rs_files`). Why:
  card 036 `check` reformatted `ui/src/mock_data.rs` via `ui/src/lib.rs`; `done` failed, haiku restored.
- 2026-12-20: In Python scripts that rewrite repo text files, write with `open(p, "w", encoding="utf-8", newline="")` (or bytes); `Path.write_text` on Windows turns every `\n` into `\r\n`. Why: a QUEUE.md row update turned all 173 LF lines into CRLF; caught by counting `\r\n` after the write.
- 2026-12-18: In graph/test tooling, detect test files by path parts (`tests/`, `.test.`, `.spec.`, `_test.`), never by the substring "test". Why: `ctx.py` listed `TemplatesTab.tsx` as a test ("templa-tes-tab").
