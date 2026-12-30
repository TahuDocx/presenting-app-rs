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

1. **Gate check**: React repo `../presenting-app` is on `main` (user, 2026-12-25; it contains all of
   `style/design-match`) and built; baseline shots in `docs/compare/2026-12-17/` come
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

- 2026-12-15: When parallel agents share a crate, brief them to format with `rustfmt --edition 2024 <owned files>`, never `cargo fmt -p <crate>`, and to put `#[allow(clippy::unwrap_used, clippy::expect_used)]` on `mod tests`. Why: `cargo fmt -p` would rewrite a sibling agent's file; workspace lints fire in tests under `--all-targets`. Repeated 2026-12-26 (main session): `cargo fmt -p` reformatted two test files outside the step; the rule holds without parallel agents too.
- 2026-12-17: In a parity round, also compare the text ink (sum of pixel distance from background) of
  identical text in both apps, and keep every bundled font's family name equal to its folder
  (`crates/ui/tests/bundled_fonts.rs`). Why: 500/600 Inter files were named "Inter Medium/SemiBold",
  so Slint drew 500 as 400 and 600 as 700; two rounds matched sizes and colours and missed it.
- 2026-12-15: Give every Slint `Text` an explicit size (or put it in a layout) and screenshot the real Skia window after UI changes; headless tests do not prove rendering. Why: an implicitly sized label rendered as a 3 px sliver on screen while the headless backend measured it 71 px wide.
- 2026-12-15: To bring an already-visible Slint window to the front, call winit `focus_window()` via `slint::winit_030::WinitWindowAccessor`; `show()` alone does nothing. Why: second-instance focus handoff arrived but never raised the first window (M0-3).
- 2026-12-15: In one test binary, call `i_slint_backend_testing::init_no_event_loop()` and `app::startup::start()` (global tracing subscriber) at most once; group headless scenarios into one `#[test]`. Why: a second init panicked `AlreadySet` in the M0 E2E file. Repeated 2026-12-29: a test called its `open()` helper in a loop; each `#[test]` opens one window, and a test added during a whole check is run alone before the result counts. 12-30: before a control is replaced, grep its label in all of `crates/ui/tests` (`text_fields.rs` looked for the `Slow` button; found only by the whole check).
- 2026-12-15: Sum per-binary `cargo test` counts with a tool before writing totals into trackers. Why: wrote "75 tests" for 24+26+17+8+3 = 78.
- 2026-12-15: Brief haiku agents to paste the red `cargo test` summary line before implementing, and reject a report without it. Why: two haiku agents wrote code and tests in one pass (`shortcuts.rs`, `types.rs`) despite a "TDD order (mandatory)" brief. Repeated 2026-12-19 (card 024, new file written whole in one Write): for new-file cards, brief numbered steps (stubs with `todo!()` + tests, red, then bodies).
- 2026-12-15: Set workspace `unsafe_code = "deny"`, never `"forbid"`, while any crate uses Slint. Why: Slint-generated code carries `allow(unsafe_code)`; `forbid` made it fail with E0453 and blocked the ui crate.
- 2026-12-15: In Rust tests, build structs with `..Type::default()` struct-update syntax, not `let mut x = Type::default(); x.field = ...`. Why: clippy `field_reassign_with_default` failed `-D warnings` on infra tests/config.rs.
- 2026-12-15: Never put backticks inside an inline code span in docs (e.g. a `/* ... */` comment inside a backticked struct signature). Why: a backticked `Recent` in the `Song` model line split the span (MD038).
- 2026-12-15: In Slint `HorizontalLayout`, set `preferred-width: 0px` on stretch columns with wide children, `horizontal-stretch: 0` + `width: layout.preferred-width` on badges, and wrap centered `UiTabs` in `HorizontalLayout { alignment: center; }`. Why: `SlidesPanel` header pushed the right column off-screen, `UiTabs` clipped to `Show`, `● OUTPUT` badge stretched, and Songs table columns shifted per row (all caught by real Skia screenshot). Repeated 2026-12-29: a long message pushed its text field out of the pane (`min-width: 0px` was missing; the user found it); try every new field and list with a text of 400 characters.
- 2026-12-15: Take UI details only from the implemented React app (`../presenting-app/src/`), never from design mock-ups or preview images. Why: copied a FigCraft-only CCLI footer, ticker bar, and countdown badge into `PreviewPanel` when React's `DEFAULT_TEMPLATE` and `OutputView` omit them.
- 2026-12-15: In comparison screenshots, park the mouse on an empty area (titlebar x≈850 at 1440 wide, not centre x=720) and view a shot before trusting a full run. Why: the parked pointer sat on the mode switcher and every React shot showed `Stage` hover-highlighted.
- 2026-12-17: Never use `sed` for edits, even a one-liner on a test file; use Edit. Why: ran `sed -i 's/svg\.icon-tabler-lock/.../'` after the global lesson on `sed` backslashes; it worked, but the rule has no exception. Repeated 12-18: `sed -i` to add an export to a scratch esbuild bundle; regenerate scratch files with Write instead. Repeated 12-20: `sed -i` to fix an import line in a scratch node entry; Repeated 12-26: `sed -i` on two scratch patch files; write node/esbuild entries with Write from the start (`import ... from "C:/.../x.ts"`, bundle with `node_modules/esbuild/bin/esbuild --bundle --platform=node --format=esm`).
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
  Repeated 2026-12-23: card 165 ("every trim in lyrics.rs") left `format_deck_copyright`'s 3 trims
  out of its port notes; grep the whole target file for the pattern a sweep card replaces.
- 2026-12-19: In a wire card, never put a placeholder inside a quoted string (`"16 J16"`); write the Rust
  form (`format!("16 {J16}")`) or the full value. Why: card 033 haiku asserted the literal `"16 J16"`,
  green failed 3/5, card blocked; lead fixed 4 test lines.
- 2026-12-19: Never run `rustfmt <lib.rs|mod.rs>` to format only card files: rustfmt also rewrites every
  `mod x;` child file. Format through stdin (`rustfmt --emit stdout`, wire.py `format_rs_files`). Why:
  card 036 `check` reformatted `ui/src/mock_data.rs` via `ui/src/lib.rs`; `done` failed, haiku restored.
- 2026-12-20: In Python scripts that rewrite repo text files, write with `open(p, "w", encoding="utf-8", newline="")` (or bytes); `Path.write_text` on Windows turns every `\n` into `\r\n`. Why: a QUEUE.md row update turned all 173 LF lines into CRLF; caught by counting `\r\n` after the write.
- 2026-12-18: In graph/test tooling, detect test files by path parts (`tests/`, `.test.`, `.spec.`, `_test.`), never by the substring "test". Why: `ctx.py` listed `TemplatesTab.tsx` as a test ("templa-tes-tab").
- 2026-12-20: Pass `-uall` to `git status --porcelain` when diffing untracked paths (`wire.py`). Why: git collapses a brand-new untracked dir (`crates/services/tests/`) into one dir line, so `done` rejected card 052 even though only its allowed test file was created.
- 2026-12-22: When cargo fails with "crate `x` required to be available in rlib format" or an ICE, grep the full output for `os error 1455` (paging file too small) and `os error 112` / `LNK1180` (disk full), and run `df -h .`, before blaming the code; build with `CARGO_BUILD_JOBS=4` (12 cores, 15 GB RAM: 12 parallel ui test links run out of commit memory). Why: card 185's `start` gate failed on rlib errors; `-j 4` fixed memory, but one workspace clippy + test rebuild filled `target` to 34 GB (146 test PDBs up to 467 MB) and C: hit 0 bytes free. Repeated 2026-12-23: a changed `Cargo.lock` renames every test program, so the full test run needs ~15 GB beside the old files; with less than 20 GB free, run `cargo test --workspace` in groups of ~10 `--test` names with `CARGO_INCREMENTAL=0` and delete that run's own PDBs between groups. Repeated 2026-12-24 (wire run, ~1 GB lost per ui card): build with `CARGO_INCREMENTAL=0` and after each card delete all `target/debug/**/*.pdb` (tests run without them, cargo does not rebuild) plus superseded exe/rlib copies; changing a build env var renames every output once. Repeated 2026-12-26: a change in `core` rebuilt every test program and filled the disk from 20 GB free; `run_tests.py` now deletes the PDBs and stops below 12 GB, and test programs older than the last `core` change can go. Repeated 2026-12-29: one Chrome tab had reserved 17 GB, so the page file took 6 GB of disk during a 3 min build (1 GB left); before a build also compare committed memory with its limit.
- 2026-12-22: Replay a series of wire cards in queue order in a scratch copy (red, then green, per card)
  before queuing them, then read the generated card files. Why: card 227's test pressed Escape, which
  only works after card 135; card 226's file listed 1 of its 5 `mod.rs` edits though the replay passed.
  Repeated 2026-12-23: card 226's replay ran without dep card 120 (`initialize_studio`), so its test expected
  1 `broadcastOutput` after `start()`; with 120 in place it is 7. Replay every transitive dep, not only the batch.
- 2026-12-23: For every editable field, test what it shows after the edit is rejected (read-only library,
  nothing selected). Why: card 134 passed its tests, but a rejected Stage text stayed on screen as if saved.
- 2026-12-23: When several cards each delete lines from one shared function, make its empty state compile
  clean in the card that creates it (local `use`, `#[allow(unused_imports, unused_variables)]`). Why: the
  last panel card left `show_mock_panels` empty and clippy failed; a text-only order check cannot see it.
- 2026-12-22: A Slint `Timer::single_shot` closure holds only `Weak` handles to anything that owns threads
  or a server; run each new test program with a time limit. Why: an unfired timer freed the backend during
  thread exit and the test hung 8 minutes on Windows.
- 2026-12-22: Before trusting a scratch test run, check it ran more than 0 tests and builds the scratch copy,
  not a `path =` dependency on the repo. Why: the first trim replay reported "ok" with 0 tests.
- 2026-12-22: Test servers bind `127.0.0.1` only (`RemoteServerConfig.listen_on: LOCALHOST`), never
  `0.0.0.0`. Why: my scratch remote-server tests listened on all interfaces, so Windows Firewall
  prompted the user for each new test exe.
- 2026-12-22: In a background build command, end with the build's own exit code
  (`cargo build ...; code=$?; tail log; exit $code`), never with a `grep` or `tail`. Why: the stage
  spike failed to compile (E0277) but the task reported exit code 0. 12-29: a build after a change in `ui` runs there without a `timeout`; mine ended it three times (exit code 143).
- 2026-12-23: In a node scenario for a wire card, reset every React store (settings and toasts too) before each
  case. Why: card 120's failure case kept `reopenLastOnStartup: false` from the case before it, so the card
  expected no `readPlaylist`; from a fresh state both React and Rust open the first playlist.
  Repeated 2026-12-23: card 118's stale-list case lost its `savePlaylist` to the autosave throttle left by the case
  before (module-level timestamp, not store state), and its Bible fixture lacked `ParsedBibleReference` fields Rust
  requires. Reset module-level timers too, and build fixtures from the Rust type's required fields.
- 2026-12-23: Before typing an expected value into a card test, find that exact input in the probe output; if it
  is missing, add it to the probe and run it. Get React line ranges with `grep -n`, never by counting in
  `sed` output. Why: card 302's opacity at 180 ms was typed as 0.8234 (Chromium: 0.7851), and 8 ranges in
  cards 301-304 were 1-7 lines off; both caught by checks before the cards were queued.
- 2026-12-23: Give every `until ...; do sleep` loop a time limit and an exit for failure (`exited with code`,
  `EDIT FAIL`); before saying nothing is running, trace each leftover shell to its command. Why: a card
  writer's loop waited 21 h for a 4th `took` line from a run that had failed after 3, and I called it idle.
- 2026-12-23: No bare `cat` and no `python -` in a Bash call: both read stdin. Why: a stray `cat > /dev/null`
  hung a command until its 120 s limit. Repeated 2026-12-25: `python - </dev/null` opened no exit either and
  hung for 120 s; give quick read-only commands a 20 s timeout too. Repeated 2026-12-26: `python - <<'X'` with a
  second `</dev/null` hung a window check for 90 s; scripts go in a file, always. Repeated 2026-12-28, four times (no-op `python -` with
  `</dev/null`, with `&` and with a heredoc) and 12-29, 12-30 twice (`cat </dev/null`): never add a filler command to a call; if there is nothing to run, leave it out.
- 2026-12-28: A Chromium probe page checks its own size first (`innerWidth`, `innerHeight`). Why: Windows made the hidden
  1920x1080 window 1032 px high, so every box of React's Stage window came out 0.956 times too small (seen in the picture).
- 2026-12-26: A tool that runs test programs writes their output to a file, never a pipe
  (`capture_output=True`), and kills the whole process tree at the time limit; give a background run a
  time to look at it. Why: a suspended `reg.exe` left by a test kept the pipe open, so the 240 s limit
  in `run_tests.py` never ended and a 5 min run stood still for 1 h 40 min until the user asked. 12-29: run tools from a copy outside `target` (a running `hear_tone.exe` broke the build, only 81 tests ran).
- 2026-12-26: Every action that a text in the UI promises ("or drop a .txt file") gets a test on exactly that screen, and a
  system event (drop, display, sleep) is tried through the real window before hand-over. Why: drops on the open New
  Song dialog were refused in code, and I told the user that a real drop could not be tested; a probe could.
- 2026-12-26: Try an FFmpeg option on the exact case (one channel, surround, no sound) and read the numbers before
  it goes into code or a message; to check sound in the real app, record a tone that nothing else plays (19 kHz).
  Why: I named `center_mix_level` as the fix for quiet one-channel files, but it only changes surround files; and the
  first recording was full of the user's own music. 12-28: print the level too, not only loud or silent (`aresample` before the
  level filter made one channel quiet); where sound and picture share a clock, test the time before the first sound (the picture ran ahead).
- 2026-12-27: A test that waits for a worker thread polls a real "ready" signal with a time limit, never a fixed
  `sleep`; run it in 16 parallel copies before the whole check. Why: 30 ms was enough alone, but two video tests
  failed in the full run while the PC was busy. 12-29: a worker can also be quicker than the test thinks (one failure in over 600 runs).
- 2026-12-27: Before `git add -f` on an ignored folder, print the list of new files and stop above ~10. Why: Windows had
  emptied the temp folder; my rewritten `save_wire.sh` put 1,200 log files on the `wire` branch (local, redone).
- 2026-12-27: A second window is checked in the real app for (0) Alt+F4 on every window, not only our own buttons (12-28: it hid Control
  without a question while Output kept the app running), (1) who has the keyboard after it opens, and after its display
  goes and comes back (a test build can call the only display a projector; 12-29: keys posted by a script get lost while another
  program has the keyboard, and posted double clicks when the real mouse lies over the window, so test both headless too; 12-30: click a button of a background dialog with `WM_COMMAND`, a posted `BM_CLICK` can do nothing), and (2) pictures per second at 1920 px in the
  dev build that the user runs. Reuse Slint pixel buffers: a new full HD one takes 19 ms there, a used one 0.2 ms, one that
  the window still holds 50 ms. (3) Measure fades, video to video, 24 to 60 fps and Control minimized, and count what each window drew (`AfterRendering`), not what was prepared (12-29: Control was drawn 78 times a second and left the Output 23, while drawing the picture took 3 ms; 12-30: compare two builds only in alternation, one run was a third slower because the PC was busy). A quick timer
  makes it worse: Windows draws a window only when no timer is due. Why: 1350
  tests were green while Output took the keys from Control on replug, and every fade paused for 60 ms after hand-over.
- 2026-12-28: A drag that redraws a picture handles only the newest pointer place after each drawn picture, and changes only its own
  panel (`Studio::dispatch_edit`); measure it with 250 moves a second. Give every Slint `PopupWindow` a `height`. Why: handling
  every move left 11 pictures a second (48 after); a list without `height` opened over its own field, and only the window showed it.
- 2026-12-27: Read "commits ahead" from `git status -sb` when I state it, never from a summary. Why: I said 14, it was 16;
  another session had committed two.
- 2026-12-22: Compare CPU blend speed only with source and target in the same pixel order, and crop layers
  to the drawn rows. Why: the first stage spike blended BGRA layers into an RGBA frame, full size: 52 fps
  instead of 96.
- 2026-12-23: With parallel lanes, every executor brief says "edit files only after `start` printed
  `start: ok`" and "run stages in the foreground", and on a `done` fail naming a file outside its card
  the executor stops instead of `restore`. Why: card 197's agent wrote its test file before its `start`
  registered, so `done 209` saw an unowned file and 209 restored green work; 209's agent had also put
  `green` in the background and stopped mid-card.
- 2026-12-24: In `.slint`, never write `for row in root.<list>` for a list that can grow (songs, media, decks,
  slides, plan): build only the rows on screen (`first` from the scroll position, `idx = first + slot`), and add
  the list to `crates/ui/tests/visible_rows.rs`. Why: 666 songs blocked the window 1.8 s, 1000 slides in List
  view 6 s; card tests used 1-6 rows, so nothing caught it. Bench: `presenting-app` example `big_lists`.
  Test by counting model reads: `ElementHandle` searches skip clipped rows, so counting elements passes wrongly.
- 2026-12-25: Check anything that needs the OS window (displays, dialogs) with `startup::start`, `build_control`
  and the event loop, as `main` does, never only with fakes or a hand-built `NativeShell`. Why: the app read the
  displays before its window existed, so every start showed an error toast and the list was empty; 1025 tests passed.
- 2026-12-25: In `.slint`: (1) give a layout that is not inside a layout its own `height: self.preferred-height`;
  (2) measure a drag from the window (`absolute-position + mouse`), never from the element that moves; (3) a click
  that changes saved state calls Rust, it never only flips a property. Test position (not only the model), two moves
  per drag, and a refresh after each click. Why: toasts were drawn below the window, splitters flickered and
  View > Toggle Theme went back at the next click, with 1053 tests green.
- 2026-12-24: Once `target` is pruned to the outputs of one build profile, every cargo command must use the same
  profile env (`CARGO_PROFILE_DEV_DEBUG=0`); state "Bash, with this exact prefix" in briefs. After a `--workspace --no-run`
  build, run the built programs, not `cargo test -p` (12-26: it rebuilt all, 7 min and 9 GB). Why: card 214's haiku ran
  `start` from PowerShell without the prefix; cargo wanted the old debug `taffy` rlib that pruning had deleted
  ("required to be available in rlib format") and the gate failed.
- 2026-12-21: Every executor brief and runbook must state the test fake's non-obvious semantics (`FakeBackend` repeats a method's last reply until a later one is queued). Why: card 094 haiku queued `ok`, called, then queued `fail`; the second call got `ok`, green failed 4/4 and the card blocked (rule now in WIRE-RUNBOOK step 3).
  Repeated 2026-12-23: card 110's save test queued 3 `saveTemplate` replies one by one on one fake;
  the 2nd save got the 1st reply. Card writers: one fresh fake per repeated call, written in the card.
